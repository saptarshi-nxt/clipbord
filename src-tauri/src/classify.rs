//! Heuristic classification of captured text into a clip kind and auto folder.

use crate::model::ClipKind;
use regex::Regex;
use std::sync::OnceLock;

fn re(pattern: &str) -> &'static Regex {
    // Compiled once per unique pattern; patterns here are static so the cache is small.
    static CACHE: OnceLock<std::sync::Mutex<std::collections::HashMap<String, &'static Regex>>> =
        OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let mut guard = cache.lock().unwrap();
    if let Some(r) = guard.get(pattern) {
        return r;
    }
    let compiled: &'static Regex = Box::leak(Box::new(Regex::new(pattern).expect("valid regex")));
    guard.insert(pattern.to_string(), compiled);
    compiled
}

/// Classify a text payload. Order matters: more specific kinds win.
/// Largest number of bytes examined when classifying a clip.
const SAMPLE_BYTES: usize = 8000;

/// Truncate a string to at most `max` bytes, on a UTF-8 character boundary.
///
/// Slicing a `&str` at a fixed byte index panics when that index lands inside a
/// multi-byte character, and clipboard text is arbitrary, so every boundary is
/// walked back to a valid one first.
pub fn floor_char_boundary(s: &str, max: usize) -> usize {
    if max >= s.len() {
        return s.len();
    }
    let mut i = max;
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

pub fn classify(text: &str) -> ClipKind {
    let t = text.trim();
    if t.is_empty() {
        return ClipKind::Text;
    }
    let sample = &t[..floor_char_boundary(t, SAMPLE_BYTES)];

    if is_files(sample) {
        return ClipKind::Files;
    }
    if is_colour(sample) {
        return ClipKind::Colour;
    }
    if is_contact(sample) {
        return ClipKind::Contact;
    }
    if is_table(sample) {
        return ClipKind::Data;
    }
    if is_json_or_xml(sample) {
        return ClipKind::Data;
    }
    if is_code(sample) {
        return ClipKind::Code;
    }
    // A bare URL (or a few of them) with no surrounding prose is a link.
    if is_link(sample) {
        return ClipKind::Link;
    }
    if is_chat(sample) {
        return ClipKind::Text;
    }
    ClipKind::Text
}

/// A folder override for kinds that map onto a more specific auto folder.
pub fn folder_for(kind: ClipKind, text: &str) -> &'static str {
    match kind {
        ClipKind::Text => {
            if is_chat(text) {
                "chats"
            } else if is_prose_with_links(text) {
                "web"
            } else {
                "notes"
            }
        }
        // A file list that is entirely images belongs under Images, not Files.
        ClipKind::Files => {
            if is_image_file_list(text) {
                "images"
            } else {
                "files"
            }
        }
        other => other.default_folder(),
    }
}

/// True when every path in a file list has an image extension.
///
/// Copying a `.jpg` or `.png` in Explorer puts a `CF_HDROP` path list on the
/// clipboard, which previously filed every picture under "Files" and looked
/// like Clipbord was mis-classifying Windows copies.
pub fn is_image_file_list(s: &str) -> bool {
    let paths: Vec<&str> = s.lines().filter(|l| !l.trim().is_empty()).collect();
    if paths.is_empty() {
        return false;
    }
    // Extensions are checked on the file name so a directory called "images"
    // (which has no extension) is not mistaken for a picture.
    all_have_extension(s, IMAGE_EXTS)
        && paths.iter().all(|p| {
            let trimmed = p.trim();
            !trimmed.is_empty()
                && !trimmed.ends_with(['\\', '/'])
                && trimmed.rsplit(['\\', '/']).next().map(|n| n.contains('.')).unwrap_or(false)
        })
}

/// Image extensions that Windows shell treats as pictures.
const IMAGE_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "jfif", "gif", "bmp", "webp", "tif", "tiff",
    "heic", "heif", "avif", "ico", "svg", "raw", "cr2", "nef", "arw", "dng",
];

/// True when a path list is made of files with any of these extensions.
pub fn all_have_extension(s: &str, exts: &[&str]) -> bool {
    let paths: Vec<&str> = s.lines().filter(|l| !l.trim().is_empty()).collect();
    if paths.is_empty() {
        return false;
    }
    paths.iter().all(|p| {
        p.rsplit('.')
            .next()
            .map(|e| exts.contains(&e.to_ascii_lowercase().as_str()))
            .unwrap_or(false)
    })
}

