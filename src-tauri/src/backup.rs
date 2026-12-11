//! Zip-based export and import of history, folders, snippets and settings.
//!
//! Images are written as real files inside the archive so the backup stays
//! inspectable outside Clipbord.

use crate::model::{Clip, ClipKind, Settings, Snippet};
use std::io::{Read, Write};
use std::path::Path;

const FORMAT_VERSION: u32 = 1;

/// Largest single blob accepted from an imported archive (zip-bomb guard).
const MAX_BLOB_BYTES: u64 = 64 * 1024 * 1024;
/// Largest number of entries scanned from an imported archive.
const MAX_ARCHIVE_ENTRIES: usize = 100_000;

/// True when a zip entry name is a safe blob reference.
///
/// Exported blobs are always `blobs/<64 hex chars>.png`, so the accepted name
/// space is deliberately narrow: any separator in either convention, any parent
/// component, any drive prefix or any NUL is rejected outright. This is what
/// closes the zip-slip hole, which the previous `rsplit('/')` approach left open
/// because a backslash is also a path separator on Windows.
fn is_safe_blob_entry(name: &str) -> bool {
    // The prefix is ours; the remainder must be a bare file name.
    let rest = match name.strip_prefix("blobs/") {
        Some(r) => r,
        None => return false,
    };
    // No further path structure is permitted in any convention.
    if rest.contains('/') || rest.contains('\\') || rest.contains('\0') || rest.contains(':') {
        return false;
    }
    if rest.is_empty() || rest == "." || rest == ".." {
        return false;
    }
    // Only the hash-named PNGs the exporter produces.
    match rest.strip_suffix(".png") {
        Some(stem) => {
            !stem.is_empty()
                && stem.len() <= 128
                && stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        }
        None => false,
    }
}

/// Derive the on-disk file name from an already-validated blob entry.
fn safe_blob_file_name(entry: &str) -> Option<String> {
    if !is_safe_blob_entry(entry) {
        return None;
    }
    let name = entry.strip_prefix("blobs/")?;
    // Belt and braces: the name must be exactly one normal path component.
    let path = std::path::Path::new(name);
    let mut comps = path.components();
    match (comps.next(), comps.next()) {
        (Some(std::path::Component::Normal(_)), None) => Some(name.to_string()),
        _ => None,
    }
}

/// Confirm `candidate` resolves inside `base`, defeating any residual traversal.
fn path_is_contained(base: &std::path::Path, candidate: &std::path::Path) -> bool {
    let base = match base.canonicalize() {
        Ok(b) => b,
        Err(_) => base.to_path_buf(),
    };
    // The target may not exist yet, so canonicalise its parent instead.
    let parent = candidate.parent().unwrap_or(candidate);
    let parent = match parent.canonicalize() {
        Ok(p) => p,
        Err(_) => return false,
    };
    parent.starts_with(&base)
}

pub struct BackupSummary {
    pub clips: usize,
    pub folders: usize,
    pub snippets: usize,
    pub images: usize,
}

/// Write a full backup archive to `dest`.
pub fn export(store: &crate::store::Store, dest: &Path) -> Result<BackupSummary, String> {
    let clips = store.all_clips(100_000)?;
    let folders = store.folder_counts()?;
    let snippets = store.list_snippets()?;
    let settings = store.settings()?;

    let file = std::fs::File::create(dest).map_err(|e| format!("create backup file: {e}"))?;
    let mut zip = zip::ZipWriter::new(file);
    let opts: zip::write::FileOptions<'_, ()> =
        zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let mut manifest = serde_json::json!({
        "format": "clipbord-backup",
        "version": FORMAT_VERSION,
        "createdAt": crate::now_ms(),
        "appVersion": env!("CARGO_PKG_VERSION"),
        "folders": folders.iter().filter(|f| !f.auto).map(|f| serde_json::json!({
            "id": f.id, "name": f.name, "colour": f.colour,
        })).collect::<Vec<_>>(),
        "settings": serde_json::to_value(&settings).unwrap_or(serde_json::Value::Null),
        "snippets": snippets,
    });

    // Record clips without their blob paths; images travel as archive entries.
    let mut clip_records = Vec::with_capacity(clips.len());
    let mut images = 0usize;
    for c in &clips {
        let mut rec = serde_json::to_value(c).map_err(|e| format!("serialise clip: {e}"))?;
        if let Some(blob) = &c.blob_path {
            let name = format!("blobs/{}.png", c.hash);
            if let Ok(bytes) = std::fs::read(blob) {
                zip.start_file(name.clone(), opts).map_err(|e| format!("write blob entry: {e}"))?;
                zip.write_all(&bytes).map_err(|e| format!("write blob bytes: {e}"))?;
                images += 1;
            }
            if let Some(obj) = rec.as_object_mut() {
                obj.insert("blobPath".into(), serde_json::Value::Null);
                obj.insert("blobEntry".into(), serde_json::Value::String(name));
            }
        }
        clip_records.push(rec);
    }
    manifest["clips"] = serde_json::Value::Array(clip_records);

    zip.start_file("manifest.json", opts).map_err(|e| format!("write manifest: {e}"))?;
    zip.write_all(
        serde_json::to_string_pretty(&manifest)
            .map_err(|e| format!("serialise manifest: {e}"))?
            .as_bytes(),
    )
    .map_err(|e| format!("write manifest bytes: {e}"))?;

    zip.finish().map_err(|e| format!("finalise archive: {e}"))?;

    Ok(BackupSummary {
        clips: clips.len(),
        folders: folders.iter().filter(|f| !f.auto).count(),
        snippets: snippets.len(),
        images,
    })
}

