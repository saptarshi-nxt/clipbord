#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backup;
mod ai;
mod classify;
mod clipboard;
mod model;
mod ocr;
mod store;
mod transforms;
mod vault;

use model::{Capture, Clip, ClipKind, FolderCount, Settings, Snippet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use store::Store;
use tauri::{AppHandle, Emitter, Manager, State};

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Append a diagnostic line to `%LOCALAPPDATA%\app.clipbord.desktop\clipbord.log`.
///
/// The release build is a GUI-subsystem binary, so `eprintln!` goes nowhere.
/// Capture failures would otherwise be invisible; this keeps them inspectable
/// without a debugger attached. The file is truncated once it passes 256 KB.
pub fn diag(msg: &str) {
    use std::io::Write;
    static PATH: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    let path = PATH.get_or_init(|| {
        let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
        std::path::PathBuf::from(base)
            .join("app.clipbord.desktop")
            .join("clipbord.log")
    });
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if std::fs::metadata(path).map(|m| m.len() > 256 * 1024).unwrap_or(false) {
        let _ = std::fs::write(path, b"");
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
        let _ = writeln!(f, "[{ts}] {msg}");
    }
}

/// Process-wide application state.
pub struct AppState {
    pub store: Store,
    pub ai: ai::Service,
    pub vault: vault::Vault,
    pub paused: AtomicBool,
    /// App that owned the foreground when a capture happened.
    pub last_source: Mutex<Option<String>>,
}

impl AppState {
    fn settings(&self) -> Settings {
        self.store.settings().unwrap_or_default()
    }
}

// ---------------------------------------------------------------- helpers

fn win_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map_err(|e| format!("resolve app data dir: {e}"))
}

/// Trim retention and enforce the item cap after every insert.
fn enforce_limits(state: &AppState) {
    let s = state.settings();
    let age = if s.retention_days > 0 {
        Some(s.retention_days * 24 * 60 * 60 * 1000)
    } else {
        None
    };
    if let Ok(blobs) = state.store.prune(s.max_items.max(1), age) {
        for b in blobs {
            let _ = std::fs::remove_file(b);
        }
    }
}

