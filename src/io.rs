use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use encoding_rs::{UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1251};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FileEncoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Windows1251,
}

impl FileEncoding {
    pub const ALL: &'static [Self] = &[
        Self::Utf8,
        Self::Utf8Bom,
        Self::Utf16Le,
        Self::Utf16Be,
        Self::Windows1251,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf8Bom => "UTF-8 BOM",
            Self::Utf16Le => "UTF-16 LE",
            Self::Utf16Be => "UTF-16 BE",
            Self::Windows1251 => "Windows-1251",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LineEnding {
    #[default]
    Crlf,
    Lf,
}

impl LineEnding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Crlf => "CRLF",
            Self::Lf => "LF",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Crlf => Self::Lf,
            Self::Lf => Self::Crlf,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LoadedFile {
    pub path: PathBuf,
    pub content: String,
    pub encoding: FileEncoding,
    pub line_ending: LineEnding,
    pub byte_len: u64,
    pub is_large: bool,
}

/// Threshold above which fast large-file mode disables soft wrap and folding for instant open.
pub const LARGE_FILE_FAST_MODE_LIMIT: u64 = 512 * 1024; // 512 KiB
/// Threshold above which syntax highlighting is skipped to keep rendering instant.
pub const LARGE_FILE_HIGHLIGHT_LIMIT: u64 = 2 * 1024 * 1024; // 2 MiB

/// Reads a file from disk off the UI thread, auto-detecting encoding and line endings.
pub fn read_file_blocking(path: &Path) -> Result<LoadedFile, String> {
    read_file_inner(path, None)
}

/// Re-reads a file from disk forcing a specific encoding (for encoding switching).
pub fn read_file_with_encoding_blocking(
    path: &Path,
    forced_encoding: FileEncoding,
) -> Result<LoadedFile, String> {
    read_file_inner(path, Some(forced_encoding))
}

fn read_file_inner(
    path: &Path,
    forced_encoding: Option<FileEncoding>,
) -> Result<LoadedFile, String> {
    let bytes = fs::read(path).map_err(|e| format!("Ошибка чтения {}: {}", path.display(), e))?;
    let byte_len = bytes.len() as u64;
    let is_large = byte_len > LARGE_FILE_FAST_MODE_LIMIT;

    let (decoded, encoding) = match forced_encoding {
        Some(enc) => (decode_with_encoding(bytes, enc), enc),
        None => decode_bytes_auto(bytes),
    };
    let line_ending = detect_line_ending(&decoded);
    let content = normalize_to_lf(decoded);

    Ok(LoadedFile {
        path: path.to_path_buf(),
        content,
        encoding,
        line_ending,
        byte_len,
        is_large,
    })
}

/// Fast slice-based LF normalization (copies whole lines with memcpy instead of per-char iteration).
fn normalize_to_lf(text: String) -> String {
    if !text.as_bytes().contains(&b'\r') {
        return text;
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(bytes.len());
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\r' {
            out.push_str(&text[start..i]);
            if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 1; // Keep the '\n' as start of next slice
                start = i;
            } else {
                out.push('\n');
                start = i + 1;
            }
        }
        i += 1;
    }
    if start < bytes.len() {
        out.push_str(&text[start..]);
    }
    out
}

/// Single-pass line-ending conversion for writing to disk.
fn format_line_endings(text: &str, line_ending: LineEnding) -> std::borrow::Cow<'_, str> {
    match line_ending {
        LineEnding::Lf => {
            if !text.as_bytes().contains(&b'\r') {
                std::borrow::Cow::Borrowed(text)
            } else {
                std::borrow::Cow::Owned(normalize_to_lf(text.to_owned()))
            }
        }
        LineEnding::Crlf => {
            let mut out = String::with_capacity(text.len() + text.len() / 32);
            let mut prev_cr = false;
            for ch in text.chars() {
                if ch == '\n' {
                    if !prev_cr {
                        out.push('\r');
                    }
                    out.push('\n');
                    prev_cr = false;
                } else if ch == '\r' {
                    out.push('\r');
                    prev_cr = true;
                } else {
                    if prev_cr {
                        out.push('\n');
                    }
                    out.push(ch);
                    prev_cr = false;
                }
            }
            std::borrow::Cow::Owned(out)
        }
    }
}