fn is_files(s: &str) -> bool {
    let lines: Vec<&str> = s.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.len() > 40 {
        return false;
    }
    let looks_like_path = |l: &str| {
        let l = l.trim();
        (l.len() > 3)
            && (re(r"^[A-Za-z]:\\").is_match(l)
                || l.starts_with("\\\\")
                || l.starts_with("file:///"))
    };
    let n = lines.iter().filter(|l| looks_like_path(l)).count();
    n > 0 && n == lines.len()
}

fn is_colour(s: &str) -> bool {
    let one_line = s.lines().count() <= 3;
    one_line
        && re(r"^#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$").is_match(s.trim())
}

fn is_contact(s: &str) -> bool {
    if s.lines().count() > 12 {
        return false;
    }
    let email = re(r"[\w.+-]+@[\w-]+\.[\w.-]+").is_match(s);
    let phone = re(r"(?:\+\d{1,3}[\s-]?)?(?:\(\d{3}\)|\d{3})[\s.-]?\d{3}[\s.-]?\d{4}").is_match(s);
    // vCard payloads are unambiguous.
    let vcard = s.trim_start().starts_with("BEGIN:VCARD");
    vcard || (email && phone) || (vcard && email)
}

fn is_table(s: &str) -> bool {
    let lines: Vec<&str> = s.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.len() < 2 {
        return false;
    }
    let tabbed = lines.iter().filter(|l| l.matches('\t').count() >= 1).count();
    let piped = lines.iter().filter(|l| l.matches('|').count() >= 2).count();
    let commas = lines.iter().filter(|l| l.matches(',').count() >= 2).count();
    let consistent = |count: usize| count >= 2 && count * 10 >= lines.len() * 6;
    consistent(tabbed) || consistent(piped) || consistent(commas)
}

fn is_json_or_xml(s: &str) -> bool {
    let t = s.trim();
    let json = (t.starts_with('{') && t.ends_with('}')) || (t.starts_with('[') && t.ends_with(']'));
    if json && serde_json::from_str::<serde_json::Value>(t).is_ok() {
        return true;
    }
    let xml = t.starts_with("<?xml") || (t.starts_with('<') && t.ends_with('>') && t.contains("</"));
    xml
}

fn is_code(s: &str) -> bool {
    let _ = re(r"\b(fn|def|class|struct|impl|enum|interface|public|private|protected)\b");
    let lines: Vec<&str> = s.lines().collect();
    let mut score = 0i32;

    if re(r"(?m)^\s*(?:fn|pub fn|def|class|struct|impl|enum|interface|func|package|import|use|#include|from)\s")
        .is_match(s)
    {
        score += 3;
    }
    if re(r"(?m)^\s*(?://|#|/\*|\*|<!--)").is_match(s) {
        score += 1;
    }
    if re(r"(?m)(=>|->|::|\{\s*$|;\s*$)").is_match(s) {
        score += 2;
    }
    if re(r"(?m)^\s{2,}\S").is_match(s) && lines.len() > 3 {
        score += 1;
    }
    if re(r"\b(const|let|var|return|async|await|export|function|=>)\b").is_match(s) {
        score += 2;
    }
    if re(r"(?m)^\s*(\}|\{|\))\s*$").is_match(s) {
        score += 1;
    }
    if re(r"</?[a-zA-Z][\w-]*(\s[^>]*)?>").is_match(s) && s.contains("</") {
        score += 1;
    }
    if re(r"(SELECT|INSERT|UPDATE|DELETE)\s+.+\s+(FROM|INTO|SET|WHERE)\b").is_match(s) {
        score += 3;
    }
    if re(r"(?m)^\s*(pip|npm|yarn|pnpm|cargo|git|docker|kubectl|apt|choco|winget)\s+\w").is_match(s) {
        score += 3;
    }
    if re(r"\$\s*\w+|\bEXPORT\b|(?m)^\s*[A-Z_]{3,}=").is_match(s) {
        score += 2;
    }
    // Guard against prose that merely contains a code word.
    if score >= 3 && lines.len() <= 400 {
        return true;
    }
    false
}

fn is_link(s: &str) -> bool {
    let t = s.trim();
    if t.contains(char::is_whitespace) {
        return false;
    }
    re(r"^(https?://|www\.)\S+$").is_match(t) || re(r"^[\w.-]+\.[a-z]{2,}(/\S*)?$").is_match(t)
}

fn is_prose_with_links(s: &str) -> bool {
    s.len() > 120 && re(r"https?://\S+").is_match(s)
}

fn is_chat(s: &str) -> bool {
    re(r"(?m)^\s*(\[?\d{1,2}:\d{2}(:\d{2})?\s?(AM|PM)?\]?\s*)?[A-Z][\w .'-]{1,24}:\s+\S")
        .is_match(s)
        && s.lines().count() >= 2
}