/// Turn a captured payload into a stored clip.
fn ingest(app: &AppHandle, state: &AppState, cap: Capture) -> Result<Option<Clip>, String> {
    let s = state.settings();
    if !s.record_enabled || state.paused.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let source = state.last_source.lock().ok().and_then(|g| g.clone());
    let ts = now_ms();

    match cap {
        Capture::Text(text) => {
            if text.trim().is_empty() {
                return Ok(None);
            }
            if s.ignore_sensitive && looks_sensitive(&text) {
                return Ok(None);
            }
            // Expand ;snippet triggers on capture.
            let text = state.store.expand_snippets(&text).unwrap_or(text);
            let kind = classify::classify(&text);
            let folder = classify::folder_for(kind, &text);
            let hash = classify::hash_payload(kind, text.as_bytes());
            let preview = classify::make_preview(kind, &text, 180);

            let clip = Clip {
                id: 0,
                hash,
                kind,
                folder: folder.to_string(),
                content: Some(text.clone()),
                preview,
                blob_path: None,
                byte_size: text.len() as i64,
                source_app: source,
                ocr_text: None,
                pinned: false,
                locked: false,
                copy_count: 1,
                created_at: ts,
                updated_at: ts,
                expires_at: if s.retention_days > 0 {
                    Some(ts + s.retention_days * 24 * 60 * 60 * 1000)
                } else {
                    None
                },
            };
            let (id, is_new) = state.store.insert_or_touch(&clip)?;
            if is_new { queue_ai(app, state, id); }
            if !is_new && !s.skip_duplicates {
                // Duplicates are still collapsed by hash; the copy count records the repeat.
            }
            enforce_limits(state);
            let _ = app.emit("clips-changed", ());
            state.store.get(id)?
                .map(Some)
                .ok_or_else(|| "clip vanished after insert".to_string())
        }

        Capture::Image { png, width, height } => {
            if !s.record_images {
                return Ok(None);
            }
            let max_bytes = (s.max_blob_mb.max(1) as usize) * 1024 * 1024;
            if png.len() > max_bytes {
                return Ok(None);
            }
            let hash = classify::hash_payload(ClipKind::Image, &png);
            let file = state.store.blob_dir.join(format!("{hash}.png"));
            if !file.exists() {
                std::fs::write(&file, &png).map_err(|e| format!("write image blob: {e}"))?;
            }
            let preview = format!("{width} × {height} image");

            let clip = Clip {
                id: 0,
                hash,
                kind: ClipKind::Image,
                folder: "images".into(),
                content: None,
                preview,
                blob_path: Some(file.to_string_lossy().into_owned()),
                byte_size: png.len() as i64,
                source_app: source,
                ocr_text: None,
                pinned: false,
                locked: false,
                copy_count: 1,
                created_at: ts,
                updated_at: ts,
                expires_at: if s.retention_days > 0 {
                    Some(ts + s.retention_days * 24 * 60 * 60 * 1000)
                } else {
                    None
                },
            };
            let (id, is_new) = state.store.insert_or_touch(&clip)?;
            if is_new { queue_ai(app, state, id); }
            // OCR runs off-thread, after the row exists, so a large image never
            // stalls capturing and the result has a row to attach to.
            if ocr::available() {
                spawn_ocr(app.clone(), id, file.clone());
            }
            enforce_limits(state);
            let _ = app.emit("clips-changed", ());
            state.store.get(id)
        }

        Capture::Files(paths) => {
            let joined = paths.join("\n");

            // A copied image file (Explorer, Photos, most download dialogs) lands
            // here as a CF_HDROP path list. Filing it as an opaque "Files" entry
            // hides the picture behind a filename, so image paths are promoted to
            // a real image clip with a stored, previewable blob.
            if s.record_images && classify::is_image_file_list(&joined) {
                if let Some(blob) = store_image_blob(&state.store, &paths[0]) {
                    let hash = classify::hash_payload(ClipKind::Image, &blob.png);
                    let file = state.store.blob_dir.join(format!("{hash}.png"));
                    if !file.exists() {
                        if let Err(e) = std::fs::write(&file, &blob.png) {
                            diag(&format!("capture: write image-file blob failed: {e}"));
                        }
                    }
                    let preview = if paths.len() == 1 {
                        std::path::Path::new(&paths[0])
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| blob.dims.clone())
                    } else {
                        format!("{} images", paths.len())
                    };
                    let clip = Clip {
                        id: 0,
                        hash,
                        kind: ClipKind::Image,
                        folder: "images".into(),
                        content: Some(joined.clone()),
                        preview,
                        blob_path: Some(file.to_string_lossy().into_owned()),
                        byte_size: blob.png.len() as i64,
                        source_app: source,
                        ocr_text: None,
                        pinned: false,
                        locked: false,
                        copy_count: 1,
                        created_at: ts,
                        updated_at: ts,
                        expires_at: if s.retention_days > 0 {
                            Some(ts + s.retention_days * 24 * 60 * 60 * 1000)
                        } else {
                            None
                        },
                    };
                    let (id, is_new) = state.store.insert_or_touch(&clip)?;
                    if is_new { queue_ai(app, state, id); }
                    if ocr::available() {
                        spawn_ocr(app.clone(), id, file.clone());
                    }
                    enforce_limits(state);
                    let _ = app.emit("clips-changed", ());
                    return state.store.get(id);
                }
                diag("capture: image file could not be decoded, storing as a file entry");
            }

            let kind = ClipKind::Files;
            let folder = classify::folder_for(kind, &joined);
            let hash = classify::hash_payload(kind, joined.as_bytes());
            let preview = if paths.len() == 1 {
                std::path::Path::new(&paths[0])
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| paths[0].clone())
            } else {
                format!("{} files", paths.len())
            };
            let clip = Clip {
                id: 0,
                hash,
                kind,
                folder: folder.to_string(),
                content: Some(joined.clone()),
                preview,
                blob_path: None,
                byte_size: joined.len() as i64,
                source_app: source,
                ocr_text: None,
                pinned: false,
                locked: false,
                copy_count: 1,
                created_at: ts,
                updated_at: ts,
                expires_at: None,
            };
            let (id, _) = state.store.insert_or_touch(&clip)?;
            enforce_limits(state);
            let _ = app.emit("clips-changed", ());
            state.store.get(id)
        }
    }
}

/// Queue a newly captured clip without waiting for a provider.
fn queue_ai(app: &AppHandle, state: &AppState, id: i64) {
    if let Ok(Some(clip)) = state.store.get(id) {
        // Disabled AI, unsupported content and likely secrets remain local.
        let _ = state.ai.enqueue(clip, false);
        let _ = app.emit("ai-status-changed", ());
    }
}