/// Atomically writes text to disk using the requested encoding and line endings.
pub fn write_file_blocking(
    path: &Path,
    content: &str,
    encoding: FileEncoding,
    line_ending: LineEnding,
) -> Result<(), String> {
    let normalized = format_line_endings(content, line_ending);
    let bytes = encode_string(&normalized, encoding);

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Не удалось создать папку: {}", e))?;
        }
    }

    let tmp_name = format!(
        ".{}.vellum.tmp",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
    );
    let tmp_path = path.with_file_name(tmp_name);

    {
        let mut file = fs::File::create(&tmp_path)
            .map_err(|e| format!("Не удалось создать временный файл: {}", e))?;
        file.write_all(&bytes)
            .map_err(|e| format!("Ошибка записи файла: {}", e))?;
        file.sync_all().ok();
    }

    if let Err(rename_err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        fs::write(path, &bytes).map_err(|e| {
            format!(
                "Ошибка сохранения {} (rename: {}, write: {})",
                path.display(),
                rename_err,
                e
            )
        })?;
    }

    Ok(())
}

fn decode_bytes_auto(bytes: Vec<u8>) -> (String, FileEncoding) {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        let (text, _, _) = UTF_8.decode(&bytes[3..]);
        return (text.into_owned(), FileEncoding::Utf8Bom);
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (text, _, _) = UTF_16LE.decode(&bytes[2..]);
        return (text.into_owned(), FileEncoding::Utf16Le);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let (text, _, _) = UTF_16BE.decode(&bytes[2..]);
        return (text.into_owned(), FileEncoding::Utf16Be);
    }

    // Zero-copy conversion for valid UTF-8 files (most logs and source files).
    match String::from_utf8(bytes) {
        Ok(s) => (s, FileEncoding::Utf8),
        Err(err) => {
            let raw = err.into_bytes();
            let (text, _, _) = WINDOWS_1251.decode(&raw);
            (text.into_owned(), FileEncoding::Windows1251)
        }
    }
}

fn decode_with_encoding(bytes: Vec<u8>, encoding: FileEncoding) -> String {
    match encoding {
        FileEncoding::Utf8 => {
            if !bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
                match String::from_utf8(bytes) {
                    Ok(s) => return s,
                    Err(err) => {
                        let raw = err.into_bytes();
                        let (text, _, _) = UTF_8.decode(&raw);
                        return text.into_owned();
                    }
                }
            }
            let (text, _, _) = UTF_8.decode(&bytes[3..]);
            text.into_owned()
        }
        FileEncoding::Utf8Bom => {
            let slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
            let (text, _, _) = UTF_8.decode(slice);
            text.into_owned()
        }
        FileEncoding::Utf16Le => {
            let slice = bytes.strip_prefix(&[0xFF, 0xFE]).unwrap_or(&bytes);
            let (text, _, _) = UTF_16LE.decode(slice);
            text.into_owned()
        }
        FileEncoding::Utf16Be => {
            let slice = bytes.strip_prefix(&[0xFE, 0xFF]).unwrap_or(&bytes);
            let (text, _, _) = UTF_16BE.decode(slice);
            text.into_owned()
        }
        FileEncoding::Windows1251 => {
            let (text, _, _) = WINDOWS_1251.decode(&bytes);
            text.into_owned()
        }
    }
}

fn encode_string(text: &str, encoding: FileEncoding) -> Vec<u8> {
    match encoding {
        FileEncoding::Utf8 => text.as_bytes().to_vec(),
        FileEncoding::Utf8Bom => {
            let mut out = Vec::with_capacity(text.len() + 3);
            out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            out.extend_from_slice(text.as_bytes());
            out
        }
        FileEncoding::Utf16Le => {
            let mut out = Vec::with_capacity(text.len() * 2 + 2);
            out.extend_from_slice(&[0xFF, 0xFE]);
            for unit in text.encode_utf16() {
                out.extend_from_slice(&unit.to_le_bytes());
            }
            out
        }
        FileEncoding::Utf16Be => {
            let mut out = Vec::with_capacity(text.len() * 2 + 2);
            out.extend_from_slice(&[0xFE, 0xFF]);
            for unit in text.encode_utf16() {
                out.extend_from_slice(&unit.to_be_bytes());
            }
            out
        }
        FileEncoding::Windows1251 => {
            let (cow, _, _) = WINDOWS_1251.encode(text);
            cow.into_owned()
        }
    }
}

fn detect_line_ending(text: &str) -> LineEnding {
    let sample = &text[..text.len().min(8192)];
    if sample.contains("\r\n") {
        LineEnding::Crlf
    } else if sample.contains('\n') {
        LineEnding::Lf
    } else {
        LineEnding::Crlf
    }
}

#[derive(Debug, Clone)]
pub struct DirEntryItem {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
}

/// Reads a single directory level off the UI thread, sorted directories-first.
pub fn read_dir_blocking(dir: &Path) -> Result<Vec<DirEntryItem>, String> {
    let entries = fs::read_dir(dir)
        .map_err(|e| format!("Ошибка чтения папки {}: {}", dir.display(), e))?;

    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name == ".git" || name == "target" || name == "node_modules" {
            continue;
        }
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        items.push(DirEntryItem { name, path, is_dir });
    }

    items.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(items)
}
