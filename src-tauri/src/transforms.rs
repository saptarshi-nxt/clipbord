//! Text transformations exposed in the clip preview pane.

/// Apply a named transformation to text. Unknown names return the input unchanged.
pub fn apply(name: &str, input: &str) -> Result<String, String> {
    let s = input;
    let out = match name {
        "upper" => s.to_uppercase(),
        "lower" => s.to_lowercase(),
        "title" => title_case(s),
        "sentence" => sentence_case(s),
        "trim" => s.lines().map(|l| l.trim()).collect::<Vec<_>>().join("\n").trim().to_string(),
        "snake" => join_words(s, '_', false),
        "kebab" => join_words(s, '-', false),
        "camel" => camel_case(s),
        "pascal" => camel_case(s).chars().enumerate().fold(String::new(), |mut acc, (i, c)| {
            if i == 0 {
                acc.extend(c.to_uppercase());
            } else {
                acc.push(c);
            }
            acc
        }),
        "constant" => join_words(s, '_', true),
        "slug" => slug(s),
        "reverse" => s.chars().rev().collect(),
        "sort-lines" => sorted_lines(s, false, false),
        "sort-lines-desc" => sorted_lines(s, true, false),
        "unique-lines" => sorted_lines(s, false, true),
        "number-lines" => number_lines(s),
        "strip-empty-lines" => s.lines().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\n"),
        "single-line" => s.split_whitespace().collect::<Vec<_>>().join(" "),
        "wrap80" => wrap(s, 80),
        "indent4" => s.lines().map(|l| format!("    {l}")).collect::<Vec<_>>().join("\n"),
        "dedent" => dedent(s),
        "strip-html" => strip_html(s),
        "strip-markdown" => strip_markdown(s),
        "encode-url" => url_encode(s),
        "decode-url" => url_decode(s)?,
        "base64-encode" => {
            use base64::Engine;
            base64::engine::general_purpose::STANDARD.encode(s.as_bytes())
        }
        "base64-decode" => {
            use base64::Engine;
            let raw = base64::engine::general_purpose::STANDARD
                .decode(s.trim())
                .map_err(|_| "Input is not valid Base64.".to_string())?;
            String::from_utf8(raw).map_err(|_| "Decoded bytes are not valid UTF-8.".to_string())?
        }        "sha256" => {
            use sha2::{Digest, Sha256};
            let mut h = Sha256::new();
            h.update(s.as_bytes());
            format!("{:x}", h.finalize())
        }
        "count" => count_stats(s),
        "json-format" => match serde_json::from_str::<serde_json::Value>(s.trim()) {
            Ok(v) => serde_json::to_string_pretty(&v).map_err(|e| format!("format json: {e}"))?,
            Err(e) => return Err(format!("Not valid JSON: {e}")),
        },
        "json-minify" => match serde_json::from_str::<serde_json::Value>(s.trim()) {
            Ok(v) => serde_json::to_string(&v).map_err(|e| format!("minify json: {e}"))?,
            Err(e) => return Err(format!("Not valid JSON: {e}")),
        },
        "quotes-smart" => smart_quotes(s),
        "quotes-straight" => s.replace(['\u{2018}', '\u{2019}'], "'").replace(['\u{201C}', '\u{201D}'], "\""),
        "tab-to-space" => s.replace('\t', "    "),
        "space-to-tab" => s.replace("    ", "\t"),
        "crlf-to-lf" => s.replace("\r\n", "\n"),
        "lf-to-crlf" => s.replace("\r\n", "\n").replace('\n', "\r\n"),
        other => return Err(format!("Unknown transformation: {other}")),
    };
    Ok(out)
}

pub const TRANSFORMS: &[(&str, &str, &str)] = &[
    ("upper", "UPPERCASE", "text"),
    ("lower", "lowercase", "text"),
    ("title", "Title Case", "text"),
    ("sentence", "Sentence case", "text"),
    ("trim", "Trim each line", "text"),
    ("snake", "snake_case", "code"),
    ("kebab", "kebab-case", "code"),
    ("camel", "camelCase", "code"),
    ("pascal", "PascalCase", "code"),
    ("constant", "CONSTANT_CASE", "code"),
    ("slug", "url-slug", "code"),
    ("json-format", "Format JSON", "code"),
    ("json-minify", "Minify JSON", "code"),
    ("indent4", "Indent 4 spaces", "code"),
    ("dedent", "Remove indentation", "code"),
    ("tab-to-space", "Tabs to spaces", "code"),
    ("space-to-tab", "Spaces to tabs", "code"),
    ("crlf-to-lf", "CRLF to LF", "code"),
    ("lf-to-crlf", "LF to CRLF", "code"),
    ("sort-lines", "Sort lines A→Z", "lines"),
    ("sort-lines-desc", "Sort lines Z→A", "lines"),
    ("unique-lines", "Remove duplicate lines", "lines"),
    ("number-lines", "Number lines", "lines"),
    ("strip-empty-lines", "Strip empty lines", "lines"),
    ("single-line", "Join into one line", "lines"),
    ("wrap80", "Wrap at 80 columns", "lines"),
    ("strip-html", "Strip HTML tags", "web"),
    ("strip-markdown", "Strip Markdown", "web"),
    ("encode-url", "URL encode", "web"),
    ("decode-url", "URL decode", "web"),
    ("base64-encode", "Base64 encode", "data"),
    ("base64-decode", "Base64 decode", "data"),
    ("sha256", "SHA-256 hash", "data"),
    ("count", "Count words / lines", "data"),
    ("reverse", "Reverse text", "text"),
    ("quotes-smart", "Straight → smart quotes", "text"),
    ("quotes-straight", "Smart → straight quotes", "text"),
];