/// Decoded image data read from a file on disk.
struct ImageBlob {
    png: Vec<u8>,
    dims: String,
}

/// Read an image file and re-encode it as PNG so the webview can display it.
///
/// Re-encoding is deliberate: JPEG, WebP, HEIC and friends are not consistently
/// decodable by the WebView2 image pipeline, and normalising to PNG keeps the
/// asset protocol serving exactly one format. The pixel count is capped for the
/// same reason as a clipboard bitmap - a huge image must not exhaust memory.
fn store_image_blob(store: &store::Store, path: &str) -> Option<ImageBlob> {
    const MAX_FILE_BYTES: u64 = 96 * 1024 * 1024;
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let (w, h) = (img.width(), img.height());
    if (w as u64).saturating_mul(h as u64) > 40_000_000 {
        return None;
    }
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    let _ = store;
    Some(ImageBlob { png, dims: format!("{w} × {h}") })
}

/// Run OCR for a clip on a detached thread and store the recognised text.
///
/// OCR is best-effort: it touches WinRT and the image codec, and a failure there
/// must never affect capture or take the process down. The body is therefore
/// wrapped so that both a Rust panic and a returned error are contained.
fn spawn_ocr(app: AppHandle, id: i64, blob: std::path::PathBuf) {
    std::thread::spawn(move || {
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let bytes = std::fs::read(&blob).map_err(|e| format!("read blob: {e}"))?;
            ocr::recognize_png(&bytes)
        }));

        let text = match outcome {
            Ok(Ok(t)) => t,
            Ok(Err(e)) => {
                diag(&format!("ocr: clip {id} failed: {e}"));
                return;
            }
            Err(_) => {
                diag(&format!("ocr: clip {id} panicked and was skipped"));
                return;
            }
        };

        if text.trim().is_empty() {
            return;
        }
        if let Some(state) = app.try_state::<AppState>() {
            if let Err(e) = state.store.set_ocr(id, &text) {
                diag(&format!("ocr: store text for clip {id} failed: {e}"));
                return;
            }
        }
        let _ = app.emit("clips-changed", ());
    });
}

/// Crude secret detection so password fields are not silently archived.
fn looks_sensitive(text: &str) -> bool {
    let t = text.trim();
    if t.len() > 4000 {
        return false;
    }
    let lower = t.to_lowercase();
    let markers = [
        "-----begin rsa private key-----",
        "-----begin openssh private key-----",
        "-----begin private key-----",
        "-----begin pgp private key block-----",
        "aws_secret_access_key",
        "xoxb-",
        "ghp_",
        "sk_live_",
    ];
    markers.iter().any(|m| lower.contains(m))
}

// ---------------------------------------------------------------- commands

#[tauri::command]
fn list_clips(state: State<AppState>, folder: Option<String>, query: Option<String>) -> Result<Vec<Clip>, String> {
    let f = folder.as_deref().unwrap_or("recent");
    state.store.list(Some(f), query.as_deref(), 2000)
}

#[tauri::command]
fn get_clip(state: State<AppState>, id: i64) -> Result<Option<Clip>, String> {
    state.store.get(id)
}

#[tauri::command]
fn folder_counts(state: State<AppState>) -> Result<Vec<FolderCount>, String> {
    state.store.folder_counts()
}

#[tauri::command]
fn copy_clip(app: AppHandle, state: State<AppState>, id: i64) -> Result<(), String> {
    let clip = state.store.get(id)?.ok_or("Clip not found.")?;
    match clip.kind {
        ClipKind::Image => {
            let path = clip.blob_path.ok_or("Image clip has no stored data.")?;
            let bytes = std::fs::read(path).map_err(|e| format!("read image: {e}"))?;
            clipboard::set_clipboard_image(&bytes)?;
        }
        _ => {
            let text = clip.content.unwrap_or_default();
            clipboard::set_clipboard_text(&text)?;
        }
    }
    state.store.bump_copy(id)?;
    let _ = app.emit("clips-changed", ());
    Ok(())
}

#[tauri::command]
fn delete_clip(app: AppHandle, state: State<AppState>, id: i64) -> Result<(), String> {
    if let Some(blob) = state.store.delete(id)? {
        let _ = std::fs::remove_file(blob);
    }
    let _ = app.emit("clips-changed", ());
    Ok(())
}

