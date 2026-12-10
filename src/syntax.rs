use std::path::Path;

/// `(highlighter_id, display_label)` for all built-in syntax highlighters.
pub const ALL_LANGUAGES: &[(&str, &str)] = &[
    ("text", "Plain Text"),
    ("rust", "Rust"),
    ("json", "JSON"),
    ("toml", "TOML"),
    ("markdown", "Markdown"),
    ("python", "Python"),
    ("javascript", "JavaScript"),
    ("typescript", "TypeScript"),
    ("tsx", "TSX"),
    ("html", "HTML"),
    ("css", "CSS"),
    ("yaml", "YAML"),
    ("bash", "Shell"),
    ("c", "C"),
    ("cpp", "C++"),
    ("go", "Go"),
    ("sql", "SQL"),
];

/// Returns `(highlighter_id, display_label)` for a given file path.
pub fn detect_language(path: &Path) -> (&'static str, &'static str) {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());

    match ext.as_deref() {
        Some("rs") => ("rust", "Rust"),
        Some("json" | "jsonc") => ("json", "JSON"),
        Some("toml" | "lock") => ("toml", "TOML"),
        Some("md" | "markdown" | "mdx") => ("markdown", "Markdown"),
        Some("py" | "pyi" | "pyw") => ("python", "Python"),
        Some("js" | "mjs" | "cjs" | "jsx") => ("javascript", "JavaScript"),
        Some("ts" | "mts" | "cts") => ("typescript", "TypeScript"),
        Some("tsx") => ("tsx", "TSX"),
        Some("html" | "htm" | "xml" | "svg") => ("html", "HTML"),
        Some("css" | "scss" | "less") => ("css", "CSS"),
        Some("yml" | "yaml") => ("yaml", "YAML"),
        Some("sh" | "bash" | "zsh" | "ps1") => ("bash", "Shell"),
        Some("c" | "h") => ("c", "C"),
        Some("cpp" | "cc" | "cxx" | "hpp" | "hxx") => ("cpp", "C++"),
        Some("go") => ("go", "Go"),
        Some("sql") => ("sql", "SQL"),
        _ => ("text", "Plain Text"),
    }
}

pub fn display_label_for_id(id: &str) -> &'static str {
    ALL_LANGUAGES
        .iter()
        .find(|(lang_id, _)| *lang_id == id)
        .map(|(_, label)| *label)
        .unwrap_or("Plain Text")
}