fn words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for c in s.chars() {
        if c.is_alphanumeric() {
            if c.is_uppercase() && prev_lower && !cur.is_empty() {
                out.push(cur.clone());
                cur.clear();
            }
            prev_lower = c.is_lowercase() || c.is_numeric();
            cur.push(c);
        } else {
            if !cur.is_empty() {
                out.push(cur.clone());
                cur.clear();
            }
            prev_lower = false;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn join_words(s: &str, sep: char, upper: bool) -> String {
    let w = words(s);
    let joined = w.join(&sep.to_string());
    if upper { joined.to_uppercase() } else { joined.to_lowercase() }
}

fn camel_case(s: &str) -> String {
    let w = words(s);
    let mut out = String::new();
    for (i, word) in w.iter().enumerate() {
        let lower = word.to_lowercase();
        if i == 0 {
            out.push_str(&lower);
        } else {
            let mut cs = lower.chars();
            if let Some(f) = cs.next() {
                out.extend(f.to_uppercase());
                out.push_str(cs.as_str());
            }
        }
    }
    out
}

fn title_case(s: &str) -> String {
    s.split_inclusive(|c: char| c.is_whitespace())
        .map(|chunk| {
            let mut cs = chunk.chars();
            match cs.next() {
                Some(f) if f.is_alphabetic() => {
                    let mut o = String::new();
                    o.extend(f.to_uppercase());
                    o.push_str(&cs.as_str().to_lowercase());
                    o
                }
                _ => chunk.to_string(),
            }
        })
        .collect()
}

fn sentence_case(s: &str) -> String {
    let lower = s.to_lowercase();
    let mut out = String::with_capacity(lower.len());
    let mut start = true;
    for c in lower.chars() {
        if start && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            start = false;
        } else {
            out.push(c);
            if matches!(c, '.' | '!' | '?' | '\n') {
                start = true;
            }
        }
    }
    out
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for c in s.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    out.trim_end_matches('-').to_string()
}

fn sorted_lines(s: &str, desc: bool, unique: bool) -> String {
    let mut lines: Vec<&str> = s.lines().collect();
    lines.sort_unstable();
    if desc {
        lines.reverse();
    }
    if unique {
        lines.dedup();
    }
    lines.join("\n")
}

fn number_lines(s: &str) -> String {
    let width = s.lines().count().to_string().len();
    s.lines()
        .enumerate()
        .map(|(i, l)| format!("{:>width$}. {l}", i + 1, width = width))
        .collect::<Vec<_>>()
        .join("\n")
}

fn wrap(s: &str, width: usize) -> String {
    let mut out = Vec::new();
    for line in s.lines() {
        let mut cur = String::new();
        for word in line.split_whitespace() {
            if cur.is_empty() {
                cur.push_str(word);
            } else if cur.chars().count() + 1 + word.chars().count() <= width {
                cur.push(' ');
                cur.push_str(word);
            } else {
                out.push(std::mem::take(&mut cur));
                cur.push_str(word);
            }
        }
        out.push(cur);
    }
    out.join("\n")
}

fn dedent(s: &str) -> String {
    let min = s
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    s.lines().map(|l| if l.len() >= min { &l[min..] } else { l.trim_start() }).collect::<Vec<_>>().join("\n")
}

fn strip_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn strip_markdown(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for line in s.lines() {
        let mut l = line.trim_start();
        // Drop heading and blockquote markers.
        l = l.trim_start_matches('#').trim_start();
        l = l.trim_start_matches('>').trim_start();
        if l.starts_with("```") {
            continue;
        }
        let mut cleaned = String::with_capacity(l.len());
        let chars: Vec<char> = l.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            // Inline code and links: [text](url) -> text
            if chars[i] == '[' {
                if let Some(close) = chars[i..].iter().position(|&c| c == ']') {
                    let text: String = chars[i + 1..i + close].iter().collect();
                    let after = i + close + 1;
                    if after < chars.len() && chars[after] == '(' {
                        if let Some(paren) = chars[after..].iter().position(|&c| c == ')') {
                            cleaned.push_str(&text);
                            i = after + paren + 1;
                            continue;
                        }
                    }
                }
            }
            match chars[i] {
                '*' | '_' | '`' | '~' => {}
                _ => cleaned.push(chars[i]),
            }
            i += 1;
        }
        out.push_str(&cleaned);
        out.push('\n');
    }
    out.trim_end().to_string()
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn url_decode(s: &str) -> Result<String, String> {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3])
                    .map_err(|_| "Malformed percent-encoding.".to_string())?;
                let v = u8::from_str_radix(hex, 16)
                    .map_err(|_| "Malformed percent-encoding.".to_string())?;
                out.push(v);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

fn count_stats(s: &str) -> String {
    let words = s.split_whitespace().count();
    let lines = s.lines().count();
    let chars = s.chars().count();
    format!("{words} words · {lines} lines · {chars} characters")
}

fn smart_quotes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_alnum = false;
    for c in s.chars() {
        match c {
            '"' => {
                out.push(if prev_alnum { '\u{201D}' } else { '\u{201C}' });
                prev_alnum = false;
            }
            '\'' => {
                out.push(if prev_alnum { '\u{2019}' } else { '\u{2018}' });
                prev_alnum = false;
            }
            _ => {
                if c.is_alphanumeric() {
                    prev_alnum = true;
                } else if !c.is_whitespace() {
                    prev_alnum = false;
                }
                out.push(c);
            }
        }
    }
    out
}
