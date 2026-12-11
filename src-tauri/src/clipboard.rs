//! Windows clipboard listener built on the Win32 clipboard format-listener chain.
//!
//! `AddClipboardFormatListener` posts `WM_CLIPBOARDUPDATE` to a hidden message-only
//! window. The listener runs on its own thread and hands payloads to a callback so
//! the UI thread is never blocked by a slow clipboard read.

#![cfg(windows)]

use crate::model::Capture;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};

pub enum ClipEvent {
    Captured(Capture),
    /// Clipboard changed but held nothing we record (e.g. proprietary formats).
    Empty,
}

/// Upper bound on files accepted from one CF_HDROP payload.
const MAX_CLIPBOARD_FILES: u32 = 4096;
/// Upper bound on decoded image pixels (~40 MP, comfortably above 8K).
const MAX_IMAGE_PIXELS: u64 = 40_000_000;

struct RawImage {
    png: Vec<u8>,
    width: u32,
    height: u32,
}

/// Registered callback invoked on the listener thread.
static SINK: OnceLock<Mutex<Box<dyn Fn(ClipEvent) + Send + 'static>>> = OnceLock::new();
static STOP_TX: OnceLock<Mutex<Option<Sender<()>>>> = OnceLock::new();
/// Set while Clipbord itself writes to the clipboard, so we do not re-capture our own paste.
pub static SELF_WRITE: OnceLock<Mutex<bool>> = OnceLock::new();

pub fn mark_self_write() {
    if let Some(m) = SELF_WRITE.get() {
        if let Ok(mut g) = m.lock() {
            *g = true;
        }
    }
}

fn take_self_write() -> bool {
    if let Some(m) = SELF_WRITE.get() {
        if let Ok(mut g) = m.lock() {
            let was = *g;
            *g = false;
            return was;
        }
    }
    false
}

pub fn is_running() -> bool {
    STOP_TX.get().map(|m| m.lock().map(|g| g.is_some()).unwrap_or(false)).unwrap_or(false)
}

/// Start the clipboard listener. Safe to call once; later calls are ignored.
pub fn start<F>(on_event: F) -> Result<(), String>
where
    F: Fn(ClipEvent) + Send + 'static,
{
    let _ = SELF_WRITE.set(Mutex::new(false));
    if is_running() {
        return Ok(());
    }
    let _ = SINK.set(Mutex::new(Box::new(on_event)));

    let (stop_tx, stop_rx) = channel::<()>();
    *STOP_TX.get_or_init(|| Mutex::new(None)).lock().map_err(|_| "stop lock")? = Some(stop_tx);

    std::thread::Builder::new()
        .name("clipboard-listener".into())
        .spawn(move || {
            if let Err(e) = listener_loop(stop_rx) {
                eprintln!("clipboard listener stopped: {e}");
            }
        })
        .map_err(|e| format!("spawn listener: {e}"))?;
    Ok(())
}

/// Tear down the listener and its message-only window.
pub fn stop() {
    if let Some(m) = STOP_TX.get() {
        if let Ok(mut g) = m.lock() {
            if let Some(tx) = g.take() {
                let _ = tx.send(());
            }
        }
    }
}

fn emit(ev: ClipEvent) {
    if let Some(m) = SINK.get() {
        if let Ok(g) = m.lock() {
            g(ev);
        }
    }
}

