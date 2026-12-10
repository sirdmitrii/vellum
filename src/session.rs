use std::fs;
use std::path::PathBuf;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::io::{FileEncoding, LineEnding};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedTab {
    pub id: String,
    pub title: String,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub encoding: FileEncoding,
    pub line_ending: LineEnding,
    pub language: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionState {
    pub tabs: Vec<SavedTab>,
    pub active_tab_index: usize,
    pub split_enabled: bool,
    pub secondary_tab_index: Option<usize>,
    pub sidebar_open: bool,
    pub workspace_dir: Option<PathBuf>,
    #[serde(default)]
    pub pinned_files: Vec<PathBuf>,
    pub soft_wrap: bool,
    pub dark_mode: bool,
    pub font_size: f32,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    #[serde(default)]
    pub show_whitespaces: bool,
}

fn default_ui_scale() -> f32 {
    1.0
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active_tab_index: 0,
            split_enabled: false,
            secondary_tab_index: None,
            sidebar_open: false,
            workspace_dir: None,
            pinned_files: Vec::new(),
            soft_wrap: true,
            dark_mode: true,
            font_size: 14.0,
            ui_scale: 1.0,
            show_whitespaces: false,
        }
    }
}

fn data_dir() -> Option<PathBuf> {
    ProjectDirs::from("dev", "vellum", "vellum").map(|d| d.data_local_dir().to_path_buf())
}

fn session_file_path() -> Option<PathBuf> {
    data_dir().map(|d| d.join("session.json"))
}

fn draft_file_path(tab_id: &str) -> Option<PathBuf> {
    data_dir().map(|d| d.join("drafts").join(format!("{}.txt", tab_id)))
}

pub fn load_session() -> SessionState {
    let Some(path) = session_file_path() else {
        return SessionState::default();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return SessionState::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn load_draft(tab_id: &str) -> Option<String> {
    let path = draft_file_path(tab_id)?;
    fs::read_to_string(path).ok()
}

pub fn remove_draft(tab_id: &str) {
    if let Some(path) = draft_file_path(tab_id) {
        let _ = fs::remove_file(path);
    }
}

/// Persists session metadata and only the drafts that changed since last save.
pub fn save_session_blocking(session: &SessionState, drafts: &[(String, String)]) {
    let Some(dir) = data_dir() else {
        return;
    };
    let drafts_dir = dir.join("drafts");
    if fs::create_dir_all(&drafts_dir).is_err() {
        return;
    }

    for (tab_id, content) in drafts {
        let path = drafts_dir.join(format!("{}.txt", tab_id));
        let _ = fs::write(path, content.as_bytes());
    }

    if let Ok(json) = serde_json::to_string_pretty(session) {
        let session_path = dir.join("session.json");
        let tmp_path = dir.join("session.json.tmp");
        if fs::write(&tmp_path, json.as_bytes()).is_ok() {
            let _ = fs::rename(&tmp_path, &session_path);
        }
    }
}