#[tauri::command]
fn pin_clip(app: AppHandle, state: State<AppState>, id: i64, pinned: bool) -> Result<(), String> {
    state.store.set_pinned(id, pinned)?;
    let _ = app.emit("clips-changed", ());
    Ok(())
}

#[tauri::command]
fn move_clip(app: AppHandle, state: State<AppState>, id: i64, folder: String) -> Result<(), String> {
    state.store.set_folder(id, &folder)?;
    let _ = app.emit("clips-changed", ());
    Ok(())
}

#[tauri::command]
fn clear_history(app: AppHandle, state: State<AppState>, keep_pinned: bool) -> Result<usize, String> {
    let blobs = state.store.clear(keep_pinned)?;
    let n = blobs.len();
    for b in blobs {
        let _ = std::fs::remove_file(b);
    }
    // Reclaim space now that rows and blobs are gone.
    if let Ok(conn) = state.store.lock() {
        let _ = conn.execute_batch("VACUUM;");
    }
    let _ = app.emit("clips-changed", ());
    Ok(n)
}

#[tauri::command]
fn create_folder(app: AppHandle, state: State<AppState>, name: String, colour: String) -> Result<String, String> {
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    let id = format!("user-{}", slug.trim_matches('-'));
    if id == "user-" {
        return Err("Folder needs a name.".into());
    }
    state.store.create_folder(&id, name.trim(), &colour)?;
    let _ = app.emit("clips-changed", ());
    Ok(id)
}

#[tauri::command]
fn delete_folder(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    state.store.delete_folder(&id)?;
    let _ = app.emit("clips-changed", ());
    Ok(())
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Result<Settings, String> {
    state.store.settings()
}

#[tauri::command]
fn ai_status(state: State<AppState>) -> Result<ai::Status, String> { state.ai.status() }

#[tauri::command]
async fn fetch_ai_models(app: AppHandle, update: ai::Update) -> Result<ai::ModelList, String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<AppState>().ai.models(update))
        .await.map_err(|_| "Model discovery failed.".to_string())?
}

#[tauri::command]
fn save_ai_settings(app: AppHandle, state: State<AppState>, update: ai::Update) -> Result<ai::Status, String> {
    let status = state.ai.save(update)?;
    let _ = app.emit("ai-status-changed", ());
    Ok(status)
}

#[tauri::command]
async fn test_ai_connection(app: AppHandle, update: ai::Update) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<AppState>().ai.test(update))
        .await.map_err(|_| "AI connection test failed.".to_string())?
}

#[tauri::command]
fn classify_with_ai(app: AppHandle, state: State<AppState>, id: i64) -> Result<(), String> {
    let clip = state.store.get(id)?.ok_or("Clip not found.")?;
    state.ai.enqueue(clip, true)?;
    let _ = app.emit("ai-status-changed", ());
    Ok(())
}

#[tauri::command]
fn save_settings(app: AppHandle, state: State<AppState>, settings: Settings) -> Result<(), String> {
    state.store.save_settings(&settings)?;

    // Apply the autostart preference immediately. A failure here must surface:
    // silently swallowing it is what makes "launch at sign-in" look enabled in
    // the UI while the registry entry was never written.
    if let Err(e) = apply_autostart(&app, settings.launch_at_login) {
        let _ = app.emit("settings-changed", ());
        return Err(format!("Settings saved, but start-up could not be changed: {e}"));
    }

    let _ = app.emit("settings-changed", ());
    Ok(())
}

/// Enable or disable running at sign-in, preferring the user-scope registry
/// entry so no elevation is required.
fn apply_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt;
    let mgr = app.autolaunch();
    if enabled {
        mgr.enable().map_err(|e| format!("enable autostart: {e}"))?;
        // Read back so a silent no-op is reported rather than assumed.
        match mgr.is_enabled() {
            Ok(true) => Ok(()),
            Ok(false) => Err("the autostart entry was not created".into()),
            Err(e) => Err(format!("verify autostart: {e}")),
        }
    } else {
        mgr.disable().map_err(|e| format!("disable autostart: {e}"))?;
        Ok(())
    }
}

/// Report the real autostart state, which may differ from the stored preference
/// if the registry entry was removed outside the app.
#[tauri::command]
fn autostart_status(app: AppHandle) -> serde_json::Value {
    use tauri_plugin_autostart::ManagerExt;
    let mgr = app.autolaunch();
    serde_json::json!({
        "enabled": mgr.is_enabled().unwrap_or(false),
        "supported": true,
    })
}