fn listener_loop(stop_rx: std::sync::mpsc::Receiver<()>) -> Result<(), String> {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::DataExchange::{
        AddClipboardFormatListener, RemoveClipboardFormatListener,
    };    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
        TranslateMessage, MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLIPBOARDUPDATE, WM_DESTROY,
        WNDCLASSW,
    };

    const CLASS_NAME: &str = "ClipbordClipboardListener";
    const WM_APP_QUIT: u32 = 0x8000 + 1;

    unsafe {
        let hinstance = GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW: {e}"))?;
        let class_wide = to_wide(CLASS_NAME);

        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: windows::core::PCWSTR(class_wide.as_ptr()),
            ..Default::default()
        };
        // A zero return can mean "already registered" on a restart; that is fine.
        RegisterClassW(&wc);

        // HWND_MESSAGE (-3) creates a message-only window: no UI, no taskbar entry.
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            windows::core::PCWSTR(class_wide.as_ptr()),
            windows::core::PCWSTR(class_wide.as_ptr()),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND(-3isize as *mut core::ffi::c_void)),
            None,
            Some(hinstance.into()),
            None,
        )
        .map_err(|e| format!("CreateWindowExW: {e}"))?;

        AddClipboardFormatListener(hwnd).map_err(|e| format!("AddClipboardFormatListener: {e}"))?;

        // Park the thread until stop() asks us to quit.
        let hwnd_raw = hwnd.0 as isize;
        std::thread::spawn(move || {
            let _ = stop_rx.recv();
            let h = HWND(hwnd_raw as *mut core::ffi::c_void);
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(h),
                WM_APP_QUIT,
                WPARAM(0),
                LPARAM(0),
            );
        });

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_APP_QUIT {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = RemoveClipboardFormatListener(hwnd);

        unsafe extern "system" fn wnd_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            match msg {
                WM_CLIPBOARDUPDATE => {
                    // Someone else owns the clipboard now; clear the self-write flag only
                    // when the update is not the one we caused.
                    if !take_self_write() {
                        // Never read the clipboard from inside the message handler. The
                        // process that just wrote it may still hold the lock while this
                        // notification is broadcast, so opening it here would block both
                        // parties. Read on a worker thread instead.
                        std::thread::spawn(|| match read_clipboard() {
                            Some(cap) => emit(ClipEvent::Captured(cap)),
                            None => emit(ClipEvent::Empty),
                        });
                    }
                    LRESULT(0)
                }
                WM_DESTROY => LRESULT(0),
                _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
            }
        }

        Ok(())
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Read the current clipboard, preferring image > files > text.
///
/// The clipboard is a single global resource: opening it blocks every other
/// process from writing. Each format is therefore read through its own
/// short-lived handle, and no handle is held while another is opened.
pub fn read_clipboard() -> Option<Capture> {
    // Node-style formats first, using a raw handle that is closed before arboard
    // ever touches the clipboard.
    if let Ok(files) = read_clipboard_files() {
        if !files.is_empty() {
            return Some(Capture::Files(files));
        }
    }

    // Image next: arboard holds the clipboard only for this block. The bitmap
    // header is attacker-controlled, so cap the pixel count before it is expanded
    // into memory (a crafted CF_DIBV5 can otherwise demand gigabytes).
    //
    // CF_DIB is present far more often than people expect (several Office and
    // browser copies publish one), so image capture keys off the decode actually
    // succeeding rather than off format availability.
    let image = read_with_retry(|cb| match cb.get_image() {
        Ok(img) => {
            let pixels = (img.width as u64).saturating_mul(img.height as u64);
            if pixels > MAX_IMAGE_PIXELS {
                diag_once(&format!("clipboard: image too large: {pixels} px"));
                return Ok(None);
            }
            match encode_rgba_png(&img) {
                Ok(cap) => Ok(Some(cap)),
                Err(e) => {
                    // A real encode failure will not fix itself on retry.
                    diag_once(&format!("clipboard: encode image failed: {e}"));
                    Ok(None)
                }
            }
        }
        // Only a definite "no image on the clipboard" is terminal. Every other
        // error is treated as contention and retried, because arboard surfaces
        // a locked clipboard as a plain error and matching on its message text
        // is unreliable across versions.
        Err(arboard::Error::ContentNotAvailable) => Ok(None),
        Err(e) => {
            diag_once(&format!("clipboard: get_image retrying after: {e}"));
            Err(())
        }
    });
    if let Some(cap) = image {
        return Some(Capture::Image { png: cap.png, width: cap.width, height: cap.height });
    }

    // Text last, again with its own handle.
    let text = read_with_retry(|cb| Ok(cb.get_text().ok()));
    match text {
        Some(t) if !t.trim().is_empty() => Some(Capture::Text(t)),
        _ => None,
    }
}