/// Read a backup archive back into the store. Existing rows with the same hash are skipped.
pub fn import(store: &crate::store::Store, src: &Path) -> Result<BackupSummary, String> {
    let file = std::fs::File::open(src).map_err(|e| format!("open backup: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("read archive: {e}"))?;

    let mut manifest_text = String::new();
    archive
        .by_name("manifest.json")
        .map_err(|_| "This file is not a Clipbord backup (no manifest.json).".to_string())?
        .read_to_string(&mut manifest_text)
        .map_err(|e| format!("read manifest: {e}"))?;

    let manifest: serde_json::Value =
        serde_json::from_str(&manifest_text).map_err(|e| format!("parse manifest: {e}"))?;

    if manifest.get("format").and_then(|v| v.as_str()) != Some("clipbord-backup") {
        return Err("This archive was not produced by Clipbord.".into());
    }

    // Restore folders first so clips have somewhere to land.
    let mut folders = 0usize;
    if let Some(arr) = manifest.get("folders").and_then(|v| v.as_array()) {
        for f in arr {
            let id = f.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let colour = f.get("colour").and_then(|v| v.as_str()).unwrap_or("#a6b0c4");
            if !id.is_empty() && !name.is_empty() && store.create_folder(id, name, colour).is_ok() {
                folders += 1;
            }
        }
    }

    let mut snippets = 0usize;
    if let Some(arr) = manifest.get("snippets").and_then(|v| v.as_array()) {
        for s in arr {
            if let Ok(sn) = serde_json::from_value::<Snippet>(s.clone()) {
                if store.save_snippet(&sn).is_ok() {
                    snippets += 1;
                }
            }
        }
    }

    // Extract image entries to the blob directory.
    let mut images = 0usize;
    let mut blobs_on_disk: Vec<(String, std::path::PathBuf)> = Vec::new();
    let mut blob_entries: Vec<String> = Vec::new();
    for i in 0..archive.len().min(MAX_ARCHIVE_ENTRIES) {
        let name = archive.by_index(i).map(|f| f.name().to_string()).unwrap_or_default();
        if is_safe_blob_entry(&name) {
            blob_entries.push(name);
        }
    }

    for entry in blob_entries {
        // is_safe_blob_entry already guaranteed a bare, hex-named ".png", so this
        // unwrap cannot reintroduce a separator.
        let file_name = match safe_blob_file_name(&entry) {
            Some(n) => n,
            None => continue,
        };
        let mut buf = Vec::new();
        if let Ok(f) = archive.by_name(&entry) {
            // Refuse decompression bombs: check the declared size before allocating.
            if f.size() > MAX_BLOB_BYTES {
                continue;
            }
            // Cap the read as well, in case the declared size lies.
            if f.take(MAX_BLOB_BYTES + 1).read_to_end(&mut buf).is_err() || buf.len() as u64 > MAX_BLOB_BYTES {
                continue;
            }
            let dest = store.blob_dir.join(&file_name);
            // Final containment check: the resolved target must stay inside blob_dir.
            if !path_is_contained(&store.blob_dir, &dest) {
                continue;
            }
            if std::fs::write(&dest, &buf).is_ok() {
                blobs_on_disk.push((entry, dest));
                images += 1;
            }
        }
    }

    let mut clips = 0usize;
    if let Some(arr) = manifest.get("clips").and_then(|v| v.as_array()) {
        for c in arr {
            let hash = c.get("hash").and_then(|v| v.as_str()).unwrap_or("");
            if hash.is_empty() || store.exists_hash(hash).unwrap_or(false) {
                continue;
            }
            let entry = c.get("blobEntry").and_then(|v| v.as_str());
            let blob_path = entry
                .and_then(|e| blobs_on_disk.iter().find(|(n, _)| n == e).map(|(_, p)| p.clone()))
                .map(|p| p.to_string_lossy().into_owned());

            let clip = Clip {
                id: 0,
                hash: hash.to_string(),
                kind: ClipKind::from_str(c.get("kind").and_then(|v| v.as_str()).unwrap_or("text")),
                folder: c
                    .get("folder")
                    .and_then(|v| v.as_str())
                    .unwrap_or("notes")
                    .to_string(),
                content: c.get("content").and_then(|v| v.as_str()).map(String::from),
                preview: c.get("preview").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                blob_path,
                byte_size: c.get("byteSize").and_then(|v| v.as_i64()).unwrap_or(0),
                source_app: c.get("sourceApp").and_then(|v| v.as_str()).map(String::from),
                ocr_text: c.get("ocrText").and_then(|v| v.as_str()).map(String::from),
                pinned: c.get("pinned").and_then(|v| v.as_bool()).unwrap_or(false),
                locked: c.get("locked").and_then(|v| v.as_bool()).unwrap_or(false),
                copy_count: c.get("copyCount").and_then(|v| v.as_i64()).unwrap_or(0),
                created_at: c.get("createdAt").and_then(|v| v.as_i64()).unwrap_or_else(crate::now_ms),
                updated_at: c.get("updatedAt").and_then(|v| v.as_i64()).unwrap_or_else(crate::now_ms),
                expires_at: c.get("expiresAt").and_then(|v| v.as_i64()),
            };
            if store.insert_or_touch(&clip).is_ok() {
                clips += 1;
            }
        }
    }

    if let Some(s) = manifest.get("settings") {
        if let Ok(parsed) = serde_json::from_value::<Settings>(s.clone()) {
            let _ = store.save_settings(&parsed);
        }
    }

    Ok(BackupSummary { clips, folders, snippets, images })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(n: usize) -> String {
        "a".repeat(n)
    }

    #[test]
    fn accepts_the_names_our_exporter_produces() {
        assert!(is_safe_blob_entry(&format!("blobs/{}.png", hex(64))));
        assert!(is_safe_blob_entry("blobs/abc-123_X.png"));
        assert_eq!(
            safe_blob_file_name(&format!("blobs/{}.png", hex(64))),
            Some(format!("{}.png", hex(64)))
        );
    }

    #[test]
    fn rejects_zip_slip_in_both_separator_conventions() {
        // The exact payload that escaped the blob directory before the fix:
        // rsplit('/') returned "..\\..\\..\\..\\evil.png", and the backslashes
        // were then treated as separators by the Windows filesystem.
        assert!(!is_safe_blob_entry(r"blobs/..\..\..\..\evil.png"));
        assert!(!is_safe_blob_entry("blobs/../../evil.png"));
        assert!(!is_safe_blob_entry("blobs/..\\evil.png"));
        assert!(!is_safe_blob_entry("blobs/./evil.png"));
        assert!(!is_safe_blob_entry("blobs/sub/evil.png"));
        assert!(!is_safe_blob_entry("blobs/sub\\evil.png"));
    }

    #[test]
    fn rejects_absolute_paths_and_drive_prefixes() {
        assert!(!is_safe_blob_entry(r"blobs/C:\Windows\evil.png"));
        assert!(!is_safe_blob_entry(r"blobs/C:/Windows/evil.png"));
        assert!(!is_safe_blob_entry("blobs/\\server\\share\\evil.png"));
        assert!(!is_safe_blob_entry("C:/evil.png"));
    }

    #[test]
    fn rejects_nul_and_control_characters() {
        assert!(!is_safe_blob_entry("blobs/evil\0.png"));
        assert!(!is_safe_blob_entry("blobs/ev\ril.png"));
        assert!(!is_safe_blob_entry("blobs/ev\nil.png"));
    }

    #[test]
    fn rejects_entries_outside_the_blobs_prefix() {
        assert!(!is_safe_blob_entry("clipbord.db"));
        assert!(!is_safe_blob_entry("vault.salt"));
        assert!(!is_safe_blob_entry("../blobs/x.png"));
        assert!(!is_safe_blob_entry("blobs"));
        assert!(!is_safe_blob_entry("blobs/"));
    }

    #[test]
    fn rejects_non_png_and_overlong_stems() {
        assert!(!is_safe_blob_entry("blobs/x.exe"));
        assert!(!is_safe_blob_entry("blobs/x.png.exe"));
        assert!(!is_safe_blob_entry("blobs/.png"));
        // 129 hex chars exceeds the 128-char stem cap.
        assert!(!is_safe_blob_entry(&format!("blobs/{}.png", hex(129))));
        // 128 is still fine.
        assert!(is_safe_blob_entry(&format!("blobs/{}.png", hex(128))));
    }

    #[test]
    fn rejects_stems_with_disallowed_characters() {
        assert!(!is_safe_blob_entry("blobs/ab c.png"));
        assert!(!is_safe_blob_entry("blobs/ab*.png"));
        assert!(!is_safe_blob_entry("blobs/ab|c.png"));
        assert!(!is_safe_blob_entry("blobs/ab?c.png"));
        assert!(!is_safe_blob_entry("blobs/ab\"c.png"));
        assert!(!is_safe_blob_entry("blobs/ab<c>.png"));
    }

    #[test]
    fn path_containment_holds_inside_and_fails_outside() {
        let base = std::env::temp_dir().join("clipbord-containment-test");
        let _ = std::fs::create_dir_all(&base);
        let inside = base.join("ok.png");
        let _ = std::fs::write(&inside, b"x");
        assert!(path_is_contained(&base, &inside));

        let outside = std::env::temp_dir().join("clipbord-escaped.png");
        assert!(!path_is_contained(&base, &outside));
    }
}