/// Human-readable, single-line preview used in list rows.
pub fn make_preview(kind: ClipKind, text: &str, max: usize) -> String {
    let collapsed = match kind {
        ClipKind::Code => text.trim().to_string(),
        _ => text.split_whitespace().collect::<Vec<_>>().join(" "),
    };
    truncate_chars(&collapsed, max)
}

pub fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// SHA-256 of the payload plus its kind, so identical text and identical images
/// deduplicate while differing only when the content actually differs.
pub fn hash_payload(kind: ClipKind, bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(kind.as_str().as_bytes());
    h.update(b"\x00");
    h.update(bytes);
    format!("{:x}", h.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_image_file_lists_as_images() {
        // Copying a picture in Explorer yields a CF_HDROP path list.
        assert!(is_image_file_list(r"C:\Users\me\Pictures\holiday.jpg"));
        assert!(is_image_file_list(r"C:\a\b.PNG"));
        assert!(is_image_file_list("C:\\a\\one.jpeg\nC:\\a\\two.webp"));
        assert!(is_image_file_list(r"\\server\share\scan.tiff"));
    }

    #[test]
    fn non_image_file_lists_stay_files() {
        assert!(!is_image_file_list(r"C:\a\report.pdf"));
        assert!(!is_image_file_list(r"C:\a\notes.txt"));
        // A mixed list is a general file copy, not an album.
        assert!(!is_image_file_list("C:\\a\\pic.png\nC:\\a\\doc.pdf"));
        assert!(!is_image_file_list(""));
        assert!(!is_image_file_list("no extension here"));
    }

    #[test]
    fn image_extension_checks_ignore_directories() {
        // "images" is a directory name, not an extension.
        assert!(!is_image_file_list(r"C:\Users\me\images"));
        assert!(is_image_file_list(r"C:\Users\me\images\a.png"));
        // A dot in a parent folder must not be mistaken for the file extension.
        assert!(!is_image_file_list(r"C:\my.backup\file"));
    }

    #[test]
    fn folder_for_routes_image_file_lists_to_images() {
        assert_eq!(folder_for(ClipKind::Files, r"C:\a\b.jpg"), "images");
        assert_eq!(folder_for(ClipKind::Files, r"C:\a\b.zip"), "files");
    }

    #[test]
    fn floor_char_boundary_handles_multibyte_text() {
        // 'é' is two bytes; slicing at 1 would panic without the boundary walk.
        let s = "aé";
        assert_eq!(floor_char_boundary(s, 2), 1);
        assert_eq!(floor_char_boundary(s, 1), 1);
        assert_eq!(floor_char_boundary(s, 3), 3);
        // Emoji are four bytes.
        let e = "😀";
        assert_eq!(floor_char_boundary(e, 2), 0);
        assert_eq!(floor_char_boundary(e, 4), 4);
        // A boundary beyond the end clamps to the length.
        assert_eq!(floor_char_boundary("abc", 99), 3);
    }

    #[test]
    fn classify_does_not_panic_on_large_multibyte_input() {
        // This is the regression guard for the sampled-slice panic: 8 KB of
        // three-byte characters puts byte 8000 mid-character.
        let text = "测".repeat(6000);
        let _ = classify(&text);
        let _ = make_preview(ClipKind::Text, &text, 180);
    }

    #[test]
    fn truncate_chars_respects_char_count() {
        let out = truncate_chars("héllo wörld", 5);
        assert_eq!(out.chars().count(), 5);
        assert!(out.ends_with('…'));
    }

    #[test]
    fn all_have_extension_requires_every_entry_to_match() {
        assert!(all_have_extension("C:\\a\\b.png", IMAGE_EXTS));
        assert!(all_have_extension("C:\\a\\b.png\nC:\\a\\c.jpg", IMAGE_EXTS));
        // One mismatch means the whole list is not an image list.
        assert!(!all_have_extension("C:\\a\\b.png\nC:\\a\\c.txt", IMAGE_EXTS));
        assert!(!all_have_extension("", IMAGE_EXTS));
    }

    #[test]
    fn image_file_list_rejects_directory_only_paths() {
        // A folder named "images" has no file extension at all.
        assert!(!is_image_file_list(r"C:\Users\me\images"));
        // Trailing separator means a directory, not a file.
        assert!(!is_image_file_list(r"C:\Users\me\pictures\"));
        assert!(is_image_file_list(r"C:\Users\me\pictures\a.png"));
    }
}