/// Open the clipboard on a fresh handle and run `read` against it.
///
/// Both the open and the read itself can fail transiently: Windows refuses
/// `OpenClipboard` while another process holds the lock, and `get_image` in
/// particular returns "not accessible due to being held by another party" when
/// the writing process has not finished publishing its data. Both cases are
/// retried, because the previous implementation returned as soon as the read
/// failed and silently dropped every contended image.
///
/// `read` returns `Ok(Some(v))` for a successful read, `Ok(None)` when the
/// clipboard genuinely holds nothing of this format, and `Err(when)` when the
/// attempt should be retried.
fn read_with_retry<T, F>(read: F) -> Option<T>
where
    F: Fn(&mut arboard::Clipboard) -> Result<Option<T>, ()>,
{
    // ~1.2s of backoff in total, which comfortably covers the window during
    // which the copying process still owns the clipboard.
    const ATTEMPTS: u32 = 16;

    for attempt in 0..ATTEMPTS {
        match arboard::Clipboard::new() {
            Ok(mut cb) => match read(&mut cb) {
                Ok(Some(v)) => return Some(v),
                // Nothing of this format: stop, no amount of retrying helps.
                Ok(None) => return None,
                // Contended: drop the handle and try again.
                Err(()) => {}
            },
            Err(e) => {
                diag_once(&format!("clipboard: open failed: {e}"));
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(20 + 10 * attempt as u64));
    }
    None
}

/// Log a message at most once per process run, so a persistent contention
/// problem is recorded without flooding the log on every clipboard update.
fn diag_once(msg: &str) {
    use std::collections::HashSet;
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let seen = SEEN.get_or_init(|| Mutex::new(HashSet::new()));
    if let Ok(mut g) = seen.lock() {
        if g.insert(msg.to_string()) {
            crate::diag(msg);
        }
    }
}

fn encode_rgba_png(img: &arboard::ImageData<'_>) -> Result<RawImage, String> {
    let w = img.width as u32;
    let h = img.height as u32;
    let buf: image::RgbaImage = image::ImageBuffer::from_raw(w, h, img.bytes.to_vec())
        .ok_or_else(|| "clipboard image had an unexpected byte length".to_string())?;

    let mut png = Vec::new();
    {
        let mut cursor = std::io::Cursor::new(&mut png);
        image::DynamicImage::ImageRgba8(buf)
            .write_to(&mut cursor, image::ImageFormat::Png)
            .map_err(|e| format!("encode clipboard image: {e}"))?;
    }
    Ok(RawImage { png, width: w, height: h })
}

/// Read `CF_HDROP` from the clipboard as a list of paths.
///
/// `OpenClipboard` fails transiently whenever another process is mid-write, so
/// this retries briefly before giving up. Every successful open is matched by a
/// close, including on the error paths.
#[cfg(windows)]
pub fn read_clipboard_files() -> Result<Vec<String>, String> {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::DataExchange::{
        GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    };
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

    const CF_HDROP_FORMAT: u32 = 15;

    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP_FORMAT).is_err() {
            return Ok(Vec::new());
        }

        // Wait for the clipboard to become available.
        let mut opened = false;
        for _ in 0..12 {
            if OpenClipboard(None).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        if !opened {
            return Ok(Vec::new());
        }
        // RAII guard: the clipboard is released on every exit path, including an
        // unwind. Leaving it open would block every other process on the desktop.
        let _guard = ClipGuard(true);

        (|| -> Result<Vec<String>, String> {
            let handle: HANDLE = GetClipboardData(CF_HDROP_FORMAT)
                .map_err(|e| format!("GetClipboardData(CF_HDROP): {e}"))?;
            let hdrop = HDROP(handle.0);
            // The clipboard is writable by any local process, so the reported file
            // count is untrusted: bound it before allocating.
            let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, None).min(MAX_CLIPBOARD_FILES);
            let mut out = Vec::with_capacity(count as usize);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, None);
                if len == 0 {
                    continue;
                }
                let mut buf = vec![0u16; len as usize + 1];
                let written = DragQueryFileW(hdrop, i, Some(&mut buf));
                if written > 0 {
                    out.push(String::from_utf16_lossy(&buf[..written as usize]));
                }
            }
            Ok(out)
        })()
    }
}

/// Closes the clipboard when dropped, so no early return or panic can leak it.
#[cfg(windows)]
struct ClipGuard(bool);

#[cfg(windows)]
impl Drop for ClipGuard {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: only ever constructed right after a successful OpenClipboard
            // on this same thread.
            unsafe {
                let _ = windows::Win32::System::DataExchange::CloseClipboard();
            }
        }
    }
}

/// Write text to the clipboard, marking the write so it is not re-captured.
pub fn set_clipboard_text(text: &str) -> Result<(), String> {
    mark_self_write();
    let mut cb = arboard::Clipboard::new().map_err(|e| format!("open clipboard: {e}"))?;
    cb.set_text(text.to_string()).map_err(|e| format!("set clipboard text: {e}"))
}

/// Write raw PNG bytes to the clipboard as an image.
pub fn set_clipboard_image(png: &[u8]) -> Result<(), String> {
    let img = image::load_from_memory(png).map_err(|e| format!("decode png: {e}"))?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    mark_self_write();
    let mut cb = arboard::Clipboard::new().map_err(|e| format!("open clipboard: {e}"))?;
    cb.set_image(arboard::ImageData {
        width: w as usize,
        height: h as usize,
        bytes: std::borrow::Cow::Owned(rgba.into_raw()),
    })
    .map_err(|e| format!("set clipboard image: {e}"))
}