#[tauri::command]
fn set_paused(app: AppHandle, state: State<AppState>, paused: bool) -> Result<(), String> {
    state.paused.store(paused, Ordering::Relaxed);
    app.emit("capture-paused", paused).map_err(|e| e.to_string())
}

#[tauri::command]
fn is_paused(state: State<AppState>) -> bool {
    state.paused.load(Ordering::Relaxed)
}

#[tauri::command]
fn stats(state: State<AppState>) -> Result<serde_json::Value, String> {
    state.store.stats()
}

#[tauri::command]
fn complete_welcome(state: State<AppState>) -> Result<(), String> {
    state.paused.store(false, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
fn list_transforms() -> Vec<serde_json::Value> {
    transforms::TRANSFORMS
        .iter()
        .map(|(id, label, group)| serde_json::json!({ "id": id, "label": label, "group": group }))
        .collect()
}

#[tauri::command]
fn transform_text(state: State<AppState>, id: i64, transform: String) -> Result<String, String> {
    let clip = state.store.get(id)?.ok_or("Clip not found.")?;
    let text = clip.content.unwrap_or_default();
    transforms::apply(&transform, &text)
}

#[tauri::command]
fn transform_copy(app: AppHandle, state: State<AppState>, id: i64, transform: String) -> Result<String, String> {
    let clip = state.store.get(id)?.ok_or("Clip not found.")?;
    let text = clip.content.unwrap_or_default();
    let out = transforms::apply(&transform, &text)?;
    clipboard::set_clipboard_text(&out)?;
    let _ = app.emit("clips-changed", ());
    Ok(out)
}

#[tauri::command]
fn list_snippets(state: State<AppState>) -> Result<Vec<Snippet>, String> {
    state.store.list_snippets()
}

#[tauri::command]
fn save_snippet(app: AppHandle, state: State<AppState>, snippet: Snippet) -> Result<(), String> {
    let mut s = snippet;
    if s.trigger.trim().is_empty() || s.body.is_empty() {
        return Err("A snippet needs both a trigger and a body.".into());
    }
    s.trigger = s.trigger.trim().trim_start_matches(';').to_string();
    if s.id.trim().is_empty() {
        s.id = uuid::Uuid::new_v4().to_string();
    }
    state.store.save_snippet(&s)?;
    let _ = app.emit("snippets-changed", ());
    Ok(())
}

#[tauri::command]
fn delete_snippet(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    state.store.delete_snippet(&id)?;
    let _ = app.emit("snippets-changed", ());
    Ok(())
}

#[tauri::command]
fn ocr_clip(app: AppHandle, state: State<AppState>, id: i64) -> Result<String, String> {
    let clip = state.store.get(id)?.ok_or("Clip not found.")?;
    let path = clip.blob_path.ok_or("This clip has no image to read.")?;
    let bytes = std::fs::read(path).map_err(|e| format!("read image: {e}"))?;
    let text = ocr::recognize_png(&bytes)?;
    state.store.set_ocr(id, &text)?;
    let _ = app.emit("clips-changed", ());
    Ok(text)
}

#[tauri::command]
fn ocr_available() -> bool {
    ocr::available()
}

#[tauri::command]
fn vault_status(state: State<AppState>) -> serde_json::Value {
    serde_json::json!({
        "unlocked": state.vault.is_unlocked(),
        "initialised": state.vault.salt_b64().is_some(),
    })
}

#[tauri::command]
fn vault_unlock(state: State<AppState>, passphrase: String) -> Result<bool, String> {
    let salt = state.vault.salt_b64();
    state.vault.unlock(&passphrase, salt.as_deref())?;
    Ok(true)
}

#[tauri::command]
fn vault_lock(state: State<AppState>) -> Result<(), String> {
    state.vault.lock();
    Ok(())
}

/// Move a clip into the encrypted Locked folder.
#[tauri::command]
fn lock_clip(app: AppHandle, state: State<AppState>, id: i64) -> Result<(), String> {
    if !state.vault.is_unlocked() {
        return Err("Unlock the vault before locking clips.".into());
    }
    let clip = state.store.get(id)?.ok_or("Clip not found.")?;
    let text = clip.content.clone().unwrap_or_default();
    let encrypted = state.vault.encrypt(&text)?;
    let conn = state.store.lock()?;
    conn.execute(
        "UPDATE clips SET locked = 1, folder = 'locked', content = ?1, preview = '🔒 Locked clip' WHERE id = ?2",
        rusqlite::params![encrypted, id],
    )
    .map_err(|e| format!("lock clip: {e}"))?;
    drop(conn);
    let _ = app.emit("clips-changed", ());
    Ok(())
}

/// Decrypt a locked clip with the currently held key.
fn reveal_impl(state: &AppState, id: i64) -> Result<String, String> {
    let clip = state.store.get(id)?.ok_or("Clip not found.")?;
    if !clip.locked {
        return Ok(clip.content.unwrap_or_default());
    }
    let payload = clip.content.unwrap_or_default();
    state.vault.decrypt(&payload)
}

#[tauri::command]
fn reveal_clip(state: State<AppState>, id: i64) -> Result<String, String> {
    reveal_impl(&state, id)
}

/// Remove a clip from the vault, returning it to ordinary storage in the clear.
///
/// This deliberately persists plaintext, which is what "unlock" means here: the
/// clip leaves the encrypted set. Callers that only want to *read* a locked clip
/// must use `reveal_clip`, which never writes plaintext back to the database.
#[tauri::command]
fn unlock_clip(app: AppHandle, state: State<AppState>, id: i64) -> Result<(), String> {
    if !state.vault.is_unlocked() {
        return Err("Unlock the vault before removing a clip from it.".into());
    }
    let plain = reveal_impl(&state, id)?;
    let preview = classify::make_preview(ClipKind::Text, &plain, 180);
    let conn = state.store.lock()?;
    conn.execute(
        "UPDATE clips SET locked = 0, folder = 'notes', content = ?1, preview = ?2 WHERE id = ?3",
        rusqlite::params![plain, preview, id],
    )
    .map_err(|e| format!("unlock clip: {e}"))?;
    drop(conn);
    let _ = app.emit("clips-changed", ());
    Ok(())
}

#[tauri::command]
fn export_backup(app: AppHandle, state: State<AppState>) -> Result<String, String> {
    use tauri_plugin_dialog::DialogExt;
    let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M");
    let default_name = format!("clipbord-backup-{stamp}.zip");

    let chosen = app
        .dialog()
        .file()
        .set_title("Export Clipbord backup")
        .set_file_name(&default_name)
        .add_filter("Clipbord backup", &["zip"])
        .blocking_save_file();

    let path = match chosen {
        Some(p) => p.into_path().map_err(|e| format!("resolve path: {e}"))?,
        None => return Err("Export cancelled.".into()),
    };

    let summary = backup::export(&state.store, &path)?;
    Ok(format!(
        "Exported {} clips ({} images), {} folders and {} snippets to {}",
        summary.clips,
        summary.images,
        summary.folders,
        summary.snippets,
        path.display()
    ))
}

#[tauri::command]
fn import_backup(app: AppHandle, state: State<AppState>) -> Result<String, String> {
    use tauri_plugin_dialog::DialogExt;
    let chosen = app
        .dialog()
        .file()
        .set_title("Import Clipbord backup")
        .add_filter("Clipbord backup", &["zip"])
        .blocking_pick_file();

    let path = match chosen {
        Some(p) => p.into_path().map_err(|e| format!("resolve path: {e}"))?,
        None => return Err("Import cancelled.".into()),
    };

    let summary = backup::import(&state.store, &path)?;
    let _ = app.emit("clips-changed", ());
    Ok(format!(
        "Imported {} clips ({} images), {} folders and {} snippets.",
        summary.clips, summary.images, summary.folders, summary.snippets
    ))
}

#[tauri::command]
fn data_dir(app: AppHandle, state: State<AppState>) -> String {
    win_dir(&app)
        .map(|d| d.to_string_lossy().into_owned())
        .unwrap_or_else(|_| state.store.blob_dir.to_string_lossy().into_owned())
}

/// Return a stored image blob as a `data:` URL.
///
/// This is the reliable way to display a clip image. The `asset:` protocol
/// depends on the configured scope glob resolving correctly against the exact
/// on-disk path, and a mismatch fails silently as a broken image with no error
/// surfaced to the UI. Reading the bytes here instead means the only failure
/// mode is a genuinely missing file, which the frontend can report precisely.
///
/// The path is validated to live inside the blob directory, so a tampered
/// database row cannot be used to read an arbitrary file.
#[tauri::command]
fn clip_image(state: State<AppState>, id: i64) -> Result<String, String> {
    let clip = state.store.get(id)?.ok_or_else(|| "clip not found".to_string())?;
    let path = clip.blob_path.ok_or_else(|| "this clip has no image".to_string())?;

    let candidate = std::path::Path::new(&path);
    let canonical = candidate
        .canonicalize()
        .map_err(|e| format!("image file is missing: {e}"))?;
    let base = state
        .store
        .blob_dir
        .canonicalize()
        .map_err(|e| format!("blob directory unavailable: {e}"))?;
    if !canonical.starts_with(&base) {
        return Err("image is outside the blob directory".into());
    }

    let bytes = std::fs::read(&canonical).map_err(|e| format!("read image: {e}"))?;
    if bytes.len() > MAX_IMAGE_RESPONSE_BYTES {
        return Err("image is too large to display".into());
    }

    // PNG is guaranteed by capture, but sniff the magic so a non-PNG is still
    // served with a correct MIME type rather than silently mislabelled.
    let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.len() > 12 && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        "application/octet-stream"
    };

    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(format!("data:{mime};base64,{b64}"))
}

/// Upper bound on an image returned to the webview. Matches the blob cap so a
/// clip that was captured can always be displayed.
const MAX_IMAGE_RESPONSE_BYTES: usize = 64 * 1024 * 1024;

// ---------------------------------------------------------------- startup

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_autostart::Builder::new().args(["--minimized"]).build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let dir = win_dir(&handle)?;
            let store = Store::open(&dir)?;
            let settings = store.settings().unwrap_or_default();
            let (ai, ai_jobs) = ai::Service::open(&dir)?;

            app.manage(AppState {
                store,
                ai,
                vault: vault::Vault::with_salt_file(&dir),
                paused: AtomicBool::new(!settings.record_enabled),
                last_source: Mutex::new(None),
            });
            ai::start(handle.clone(), ai_jobs);

            // Track which app owns the foreground so clips carry a source label.
            #[cfg(windows)]
            {
                let h = handle.clone();
                std::thread::spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_millis(900));
                    if let Some(name) = foreground_process_name() {
                        if let Ok(state) = h.try_state::<AppState>().ok_or(()) {
                            if let Ok(mut g) = state.last_source.lock() {
                                if g.as_deref() != Some(name.as_str()) {
                                    *g = Some(name);
                                }
                            }
                        }
                    }
                });
            }

            // Clipboard capture. Runs on its own thread, emits to the frontend.
            let h = handle.clone();
            if let Err(e) = clipboard::start(move |event| {
                let h = h.clone();
                let payload = match event {
                    clipboard::ClipEvent::Captured(c) => c,
                    clipboard::ClipEvent::Empty => {
                        diag("capture: clipboard update held no usable payload");
                        return;
                    }
                };
                let kind = match &payload {
                    Capture::Text(t) => format!("text ({} chars)", t.chars().count()),
                    Capture::Image { width, height, png } => {
                        format!("image {width}x{height} ({} bytes)", png.len())
                    }
                    Capture::Files(f) => format!("files ({})", f.len()),
                };
                diag(&format!("capture: read {kind}"));

                if let Some(state) = h.try_state::<AppState>() {
                    match ingest(&h, &state, payload) {
                        Ok(Some(clip)) => diag(&format!(
                            "capture: stored clip #{} kind={} folder={}",
                            clip.id,
                            clip.kind.as_str(),
                            clip.folder
                        )),
                        Ok(None) => diag("capture: skipped by settings or pause state"),
                        Err(e) => diag(&format!("capture: FAILED: {e}")),
                    }
                }
            }) {
                diag(&format!("could not start clipboard listener: {e}"));
            }

            // Tray icon and menu.
            {
                use tauri::menu::{Menu, MenuItem};
                use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

                let open = MenuItem::with_id(app, "open", "Open Clipbord", true, None::<&str>)?;
                let quick = MenuItem::with_id(app, "quick", "Quick Paste", true, None::<&str>)?;
                let pause = MenuItem::with_id(app, "pause", "Pause / Resume recording", true, None::<&str>)?;
                let settings_item = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
                let quit = MenuItem::with_id(app, "quit", "Quit Clipbord", true, None::<&str>)?;
                let menu = Menu::with_items(app, &[&open, &quick, &pause, &settings_item, &quit])?;

                let show_main = |app: &tauri::AppHandle| {
                    if let Some(w) = app.get_webview_window("main") {
                        let _ = w.show();
                        let _ = w.unminimize();
                        let _ = w.set_focus();
                    }
                };

                TrayIconBuilder::with_id("clipbord-tray")
                    .icon(app.default_window_icon().unwrap().clone())
                    .tooltip("Clipbord — private clipboard history")
                    .menu(&menu)
                    .show_menu_on_left_click(false)
                    .on_menu_event(move |app, event| match event.id.as_ref() {
                        "quit" => {
                            clipboard::stop();
                            app.exit(0);
                        }
                        "pause" => {
                            let state = app.state::<AppState>();
                            let next = !state.paused.load(Ordering::Relaxed);
                            state.paused.store(next, Ordering::Relaxed);
                            let _ = app.emit("capture-paused", next);
                        }
                        "quick" => {
                            if let Some(w) = app.get_webview_window("popup") {
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        }
                        "settings" => {
                            show_main(app);
                            let _ = app.emit("open-settings", ());
                        }
                        _ => show_main(app),
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click { button, button_state: MouseButtonState::Up, .. } = event {
                            let app = tray.app_handle();
                            match button {
                                MouseButton::Left => {
                                    if let Some(w) = app.get_webview_window("main") {
                                        let _ = w.show();
                                        let _ = w.unminimize();
                                        let _ = w.set_focus();
                                    }
                                }
                                MouseButton::Middle => {
                                    let state = app.state::<AppState>();
                                    let next = !state.paused.load(Ordering::Relaxed);
                                    state.paused.store(next, Ordering::Relaxed);
                                    let _ = app.emit("capture-paused", next);
                                }
                                _ => {}
                            }
                        }
                    })
                    .build(app)?;
            }

            // Global quick-paste shortcut.
            {
                use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
                let accel = settings.shortcut.clone();
                let h = handle.clone();
                if let Err(e) = app.global_shortcut().on_shortcut(accel.as_str(), move |_app, _sc, event| {
                    if event.state() == ShortcutState::Pressed {
                        let h2 = h.clone();
                        std::thread::spawn(move || {
                            if let Some(w) = h2.get_webview_window("popup") {
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        });
                    }
                }) {
                    eprintln!("could not bind global shortcut {accel}: {e}");
                }
            }

            // Show the main window unless this launch came from autostart.
            let minimised = std::env::args().any(|a| a == "--minimized") || settings.start_minimised;
            if !minimised {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }

            Ok(())
        })
        .on_window_event(|w, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // Closing the quick-paste popup just hides it; the main window
                // hides to the tray so recording continues.
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            list_clips,
            get_clip,
            folder_counts,
            copy_clip,
            delete_clip,
            pin_clip,
            move_clip,
            clear_history,
            create_folder,
            delete_folder,
            get_settings,
            ai_status,
            fetch_ai_models,
            save_ai_settings,
            test_ai_connection,
            classify_with_ai,
            save_settings,
            autostart_status,
            set_paused,
            is_paused,
            stats,
            complete_welcome,
            list_transforms,
            transform_text,
            transform_copy,
            list_snippets,
            save_snippet,
            delete_snippet,
            ocr_clip,
            ocr_available,
            vault_status,
            vault_unlock,
            vault_lock,
            lock_clip,
            reveal_clip,
            unlock_clip,
            export_backup,
            import_backup,
            data_dir,
            clip_image,
        ])
        .run(tauri::generate_context!())
        .expect("Clipbord could not start");
}

/// File name of the process owning the foreground window, used for `source_app`.
#[cfg(windows)]
fn foreground_process_name() -> Option<String> {
    use windows::Win32::Foundation::{CloseHandle, HWND, MAX_PATH};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    unsafe {
        let hwnd: HWND = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; MAX_PATH as usize];
        let mut len = buf.len() as u32;
        let res = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        res.ok()?;
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        let name = full.rsplit('\\').next()?.to_string();
        let name = name.strip_suffix(".exe").unwrap_or(&name).to_string();
        // Never attribute a clip to Clipbord itself.
        if name.eq_ignore_ascii_case("clipbord") {
            None
        } else {
            Some(name)
        }
    }
}

#[cfg(not(windows))]
fn foreground_process_name() -> Option<String> {
    None
}
