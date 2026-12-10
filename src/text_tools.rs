use std::collections::HashSet;

use base64::Engine as _;

pub fn format_json(input: &str) -> Result<String, String> {
    let value: serde_json::Value =
        serde_json::from_str(input).map_err(|e| format!("Некорректный JSON: {e}"))?;
    serde_json::to_string_pretty(&value).map_err(|e| format!("Ошибка форматирования JSON: {e}"))
}

pub fn minify_json(input: &str) -> Result<String, String> {
    let value: serde_json::Value =
        serde_json::from_str(input).map_err(|e| format!("Некорректный JSON: {e}"))?;
    serde_json::to_string(&value).map_err(|e| format!("Ошибка сжатия JSON: {e}"))
}

/// Lightweight XML indentation formatter without external dependencies.
pub fn format_xml(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_tag = false;
    for ch in trimmed.chars() {
        match ch {
            '<' => {
                let text = cur.trim();
                if !text.is_empty() {
                    tokens.push(text.to_string());
                }
                cur.clear();
                cur.push('<');
                in_tag = true;
            }
            '>' => {
                cur.push('>');
                tokens.push(cur.clone());
                cur.clear();
                in_tag = false;
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        tokens.push(cur.trim().to_string());
    }
    let _ = in_tag;

    let mut out = String::with_capacity(trimmed.len() + 64);
    let mut indent: usize = 0;

    for token in tokens {
        let is_closing = token.starts_with("</");
        let is_self_closing =
            token.ends_with("/>") || token.starts_with("<?") || token.starts_with("<!");
        let is_opening = token.starts_with('<') && !is_closing && !is_self_closing;

        if is_closing {
            indent = indent.saturating_sub(1);
        }
        if !out.is_empty() {
            out.push('\n');
        }
        for _ in 0..indent {
            out.push_str("  ");
        }
        out.push_str(&token);

        if is_opening {
            indent += 1;
        }
    }

    out
}

pub fn sort_lines(input: &str, ascending: bool) -> String {
    let mut lines: Vec<&str> = input.lines().collect();
    if ascending {
        lines.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b)));
    } else {
        lines.sort_by(|a, b| b.to_lowercase().cmp(&a.to_lowercase()).then_with(|| b.cmp(a)));
    }
    lines.join("\n")
}

pub fn dedup_lines(input: &str) -> String {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for line in input.lines() {
        if seen.insert(line) {
            out.push(line);
        }
    }
    out.join("\n")
}

pub fn remove_empty_lines(input: &str) -> String {
    input
        .lines()
        .filter(|l| !l.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn trim_trailing_whitespace(input: &str) -> String {
    input
        .lines()
        .map(|l| l.trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn base64_encode(input: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(input.as_bytes())
}

pub fn base64_decode(input: &str) -> Result<String, String> {
    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(cleaned)
        .map_err(|e| format!("Ошибка декодирования Base64: {e}"))?;
    String::from_utf8(bytes).map_err(|_| "Декодированные данные не являются UTF-8 текстом".to_string())
}

pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

pub fn url_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
