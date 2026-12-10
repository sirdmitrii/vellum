use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use gpui::{
    App, AppContext as _, Context, Entity, ExternalPaths, FocusHandle, InteractiveElement,
    IntoElement, KeyBinding, MouseButton, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, WindowControlArea, actions,
    div, prelude::FluentBuilder as _, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Editor, EditorState, InputEvent, Position, Search};
use gpui_component::text::TextView;
use gpui_component::{
    ActiveTheme as _, Icon, Sizable as _, Theme, ThemeMode, h_flex, h_resizable, resizable_panel,
    v_flex,
};
use gpui_kit_assets::IconName;
use uuid::Uuid;

use crate::command_palette::{CommandPalette, CommandPaletteEvent, PaletteCommand};
use crate::diff_view::{DiffView, DiffViewEvent};
use crate::global_search::{GlobalSearchEvent, GlobalSearchPanel, SearchableTab};
use crate::io::{
    FileEncoding, LARGE_FILE_HIGHLIGHT_LIMIT, LineEnding, LoadedFile, read_file_blocking,
    read_file_with_encoding_blocking, write_file_blocking,
};
use crate::line_filter::{LineFilterEvent, LineFilterPanel};
use crate::session::{
    SavedTab, SessionState, load_draft, load_session, remove_draft, save_session_blocking,
};
use crate::sidebar::{FileSidebar, SidebarEvent};
use crate::syntax::{ALL_LANGUAGES, detect_language, display_label_for_id};
use crate::text_tools;
use crate::updater::{
    PreparedUpdate, UpdateInfo, apply_prepared_update, check_for_update_blocking,
    download_and_prepare_update_blocking,
};
use crate::win_integration::{register_and_open_default_apps, set_window_always_on_top};

actions!(
    vellum,
    [
        NewTab,
        OpenFile,
        OpenFolder,
        SaveFile,
        SaveFileAs,
        CloseTab,
        NextTab,
        PrevTab,
        ToggleSidebar,
        ToggleSplit,
        ToggleWordWrap,
        ToggleShowWhitespaces,
        ToggleTheme,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        UiZoomIn,
        UiZoomOut,
        UiZoomReset,
        TriggerSearch,
        ToggleGlobalSearch,
        ToggleCommandPalette,
        OpenGoToLine,
        ToggleLineFilter,
        ToggleMarkdownPreview,
        ToggleDiffView,
        ToggleAlwaysOnTop,
        ToggleBookmark,
        NextBookmark,
        PrevBookmark,
        DismissPopups,
    ]
);

pub fn register_keybindings(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-n", NewTab, None),
        KeyBinding::new("ctrl-o", OpenFile, None),
        KeyBinding::new("ctrl-shift-o", OpenFolder, None),
        KeyBinding::new("ctrl-s", SaveFile, None),
        KeyBinding::new("ctrl-shift-s", SaveFileAs, None),
        KeyBinding::new("ctrl-w", CloseTab, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PrevTab, None),
        KeyBinding::new("ctrl-b", ToggleSidebar, None),
        KeyBinding::new("ctrl-\\", ToggleSplit, None),
        KeyBinding::new("alt-z", ToggleWordWrap, None),
        KeyBinding::new("alt-w", ToggleShowWhitespaces, None),
        KeyBinding::new("ctrl-shift-8", ToggleShowWhitespaces, None),
        KeyBinding::new("ctrl-=", ZoomIn, None),
        KeyBinding::new("ctrl-+", ZoomIn, None),
        KeyBinding::new("ctrl--", ZoomOut, None),
        KeyBinding::new("ctrl-0", ZoomReset, None),
        KeyBinding::new("ctrl-alt-=", UiZoomIn, None),
        KeyBinding::new("ctrl-alt-+", UiZoomIn, None),
        KeyBinding::new("ctrl-alt--", UiZoomOut, None),
        KeyBinding::new("ctrl-alt-0", UiZoomReset, None),
        KeyBinding::new("ctrl-shift-f", ToggleGlobalSearch, None),
        KeyBinding::new("ctrl-shift-p", ToggleCommandPalette, None),
        KeyBinding::new("ctrl-k", ToggleCommandPalette, None),
        KeyBinding::new("ctrl-g", OpenGoToLine, None),
        KeyBinding::new("ctrl-shift-l", ToggleLineFilter, None),
        KeyBinding::new("ctrl-shift-v", ToggleMarkdownPreview, None),
        KeyBinding::new("ctrl-shift-d", ToggleDiffView, None),
        KeyBinding::new("ctrl-shift-t", ToggleAlwaysOnTop, None),
        KeyBinding::new("ctrl-f2", ToggleBookmark, None),
        KeyBinding::new("f2", NextBookmark, None),
        KeyBinding::new("shift-f2", PrevBookmark, None),
        KeyBinding::new("escape", DismissPopups, None),
    ]);
}

/// Runs a native Windows file dialog on a fresh OS thread so COM STA initialization
/// never conflicts with GPUI's background thread pool.
fn run_dialog_on_thread<T: Send + 'static>(
    cx: &App,
    f: impl FnOnce() -> T + Send + 'static,
) -> Task<Option<T>> {
    cx.background_executor()
        .spawn(async move { std::thread::spawn(f).join().ok() })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActivePane {
    Primary,
    Secondary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatusPopup {
    None,
    Language,
    Encoding,
    Zoom,
}

#[derive(Debug, Clone)]
enum UpdateStatus {
    Idle,
    Available(UpdateInfo),
    Downloading(String),
    ReadyToRestart(PreparedUpdate),
}

struct TabDoc {
    id: String,
    title: String,
    path: Option<PathBuf>,
    dirty: bool,
    draft_dirty: bool,
    encoding: FileEncoding,
    line_ending: LineEnding,
    language: String,
    is_large: bool,
    soft_wrap: bool,
    live_tail: bool,
    last_disk_len: u64,
    last_disk_mtime: Option<SystemTime>,
    live_tail_task: Option<Task<()>>,
    bookmarks: BTreeSet<u32>,
    last_cursor: (u32, u32),
    editor: Entity<EditorState>,
    _subscriptions: Vec<Subscription>,
}

impl TabDoc {
    fn is_markdown(&self) -> bool {
        if self.language == "markdown" {
            return true;
        }
        self.path
            .as_ref()
            .and_then(|p| p.extension())
            .and_then(|e| e.to_str())
            .is_some_and(|ext| {
                ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown")
            })
    }
}

pub struct VellumApp {
    focus_handle: FocusHandle,
    tabs: Vec<TabDoc>,
    active_tab: usize,
    split_enabled: bool,
    secondary_tab: Option<usize>,
    active_pane: ActivePane,
    sidebar_open: bool,
    sidebar: Entity<FileSidebar>,
    global_search_open: bool,
    global_search: Entity<GlobalSearchPanel>,
    line_filter_open: bool,
    line_filter: Entity<LineFilterPanel>,
    palette_open: bool,
    palette: Entity<CommandPalette>,
    diff_view: Option<Entity<DiffView>>,
    _diff_sub: Option<Subscription>,
    markdown_preview: bool,
    always_on_top: bool,
    status_popup: StatusPopup,
    soft_wrap: bool,
    show_whitespaces: bool,
    dark_mode: bool,
    font_size: f32,
    ui_scale: f32,
    status_message: Option<String>,
    update_status: UpdateStatus,
    autosave_task: Option<Task<()>>,
    _sidebar_sub: Subscription,
    _search_sub: Subscription,
    _filter_sub: Subscription,
    _palette_sub: Subscription,
}

impl VellumApp {
    pub fn new(cli_files: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = load_session();

        let mode = if session.dark_mode {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        Theme::change(mode, Some(window), cx);

        let initial_ui_scale = session.ui_scale.clamp(0.75, 1.50);
        window.set_rem_size(px(16.0 * initial_ui_scale));

        let sidebar = cx.new(|cx| {
            FileSidebar::new(
                session.workspace_dir.clone(),
                session.pinned_files.clone(),
                cx,
            )
        });
        let _sidebar_sub = cx.subscribe_in(&sidebar, window, |this, _, event, window, cx| {
            match event {
                SidebarEvent::OpenFile(path) => {
                    this.open_path(path.clone(), window, cx);
                }
                SidebarEvent::RequestOpenFolder => {
                    this.prompt_open_folder(window, cx);
                }
                SidebarEvent::Changed => {
                    this.schedule_autosave(cx);
                }
            }
        });

        let global_search = cx.new(|cx| GlobalSearchPanel::new(window, cx));
        let _search_sub =
            cx.subscribe_in(&global_search, window, |this, _, event, window, cx| {
                match event {
                    GlobalSearchEvent::JumpToMatch { tab_id, line, col } => {
                        this.jump_to_tab_line(tab_id, *line, *col, window, cx);
                    }
                    GlobalSearchEvent::RequestSearchData => {
                        this.feed_global_search(cx);
                    }
                    GlobalSearchEvent::Close => {
                        this.global_search_open = false;
                        this.focus_current_editor(window, cx);
                        cx.notify();
                    }
                }
            });

        let line_filter = cx.new(|cx| LineFilterPanel::new(window, cx));
        let _filter_sub =
            cx.subscribe_in(&line_filter, window, |this, _, event, window, cx| {
                match event {
                    LineFilterEvent::JumpToLine(line) => {
                        this.jump_current_to_line(*line, window, cx);
                    }
                    LineFilterEvent::RequestContent => {
                        this.feed_line_filter(cx);
                    }
                    LineFilterEvent::ExtractToNewTab(text) => {
                        this.open_text_in_new_tab("Фильтр.log", text.clone(), window, cx);
                    }
                    LineFilterEvent::Close => {
                        this.line_filter_open = false;
                        this.focus_current_editor(window, cx);
                        cx.notify();
                    }
                }
            });

        let palette = cx.new(|cx| CommandPalette::new(window, cx));
        let _palette_sub =
            cx.subscribe_in(&palette, window, |this, _, event, window, cx| match event {
                CommandPaletteEvent::RunCommand(cmd) => {
                    this.palette_open = false;
                    this.run_palette_command(*cmd, window, cx);
                    cx.notify();
                }
                CommandPaletteEvent::GoToLine(line) => {
                    this.palette_open = false;
                    this.jump_current_to_line(*line, window, cx);
                    cx.notify();
                }
            });

        let mut app = Self {
            focus_handle: cx.focus_handle(),
            tabs: Vec::new(),
            active_tab: 0,
            split_enabled: session.split_enabled,
            secondary_tab: session.secondary_tab_index,
            active_pane: ActivePane::Primary,
            sidebar_open: session.sidebar_open,
            sidebar,
            global_search_open: false,
            global_search,
            line_filter_open: false,
            line_filter,
            palette_open: false,
            palette,
            diff_view: None,
            _diff_sub: None,
            markdown_preview: false,
            always_on_top: false,
            status_popup: StatusPopup::None,
            soft_wrap: session.soft_wrap,
            show_whitespaces: session.show_whitespaces,
            dark_mode: session.dark_mode,
            font_size: session.font_size.clamp(10.0, 32.0),
            ui_scale: initial_ui_scale,
            status_message: None,
            update_status: UpdateStatus::Idle,
            autosave_task: None,
            _sidebar_sub,
            _search_sub,
            _filter_sub,
            _palette_sub,
        };

        // Restore previous session tabs.
        if !session.tabs.is_empty() {
            for saved in session.tabs {
                let initial_text = if saved.dirty || saved.path.is_none() {
                    load_draft(&saved.id).unwrap_or_default()
                } else {
                    String::new()
                };

                let needs_disk_load = !saved.dirty && saved.path.is_some();
                let tab_id = saved.id.clone();
                let disk_path = saved.path.clone();

                let doc = app.build_tab_doc(
                    saved.id,
                    saved.title,
                    saved.path,
                    saved.dirty,
                    saved.encoding,
                    saved.line_ending,
                    saved.language,
                    false,
                    initial_text,
                    window,
                    cx,
                );
                app.tabs.push(doc);

                if needs_disk_load {
                    if let Some(path) = disk_path {
                        app.load_file_into_tab(tab_id, path, None, window, cx);
                    }
                }
            }
            app.active_tab = session
                .active_tab_index
                .min(app.tabs.len().saturating_sub(1));
        }

        // Open any files passed on the command line.
        for path in cli_files {
            if path.is_dir() {
                app.sidebar_open = true;
                app.sidebar
                    .update(cx, |sb, cx| sb.set_root(path.clone(), cx));
            } else {
                app.open_path(path, window, cx);
            }
        }

        // Always keep at least one tab open.
        if app.tabs.is_empty() {
            app.create_empty_tab(window, cx);
        }

        app.sync_sidebar_active(cx);
        app.focus_current_editor(window, cx);
        app.spawn_update_check(cx);

        let weak_self = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_window, cx| {
            if let Some(entity) = weak_self.upgrade() {
                let (session, drafts) =
                    entity.update(cx, |app, cx| app.collect_session_snapshot(true, cx));
                save_session_blocking(&session, &drafts);
            }
            true
        });

        app
    }

    #[allow(clippy::too_many_arguments)]
    fn build_tab_doc(
        &self,
        id: String,
        title: String,
        path: Option<PathBuf>,
        dirty: bool,
        encoding: FileEncoding,
        line_ending: LineEnding,
        language: String,
        is_large: bool,
        initial_text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> TabDoc {
        let soft_wrap = if is_large { false } else { self.soft_wrap };
        let lang_for_editor = if is_large {
            "text".to_string()
        } else {
            language.clone()
        };

        let show_whitespaces = self.show_whitespaces;
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .default_value(initial_text)
                .language(lang_for_editor)
                .soft_wrap(soft_wrap)
                .show_whitespaces(show_whitespaces)
                .folding(!is_large)
                .line_number(true)
                .searchable(true)
        });

        let id_for_change = id.clone();
        let change_sub = cx.subscribe_in(&editor, window, move |this, _, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == id_for_change) {
                    tab.dirty = true;
                    tab.draft_dirty = true;
                }
                this.status_message = None;
                this.schedule_autosave(cx);
                cx.notify();
            }
        });

        // Perf: only trigger app re-render when the cursor line/col actually moves,
        // NOT on every 500ms cursor blink or scroll frame.
        let id_for_cursor = id.clone();
        let observe_sub = cx.observe(&editor, move |this, ed, cx| {
            let pos = ed.read(cx).cursor_position();
            let coords = (pos.line, pos.character);
            if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == id_for_cursor) {
                if tab.last_cursor != coords {
                    tab.last_cursor = coords;
                    cx.notify();
                }
            }
        });

        TabDoc {
            id,
            title,
            path,
            dirty,
            draft_dirty: false,
            encoding,
            line_ending,
            language,
            is_large,
            soft_wrap,
            live_tail: false,
            last_disk_len: 0,
            last_disk_mtime: None,
            live_tail_task: None,
            bookmarks: BTreeSet::new(),
            last_cursor: (0, 0),
            editor,
            _subscriptions: vec![change_sub, observe_sub],
        }
    }

    fn current_tab_index(&self) -> usize {
        match self.active_pane {
            ActivePane::Primary => self.active_tab,
            ActivePane::Secondary => self.secondary_tab.unwrap_or(self.active_tab),
        }
        .min(self.tabs.len().saturating_sub(1))
    }

    fn current_tab(&self) -> Option<&TabDoc> {
        self.tabs.get(self.current_tab_index())
    }

    fn focus_current_editor(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.current_tab() {
            tab.editor.update(cx, |ed, cx| ed.focus(window, cx));
        }
    }

    fn sync_sidebar_active(&self, cx: &mut Context<Self>) {
        let path = self.current_tab().and_then(|t| t.path.clone());
        self.sidebar
            .update(cx, |sb, cx| sb.set_active_file(path, cx));
    }

    fn create_empty_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let untitled_num = self.tabs.iter().filter(|t| t.path.is_none()).count() + 1;
        let title = if untitled_num == 1 {
            "Без названия".to_string()
        } else {
            format!("Без названия {}", untitled_num)
        };

        let doc = self.build_tab_doc(
            Uuid::new_v4().to_string(),
            title,
            None,
            false,
            FileEncoding::Utf8,
            LineEnding::Crlf,
            "text".to_string(),
            false,
            String::new(),
            window,
            cx,
        );
        self.tabs.push(doc);
        let new_idx = self.tabs.len() - 1;
        self.select_tab_in_active_pane(new_idx, window, cx);
        self.schedule_autosave(cx);
    }

    fn open_text_in_new_tab(
        &mut self,
        title: &str,
        content: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_large = content.len() as u64 > crate::io::LARGE_FILE_FAST_MODE_LIMIT;
        let doc = self.build_tab_doc(
            Uuid::new_v4().to_string(),
            title.to_string(),
            None,
            true,
            FileEncoding::Utf8,
            LineEnding::Lf,
            "text".to_string(),
            is_large,
            content,
            window,
            cx,
        );
        self.tabs.push(doc);
        let new_idx = self.tabs.len() - 1;
        self.select_tab_in_active_pane(new_idx, window, cx);
        self.schedule_autosave(cx);
    }

    fn select_tab_in_active_pane(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if index >= self.tabs.len() {
            return;
        }
        self.status_popup = StatusPopup::None;
        match self.active_pane {
            ActivePane::Primary => self.active_tab = index,
            ActivePane::Secondary => self.secondary_tab = Some(index),
        }
        self.sync_sidebar_active(cx);
        if self.line_filter_open {
            self.feed_line_filter(cx);
        }
        self.focus_current_editor(window, cx);
        self.schedule_autosave(cx);
        cx.notify();
    }

    fn jump_current_to_line(&mut self, line: u32, window: &mut Window, cx: &mut Context<Self>) {
        let idx = self.current_tab_index();
        if let Some(tab) = self.tabs.get_mut(idx) {
            tab.last_cursor = (line, 0);
            tab.editor.update(cx, |ed, cx| {
                ed.set_cursor_position(Position::new(line, 0), window, cx);
            });
        }
        cx.notify();
    }

    fn jump_to_tab_line(
        &mut self,
        tab_id: &str,
        line: u32,
        col: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(idx) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        match self.active_pane {
            ActivePane::Primary => self.active_tab = idx,
            ActivePane::Secondary => self.secondary_tab = Some(idx),
        }
        if let Some(tab) = self.tabs.get_mut(idx) {
            tab.last_cursor = (line, col);
            tab.editor.update(cx, |ed, cx| {
                ed.set_cursor_position(Position::new(line, col), window, cx);
            });
        }
        self.sync_sidebar_active(cx);
        cx.notify();
    }

    fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.tabs.len() {
            return;
        }
        let removed = self.tabs.remove(index);
        remove_draft(&removed.id);

        if self.tabs.is_empty() {
            self.active_tab = 0;
            self.secondary_tab = None;
            self.split_enabled = false;
            self.diff_view = None;
            self.active_pane = ActivePane::Primary;
            self.create_empty_tab(window, cx);
            return;
        }

        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        } else if index < self.active_tab {
            self.active_tab -= 1;
        }

        if let Some(sec) = self.secondary_tab {
            if sec == index {
                self.secondary_tab = Some((self.tabs.len() - 1).min(sec));
            } else if index < sec {
                self.secondary_tab = Some(sec - 1);
            }
        }

        self.sync_sidebar_active(cx);
        self.focus_current_editor(window, cx);
        self.schedule_autosave(cx);
        cx.notify();
    }

    fn open_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(existing_idx) = self
            .tabs
            .iter()
            .position(|t| t.path.as_ref().is_some_and(|p| p == &path))
        {
            self.select_tab_in_active_pane(existing_idx, window, cx);
            return;
        }

        let title = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.display().to_string());
        let (lang_id, _) = detect_language(&path);

        let reuse_blank = self.tabs.len() == 1
            && self.tabs[0].path.is_none()
            && !self.tabs[0].dirty
            && self.tabs[0].editor.read(cx).value().is_empty();

        let tab_id = if reuse_blank {
            let tab = &mut self.tabs[0];
            tab.title = title;
            tab.path = Some(path.clone());
            tab.language = lang_id.to_string();
            tab.dirty = false;
            tab.draft_dirty = false;
            tab.id.clone()
        } else {
            let id = Uuid::new_v4().to_string();
            let doc = self.build_tab_doc(
                id.clone(),
                title,
                Some(path.clone()),
                false,
                FileEncoding::Utf8,
                LineEnding::Crlf,
                lang_id.to_string(),
                false,
                String::new(),
                window,
                cx,
            );
            self.tabs.push(doc);
            let new_idx = self.tabs.len() - 1;
            self.select_tab_in_active_pane(new_idx, window, cx);
            id
        };

        self.status_message = Some("Загрузка...".to_string());
        cx.notify();
        self.load_file_into_tab(tab_id, path, None, window, cx);
    }

    fn load_file_into_tab(
        &mut self,
        tab_id: String,
        path: PathBuf,
        forced_encoding: Option<FileEncoding>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path_meta = path.clone();
        let task = cx.background_executor().spawn(async move {
            let meta = std::fs::metadata(&path_meta).ok();
            let mtime = meta.as_ref().and_then(|m| m.modified().ok());
            let res = match forced_encoding {
                Some(enc) => read_file_with_encoding_blocking(&path, enc),
                None => read_file_blocking(&path),
            };
            (res, mtime)
        });

        cx.spawn_in(window, async move |this, cx| {
            let (result, mtime): (Result<LoadedFile, String>, Option<SystemTime>) = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                match result {
                    Ok(loaded) => {
                        let skip_highlight = loaded.byte_len > LARGE_FILE_HIGHLIGHT_LIMIT;
                        if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == tab_id) {
                            tab.encoding = loaded.encoding;
                            tab.line_ending = loaded.line_ending;
                            tab.is_large = loaded.is_large;
                            tab.last_disk_len = loaded.byte_len;
                            tab.last_disk_mtime = mtime;
                            if forced_encoding.is_none() {
                                let (lang_id, _) = detect_language(&loaded.path);
                                tab.language = lang_id.to_string();
                            }
                            let effective_lang = if skip_highlight {
                                "text"
                            } else {
                                tab.language.as_str()
                            };

                            tab.editor.update(cx, |ed, cx| {
                                if loaded.is_large {
                                    tab.soft_wrap = false;
                                    ed.set_soft_wrap(false, window, cx);
                                    ed.set_folding(false, window, cx);
                                }
                                ed.set_highlighter(effective_lang, cx);
                                ed.set_value(loaded.content, window, cx);
                            });
                            tab.dirty = false;
                            tab.draft_dirty = false;
                            tab.last_cursor = (0, 0);
                        }
                        this.status_message = if forced_encoding.is_some() {
                            Some(format!("Переоткрыто в {}", loaded.encoding.label()))
                        } else if loaded.is_large {
                            Some(format!(
                                "Большой файл ({:.1} МБ) · быстрый режим (перенос выкл.)",
                                loaded.byte_len as f64 / (1024.0 * 1024.0)
                            ))
                        } else {
                            None
                        };
                        if this.line_filter_open {
                            this.feed_line_filter(cx);
                        }
                        this.sync_sidebar_active(cx);
                        this.schedule_autosave(cx);
                    }
                    Err(err) => {
                        this.status_message = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // --- Live Tail (Auto-reload toggle) ---

    fn toggle_live_tail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let idx = self.current_tab_index();
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        let Some(path) = tab.path.clone() else {
            self.status_message = Some("Автообновление доступно только для файлов с диска".to_string());
            cx.notify();
            return;
        };

        tab.live_tail = !tab.live_tail;
        if !tab.live_tail {
            tab.live_tail_task = None;
            self.status_message = Some("Автообновление выключено".to_string());
            cx.notify();
            return;
        }

        let tab_id = tab.id.clone();
        let encoding = tab.encoding;
        self.status_message = Some("Автообновление включено (Live Tail)".to_string());

        let task = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(700))
                    .await;

                let p = path.clone();
                let meta_check = cx
                    .background_executor()
                    .spawn(async move {
                        let meta = std::fs::metadata(&p).ok()?;
                        Some((meta.len(), meta.modified().ok()))
                    })
                    .await;

                let Some((disk_len, disk_mtime)) = meta_check else {
                    continue;
                };

                let should_reload = this
                    .update(cx, |this, _| {
                        let Some(tab) = this.tabs.iter().find(|t| t.id == tab_id) else {
                            return false;
                        };
                        tab.live_tail
                            && (tab.last_disk_len != disk_len || tab.last_disk_mtime != disk_mtime)
                    })
                    .unwrap_or(false);

                if !should_reload {
                    continue;
                }

                let p_read = path.clone();
                let loaded_res = cx
                    .background_executor()
                    .spawn(async move { read_file_with_encoding_blocking(&p_read, encoding) })
                    .await;

                if let Ok(loaded) = loaded_res {
                    let line_count = loaded.content.lines().count().saturating_sub(1) as u32;
                    let _ = this.update_in(cx, |this, window, cx| {
                        if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == tab_id) {
                            if !tab.live_tail {
                                return;
                            }
                            tab.last_disk_len = loaded.byte_len;
                            tab.last_disk_mtime = disk_mtime;
                            tab.editor.update(cx, |ed, cx| {
                                if loaded.is_large {
                                    tab.soft_wrap = false;
                                    ed.set_soft_wrap(false, window, cx);
                                    ed.set_folding(false, window, cx);
                                }
                                ed.set_value(loaded.content, window, cx);
                                ed.set_cursor_position(Position::new(line_count, 0), window, cx);
                            });
                            tab.dirty = false;
                            tab.draft_dirty = false;
                            tab.last_cursor = (line_count, 0);
                        }
                        if this.line_filter_open {
                            this.feed_line_filter(cx);
                        }
                        cx.notify();
                    });
                }
            }
        });

        if let Some(tab) = self.tabs.get_mut(idx) {
            tab.live_tail_task = Some(task);
        }
        cx.notify();
    }

    // --- Bookmarks ---

    fn toggle_bookmark(&mut self, cx: &mut Context<Self>) {
        let idx = self.current_tab_index();
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        let line = tab.last_cursor.0;
        if tab.bookmarks.contains(&line) {
            tab.bookmarks.remove(&line);
            self.status_message = Some(format!("Закладка снята со строки {}", line + 1));
        } else {
            tab.bookmarks.insert(line);
            self.status_message = Some(format!("Закладка на строке {}", line + 1));
        }
        cx.notify();
    }

    fn jump_bookmark(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let idx = self.current_tab_index();
        let Some(tab) = self.tabs.get(idx) else {
            return;
        };
        if tab.bookmarks.is_empty() {
            self.status_message = Some("В файле нет закладок (Ctrl+F2 — поставить)".to_string());
            cx.notify();
            return;
        }
        let cur = tab.last_cursor.0;
        let target = if forward {
            tab.bookmarks
                .range((cur.saturating_add(1))..)
                .next()
                .or_else(|| tab.bookmarks.iter().next())
                .copied()
        } else {
            tab.bookmarks
                .range(..cur)
                .next_back()
                .or_else(|| tab.bookmarks.iter().next_back())
                .copied()
        };
        if let Some(line) = target {
            self.jump_current_to_line(line, window, cx);
        }
    }

    // --- Text transforms (Command Palette) ---

    fn apply_text_transform(
        &mut self,
        label: &str,
        result: Result<String, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(transformed) => {
                let idx = self.current_tab_index();
                if let Some(tab) = self.tabs.get_mut(idx) {
                    tab.editor.update(cx, |ed, cx| {
                        ed.set_value(transformed, window, cx);
                    });
                    tab.dirty = true;
                    tab.draft_dirty = true;
                }
                self.status_message = Some(label.to_string());
                self.schedule_autosave(cx);
            }
            Err(err) => {
                self.status_message = Some(err);
            }
        }
        cx.notify();
    }

    fn run_palette_command(
        &mut self,
        cmd: PaletteCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current_text = self
            .current_tab()
            .map(|t| t.editor.read(cx).value().to_string())
            .unwrap_or_default();

        match cmd {
            PaletteCommand::FormatJson => {
                self.apply_text_transform(
                    "JSON отформатирован",
                    text_tools::format_json(&current_text),
                    window,
                    cx,
                );
            }
            PaletteCommand::MinifyJson => {
                self.apply_text_transform(
                    "JSON сжат",
                    text_tools::minify_json(&current_text),
                    window,
                    cx,
                );
            }
            PaletteCommand::FormatXml => {
                self.apply_text_transform(
                    "XML отформатирован",
                    Ok(text_tools::format_xml(&current_text)),
                    window,
                    cx,
                );
            }
            PaletteCommand::SortLinesAsc => {
                self.apply_text_transform(
                    "Строки отсортированы (А → Я)",
                    Ok(text_tools::sort_lines(&current_text, true)),
                    window,
                    cx,
                );
            }
            PaletteCommand::SortLinesDesc => {
                self.apply_text_transform(
                    "Строки отсортированы (Я → А)",
                    Ok(text_tools::sort_lines(&current_text, false)),
                    window,
                    cx,
                );
            }
            PaletteCommand::DedupLines => {
                self.apply_text_transform(
                    "Дубликаты строк удалены",
                    Ok(text_tools::dedup_lines(&current_text)),
                    window,
                    cx,
                );
            }
            PaletteCommand::RemoveEmptyLines => {
                self.apply_text_transform(
                    "Пустые строки удалены",
                    Ok(text_tools::remove_empty_lines(&current_text)),
                    window,
                    cx,
                );
            }
            PaletteCommand::TrimTrailingSpaces => {
                self.apply_text_transform(
                    "Пробелы в конце строк убраны",
                    Ok(text_tools::trim_trailing_whitespace(&current_text)),
                    window,
                    cx,
                );
            }
            PaletteCommand::ToUppercase => {
                self.apply_text_transform(
                    "Текст переведён в верхний регистр",
                    Ok(current_text.to_uppercase()),
                    window,
                    cx,
                );
            }
            PaletteCommand::ToLowercase => {
                self.apply_text_transform(
                    "Текст переведён в нижний регистр",
                    Ok(current_text.to_lowercase()),
                    window,
                    cx,
                );
            }
            PaletteCommand::Base64Encode => {
                self.apply_text_transform(
                    "Закодировано в Base64",
                    Ok(text_tools::base64_encode(&current_text)),
                    window,
                    cx,
                );
            }
            PaletteCommand::Base64Decode => {
                self.apply_text_transform(
                    "Декодировано из Base64",
                    text_tools::base64_decode(&current_text),
                    window,
                    cx,
                );
            }
            PaletteCommand::UrlEncode => {
                self.apply_text_transform(
                    "URL закодирован",
                    Ok(text_tools::url_encode(&current_text)),
                    window,
                    cx,
                );
            }
            PaletteCommand::UrlDecode => {
                self.apply_text_transform(
                    "URL декодирован",
                    Ok(text_tools::url_decode(&current_text)),
                    window,
                    cx,
                );
            }
            PaletteCommand::ToggleLineFilter => self.toggle_line_filter(window, cx),
            PaletteCommand::ToggleLiveTail => self.toggle_live_tail(window, cx),
            PaletteCommand::ToggleMarkdownPreview => self.toggle_markdown_preview(cx),
            PaletteCommand::ToggleDiffView => self.toggle_diff_view(window, cx),
            PaletteCommand::ToggleAlwaysOnTop => self.toggle_always_on_top(window, cx),
            PaletteCommand::ToggleBookmark => self.toggle_bookmark(cx),
            PaletteCommand::NextBookmark => self.jump_bookmark(true, window, cx),
            PaletteCommand::PrevBookmark => self.jump_bookmark(false, window, cx),
            PaletteCommand::ToggleSplit => self.toggle_split(window, cx),
            PaletteCommand::ToggleSidebar => self.toggle_sidebar(cx),
            PaletteCommand::ToggleWordWrap => self.toggle_word_wrap(window, cx),
            PaletteCommand::ToggleShowWhitespaces => self.toggle_show_whitespaces(window, cx),
            PaletteCommand::ToggleTheme => self.toggle_theme(window, cx),
            PaletteCommand::ToggleGlobalSearch => self.toggle_global_search(window, cx),
            PaletteCommand::SetDefaultApp => self.trigger_default_app_registration(cx),
            PaletteCommand::UiZoomIn => self.adjust_ui_scale(Some(0.1), window, cx),
            PaletteCommand::UiZoomOut => self.adjust_ui_scale(Some(-0.1), window, cx),
            PaletteCommand::UiZoomReset => self.adjust_ui_scale(None, window, cx),
            PaletteCommand::TextZoomIn => self.adjust_zoom(Some(1.0), cx),
            PaletteCommand::TextZoomOut => self.adjust_zoom(Some(-1.0), cx),
            PaletteCommand::TextZoomReset => self.adjust_zoom(None, cx),
        }
    }

    // --- Diff, Filter, Palette, Markdown Preview, Always on Top ---

    fn open_command_palette(&mut self, prefix: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.status_popup = StatusPopup::None;
        self.palette_open = true;
        self.palette
            .update(cx, |p, cx| p.open_with_prefix(prefix, window, cx));
        cx.notify();
    }

    fn toggle_line_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.line_filter_open = !self.line_filter_open;
        self.status_popup = StatusPopup::None;
        if self.line_filter_open {
            self.global_search_open = false;
            self.line_filter
                .update(cx, |f, cx| f.focus_input(window, cx));
            self.feed_line_filter(cx);
        } else {
            self.focus_current_editor(window, cx);
        }
        cx.notify();
    }

    fn feed_line_filter(&self, cx: &mut Context<Self>) {
        let content = self
            .current_tab()
            .map(|t| t.editor.read(cx).value().to_string())
            .unwrap_or_default();
        self.line_filter
            .update(cx, |f, cx| f.run_filter(content, cx));
    }

    fn toggle_markdown_preview(&mut self, cx: &mut Context<Self>) {
        self.markdown_preview = !self.markdown_preview;
        if self.markdown_preview {
            self.diff_view = None;
        }
        cx.notify();
    }

    fn toggle_diff_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.diff_view.is_some() {
            self.diff_view = None;
            self._diff_sub = None;
            self.focus_current_editor(window, cx);
            cx.notify();
            return;
        }
        if self.tabs.len() < 2 {
            self.status_message = Some("Откройте хотя бы два файла для сравнения".to_string());
            cx.notify();
            return;
        }

        let left_idx = self.active_tab.min(self.tabs.len() - 1);
        let right_idx = self
            .secondary_tab
            .filter(|&i| i < self.tabs.len() && i != left_idx)
            .unwrap_or_else(|| (left_idx + 1) % self.tabs.len());

        let left_title = self.tabs[left_idx].title.clone();
        let left_text = self.tabs[left_idx].editor.read(cx).value().to_string();
        let right_title = self.tabs[right_idx].title.clone();
        let right_text = self.tabs[right_idx].editor.read(cx).value().to_string();

        let view = cx.new(|_| DiffView::new(left_title, &left_text, right_title, &right_text));
        let sub = cx.subscribe_in(&view, window, |this, _, event, window, cx| {
            if matches!(event, DiffViewEvent::Close) {
                this.diff_view = None;
                this._diff_sub = None;
                this.focus_current_editor(window, cx);
                cx.notify();
            }
        });
        self.diff_view = Some(view);
        self._diff_sub = Some(sub);
        self.markdown_preview = false;
        cx.notify();
    }

    fn toggle_always_on_top(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.always_on_top = !self.always_on_top;
        set_window_always_on_top(window, self.always_on_top);
        self.status_message = Some(if self.always_on_top {
            "Окно закреплено поверх всех окон".to_string()
        } else {
            "Закрепление поверх окон снято".to_string()
        });
        cx.notify();
    }

    fn trigger_default_app_registration(&mut self, cx: &mut Context<Self>) {
        match register_and_open_default_apps() {
            Ok(()) => {
                self.status_message = Some(
                    "Vellum зарегистрирован · выберите расширения в Параметрах Windows"
                        .to_string(),
                );
            }
            Err(err) => {
                self.status_message = Some(err);
            }
        }
        cx.notify();
    }

    // --- Existing controls ---

    fn set_current_language(&mut self, lang_id: &'static str, cx: &mut Context<Self>) {
        let idx = self.current_tab_index();
        if let Some(tab) = self.tabs.get_mut(idx) {
            tab.language = lang_id.to_string();
            tab.is_large = false;
            tab.editor.update(cx, |ed, cx| {
                ed.set_highlighter(lang_id, cx);
            });
        }
        self.status_popup = StatusPopup::None;
        self.schedule_autosave(cx);
        cx.notify();
    }

    fn set_current_encoding(
        &mut self,
        encoding: FileEncoding,
        reopen_from_disk: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.status_popup = StatusPopup::None;
        let idx = self.current_tab_index();
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };

        if reopen_from_disk {
            if let Some(path) = tab.path.clone() {
                let tab_id = tab.id.clone();
                self.status_message = Some(format!("Переоткрытие в {}...", encoding.label()));
                cx.notify();
                self.load_file_into_tab(tab_id, path, Some(encoding), window, cx);
                return;
            }
        }

        tab.encoding = encoding;
        tab.dirty = true;
        tab.draft_dirty = true;
        self.status_message = Some(format!("Кодировка для сохранения: {}", encoding.label()));
        self.schedule_autosave(cx);
        cx.notify();
    }

    fn prompt_open_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let task = run_dialog_on_thread(cx, || {
            rfd::FileDialog::new()
                .set_title("Открыть файл")
                .pick_files()
        });

        cx.spawn_in(window, async move |this, cx| {
            if let Some(Some(paths)) = task.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    for path in paths {
                        this.open_path(path, window, cx);
                    }
                });
            }
        })
        .detach();
    }

    fn prompt_open_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let task = run_dialog_on_thread(cx, || {
            rfd::FileDialog::new()
                .set_title("Открыть папку")
                .pick_folder()
        });

        cx.spawn_in(window, async move |this, cx| {
            if let Some(Some(folder)) = task.await {
                let _ = this.update_in(cx, |this, _, cx| {
                    this.sidebar_open = true;
                    this.sidebar.update(cx, |sb, cx| sb.set_root(folder, cx));
                    this.schedule_autosave(cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn save_current_tab(&mut self, force_dialog: bool, window: &mut Window, cx: &mut Context<Self>) {
        let idx = self.current_tab_index();
        let Some(tab) = self.tabs.get(idx) else {
            return;
        };

        let tab_id = tab.id.clone();
        let content = tab.editor.read(cx).value().to_string();
        let encoding = tab.encoding;
        let line_ending = tab.line_ending;
        let existing_path = tab.path.clone();
        let default_name = tab.title.clone();

        if !force_dialog {
            if let Some(path) = existing_path {
                self.write_tab_to_disk(tab_id, path, content, encoding, line_ending, window, cx);
                return;
            }
        }

        let task = run_dialog_on_thread(cx, move || {
            rfd::FileDialog::new()
                .set_title("Сохранить файл")
                .set_file_name(&default_name)
                .save_file()
        });

        cx.spawn_in(window, async move |this, cx| {
            if let Some(Some(path)) = task.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.write_tab_to_disk(
                        tab_id,
                        path,
                        content,
                        encoding,
                        line_ending,
                        window,
                        cx,
                    );
                });
            }
        })
        .detach();
    }

    #[allow(clippy::too_many_arguments)]
    fn write_tab_to_disk(
        &mut self,
        tab_id: String,
        path: PathBuf,
        content: String,
        encoding: FileEncoding,
        line_ending: LineEnding,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.status_message = Some("Сохранение...".to_string());
        cx.notify();

        let path_for_io = path.clone();
        let task = cx.background_executor().spawn(async move {
            let res = write_file_blocking(&path_for_io, &content, encoding, line_ending);
            let meta = std::fs::metadata(&path_for_io).ok();
            let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let mtime = meta.and_then(|m| m.modified().ok());
            (res, len, mtime)
        });

        cx.spawn_in(window, async move |this, cx| {
            let (result, len, mtime) = task.await;
            let _ = this.update_in(cx, |this, _, cx| {
                match result {
                    Ok(()) => {
                        if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == tab_id) {
                            let title = path
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| path.display().to_string());
                            let (lang_id, _) = detect_language(&path);
                            tab.title = title;
                            tab.path = Some(path.clone());
                            tab.dirty = false;
                            tab.draft_dirty = false;
                            tab.last_disk_len = len;
                            tab.last_disk_mtime = mtime;
                            if tab.language == "text" && lang_id != "text" && !tab.is_large {
                                tab.language = lang_id.to_string();
                                tab.editor.update(cx, |ed, cx| {
                                    ed.set_highlighter(lang_id, cx);
                                });
                            }
                            remove_draft(&tab.id);
                        }
                        this.status_message = Some("Сохранено".to_string());
                        this.sync_sidebar_active(cx);
                        this.schedule_autosave(cx);
                    }
                    Err(err) => {
                        this.status_message = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn toggle_word_wrap(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let idx = self.current_tab_index();
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        let next_wrap = !tab.soft_wrap;
        tab.soft_wrap = next_wrap;
        if !tab.is_large {
            self.soft_wrap = next_wrap;
        }
        tab.editor
            .update(cx, |ed, cx| ed.set_soft_wrap(next_wrap, window, cx));
        self.schedule_autosave(cx);
        cx.notify();
    }

    fn toggle_show_whitespaces(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_whitespaces = !self.show_whitespaces;
        let show = self.show_whitespaces;
        for tab in &self.tabs {
            tab.editor
                .update(cx, |ed, cx| ed.set_show_whitespaces(show, window, cx));
        }
        self.schedule_autosave(cx);
        cx.notify();
    }

    fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dark_mode = !self.dark_mode;
        let mode = if self.dark_mode {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        Theme::change(mode, Some(window), cx);
        self.schedule_autosave(cx);
        cx.notify();
    }

    fn toggle_split(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.split_enabled = !self.split_enabled;
        if self.split_enabled {
            self.diff_view = None;
            let sec = self
                .secondary_tab
                .filter(|&i| i < self.tabs.len())
                .unwrap_or_else(|| {
                    if self.tabs.len() > 1 {
                        (self.active_tab + 1) % self.tabs.len()
                    } else {
                        self.active_tab
                    }
                });
            self.secondary_tab = Some(sec);
        } else {
            self.active_pane = ActivePane::Primary;
        }
        self.focus_current_editor(window, cx);
        self.schedule_autosave(cx);
        cx.notify();
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        self.schedule_autosave(cx);
        cx.notify();
    }

    fn toggle_global_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.global_search_open = !self.global_search_open;
        self.status_popup = StatusPopup::None;
        if self.global_search_open {
            self.line_filter_open = false;
            self.global_search
                .update(cx, |panel, cx| panel.focus_input(window, cx));
            self.feed_global_search(cx);
        } else {
            self.focus_current_editor(window, cx);
        }
        cx.notify();
    }

    fn feed_global_search(&self, cx: &mut Context<Self>) {
        let tabs: Vec<SearchableTab> = self
            .tabs
            .iter()
            .map(|t| SearchableTab {
                id: t.id.clone(),
                title: t.title.clone(),
                content: t.editor.read(cx).value().to_string(),
            })
            .collect();
        self.global_search
            .update(cx, |panel, cx| panel.run_search(tabs, cx));
    }

    fn toggle_line_ending(&mut self, cx: &mut Context<Self>) {
        let idx = self.current_tab_index();
        if let Some(tab) = self.tabs.get_mut(idx) {
            tab.line_ending = tab.line_ending.toggle();
            tab.dirty = true;
            tab.draft_dirty = true;
            self.schedule_autosave(cx);
            cx.notify();
        }
    }

    fn adjust_zoom(&mut self, delta: Option<f32>, cx: &mut Context<Self>) {
        self.font_size = match delta {
            Some(d) => (self.font_size + d).clamp(10.0, 32.0),
            None => 14.0,
        };
        self.schedule_autosave(cx);
        cx.notify();
    }

    fn adjust_ui_scale(&mut self, delta: Option<f32>, window: &mut Window, cx: &mut Context<Self>) {
        self.ui_scale = match delta {
            Some(d) => ((self.ui_scale + d) * 20.0).round() / 20.0,
            None => 1.0,
        }
        .clamp(0.75, 1.50);
        window.set_rem_size(px(16.0 * self.ui_scale));
        self.schedule_autosave(cx);
        cx.notify();
    }

    fn trigger_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.status_popup = StatusPopup::None;
        self.focus_current_editor(window, cx);
        window.dispatch_action(Box::new(Search), cx);
    }

    fn cycle_tab(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.len() <= 1 {
            return;
        }
        let cur = self.current_tab_index();
        let next = if forward {
            (cur + 1) % self.tabs.len()
        } else if cur == 0 {
            self.tabs.len() - 1
        } else {
            cur - 1
        };
        self.select_tab_in_active_pane(next, window, cx);
    }

    fn spawn_update_check(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(3))
                .await;

            let result = cx
                .background_executor()
                .spawn(async move { check_for_update_blocking() })
                .await;

            if let Ok(Some(info)) = result {
                let _ = this.update(cx, |this, cx| {
                    if matches!(this.update_status, UpdateStatus::Idle) {
                        this.update_status = UpdateStatus::Available(info);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    fn start_background_update(&mut self, info: UpdateInfo, cx: &mut Context<Self>) {
        let version = info.version.clone();
        self.update_status = UpdateStatus::Downloading(version);
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { download_and_prepare_update_blocking(&info) })
                .await;

            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(prepared) => {
                        this.update_status = UpdateStatus::ReadyToRestart(prepared);
                    }
                    Err(err) => {
                        this.update_status = UpdateStatus::Idle;
                        this.status_message = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn restart_for_update(&mut self, prepared: PreparedUpdate, cx: &mut Context<Self>) {
        let (session, drafts) = self.collect_session_snapshot(true, cx);
        save_session_blocking(&session, &drafts);
        match apply_prepared_update(&prepared) {
            Ok(()) => cx.quit(),
            Err(err) => {
                self.status_message = Some(err);
                cx.notify();
            }
        }
    }

    fn schedule_autosave(&mut self, cx: &mut Context<Self>) {
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(800))
                .await;

            let snapshot =
                this.update(cx, |this, cx| this.collect_session_snapshot(false, cx));
            if let Ok((session, drafts)) = snapshot {
                cx.background_executor()
                    .spawn(async move {
                        save_session_blocking(&session, &drafts);
                    })
                    .await;
            }
        });
        self.autosave_task = Some(task);
    }

    fn collect_session_snapshot(
        &mut self,
        force_all_dirty: bool,
        cx: &App,
    ) -> (SessionState, Vec<(String, String)>) {
        let mut saved_tabs = Vec::with_capacity(self.tabs.len());
        let mut drafts = Vec::new();

        for tab in &mut self.tabs {
            saved_tabs.push(SavedTab {
                id: tab.id.clone(),
                title: tab.title.clone(),
                path: tab.path.clone(),
                dirty: tab.dirty,
                encoding: tab.encoding,
                line_ending: tab.line_ending,
                language: tab.language.clone(),
            });
            let should_write_draft = tab.draft_dirty
                || (force_all_dirty && (tab.dirty || tab.path.is_none()));
            if should_write_draft {
                drafts.push((tab.id.clone(), tab.editor.read(cx).value().to_string()));
                tab.draft_dirty = false;
            }
        }

        let session = SessionState {
            tabs: saved_tabs,
            active_tab_index: self.active_tab,
            split_enabled: self.split_enabled,
            secondary_tab_index: self.secondary_tab,
            sidebar_open: self.sidebar_open,
            workspace_dir: self.sidebar.read(cx).root().cloned(),
            pinned_files: self.sidebar.read(cx).pinned_files().to_vec(),
            soft_wrap: self.soft_wrap,
            dark_mode: self.dark_mode,
            font_size: self.font_size,
            ui_scale: self.ui_scale,
            show_whitespaces: self.show_whitespaces,
        };

        (session, drafts)
    }

    fn render_top_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let bar_bg = theme.title_bar;
        let active_bg = theme.background;
        let border = theme.title_bar_border;
        let fg = theme.foreground;
        let muted = theme.muted_foreground;
        let hover_bg = theme.secondary_hover;
        let active_btn_bg = theme.secondary;
        let danger = theme.danger;
        let danger_fg = theme.danger_foreground;
        let accent = theme.primary;
        let active_idx = self.current_tab_index();
        let is_maximized = window.is_maximized();

        let sidebar_open = self.sidebar_open;
        let split_enabled = self.split_enabled;
        let soft_wrap = self
            .current_tab()
            .map(|t| t.soft_wrap)
            .unwrap_or(self.soft_wrap);
        let global_search_open = self.global_search_open;
        let always_on_top = self.always_on_top;
        let s = self.ui_scale;

        h_flex()
            .id("vellum-top-bar")
            .h(px(36. * s))
            .w_full()
            .flex_shrink_0()
            .bg(bar_bg)
            .border_b_1()
            .border_color(border)
            .items_center()
            .pl_2()
            .child(
                h_flex()
                    .h_full()
                    .items_center()
                    .gap_1()
                    .flex_shrink_1()
                    .min_w_0()
                    .child(
                        div()
                            .rounded_sm()
                            .when(sidebar_open, |el| el.bg(active_btn_bg))
                            .child(
                                Button::new("btn-toggle-sidebar")
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(IconName::PanelLeft))
                                    .tooltip("Дерево файлов (Ctrl+B)")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_sidebar(cx);
                                    })),
                            ),
                    )
                    .child(
                        h_flex()
                            .id("tabs-strip")
                            .h_full()
                            .min_w_0()
                            .items_end()
                            .overflow_x_scroll()
                            .gap_0p5()
                            .children(self.tabs.iter().enumerate().map(|(idx, tab)| {
                                let is_active = idx == active_idx;
                                let title = SharedString::from(tab.title.clone());
                                let dirty = tab.dirty;

                                h_flex()
                                    .id(("tab-item", idx))
                                    .h(px(30. * s))
                                    .max_w(px(190. * s))
                                    .flex_shrink_0()
                                    .px_2p5()
                                    .gap_1p5()
                                    .items_center()
                                    .rounded_t_md()
                                    .cursor_pointer()
                                    .text_xs()
                                    .when(is_active, |el| {
                                        el.bg(active_bg)
                                            .text_color(fg)
                                            .border_t_1()
                                            .border_l_1()
                                            .border_r_1()
                                            .border_color(border)
                                    })
                                    .when(!is_active, |el| {
                                        el.text_color(muted)
                                            .hover(move |s| s.bg(hover_bg).text_color(fg))
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.select_tab_in_active_pane(idx, window, cx);
                                    }))
                                    .on_mouse_down(
                                        MouseButton::Middle,
                                        cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.close_tab(idx, window, cx);
                                        }),
                                    )
                                    .when(dirty, |el| {
                                        el.child(
                                            div()
                                                .size(px(6.))
                                                .rounded_full()
                                                .bg(accent)
                                                .flex_shrink_0(),
                                        )
                                    })
                                    .child(div().truncate().child(title))
                                    .child(
                                        div()
                                            .id(("tab-close", idx))
                                            .ml_1()
                                            .p(px(2.))
                                            .rounded_sm()
                                            .text_color(muted)
                                            .hover(move |s| s.bg(hover_bg).text_color(fg))
                                            .child(Icon::new(IconName::X).size(px(11.)))
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation();
                                            })
                                            .on_click(cx.listener(
                                                move |this, _, window, cx| {
                                                    cx.stop_propagation();
                                                    this.close_tab(idx, window, cx);
                                                },
                                            )),
                                    )
                            })),
                    )
                    .child(
                        Button::new("btn-new-tab")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Plus))
                            .tooltip("Новая вкладка (Ctrl+N)")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.create_empty_tab(window, cx);
                            })),
                    ),
            )
            // Dedicated drag area (HTCAPTION)
            .child(
                div()
                    .id("window-drag-spacer")
                    .flex_1()
                    .min_w(px(32.))
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            // Compact right actions (HTCLIENT)
            .child(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_0p5()
                    .pr_2()
                    .child(
                        Button::new("btn-open-file")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::FolderOpen))
                            .tooltip("Открыть файл (Ctrl+O)")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.prompt_open_file(window, cx);
                            })),
                    )
                    .child(
                        Button::new("btn-save-file")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Save))
                            .tooltip("Сохранить (Ctrl+S)")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.save_current_tab(false, window, cx);
                            })),
                    )
                    .child(
                        Button::new("btn-search")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Search))
                            .tooltip("Поиск и замена в файле (Ctrl+F)")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.trigger_search(window, cx);
                            })),
                    )
                    .child(
                        div()
                            .rounded_sm()
                            .when(global_search_open, |el| el.bg(active_btn_bg))
                            .child(
                                Button::new("btn-global-search")
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(IconName::FileSearch))
                                    .tooltip("Поиск по всем вкладкам (Ctrl+Shift+F)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.toggle_global_search(window, cx);
                                    })),
                            ),
                    )
                    .child(
                        Button::new("btn-palette")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Terminal))
                            .tooltip("Командная палитра и утилиты (Ctrl+K)")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_command_palette("", window, cx);
                            })),
                    )
                    .child(
                        div()
                            .rounded_sm()
                            .when(split_enabled, |el| el.bg(active_btn_bg))
                            .child(
                                Button::new("btn-split")
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(IconName::Columns2))
                                    .tooltip("Разделить экран (Ctrl+\\)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.toggle_split(window, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .rounded_sm()
                            .when(soft_wrap, |el| el.bg(active_btn_bg))
                            .child(
                                Button::new("btn-wrap")
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(IconName::TextWrap))
                                    .tooltip("Перенос слов (Alt+Z)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.toggle_word_wrap(window, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .rounded_sm()
                            .when(always_on_top, |el| el.bg(active_btn_bg))
                            .child(
                                Button::new("btn-pin-top")
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(IconName::Pin))
                                    .tooltip("Поверх всех окон (Ctrl+Shift+T)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.toggle_always_on_top(window, cx);
                                    })),
                            ),
                    )
                    .child(
                        Button::new("btn-default-app")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::AppWindow))
                            .tooltip("Сделать Vellum блокнотом по умолчанию в Windows")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_default_app_registration(cx);
                            })),
                    )
                    .child(
                        Button::new("btn-theme")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(if self.dark_mode {
                                IconName::Sun
                            } else {
                                IconName::Moon
                            }))
                            .tooltip("Сменить тему")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_theme(window, cx);
                            })),
                    ),
            )
            // Native Windows controls
            .child(
                h_flex()
                    .h_full()
                    .flex_shrink_0()
                    .items_center()
                    .child(
                        div()
                            .id("win-min")
                            .w(px(40.))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(fg)
                            .hover(move |s| s.bg(hover_bg))
                            .window_control_area(WindowControlArea::Min)
                            .child(Icon::new(IconName::WindowMinimize).small()),
                    )
                    .child(
                        div()
                            .id("win-max")
                            .w(px(40.))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(fg)
                            .hover(move |s| s.bg(hover_bg))
                            .window_control_area(WindowControlArea::Max)
                            .child(
                                Icon::new(if is_maximized {
                                    IconName::WindowRestore
                                } else {
                                    IconName::WindowMaximize
                                })
                                .small(),
                            ),
                    )
                    .child(
                        div()
                            .id("win-close")
                            .w(px(40.))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(fg)
                            .hover(move |s| s.bg(danger).text_color(danger_fg))
                            .window_control_area(WindowControlArea::Close)
                            .child(Icon::new(IconName::WindowClose).small()),
                    ),
            )
    }

    fn render_editor_pane(
        &self,
        pane: ActivePane,
        tab_index: usize,
        show_header: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let border = theme.border;
        let muted = theme.muted_foreground;
        let fg = theme.foreground;
        let accent = theme.primary;
        let is_focused_pane = self.active_pane == pane;
        let font_size = self.font_size;

        let tab = &self.tabs[tab_index.min(self.tabs.len().saturating_sub(1))];
        let editor_entity = tab.editor.clone();
        let header_title = SharedString::from(tab.title.clone());

        v_flex()
            .id(match pane {
                ActivePane::Primary => "pane-primary",
                ActivePane::Secondary => "pane-secondary",
            })
            .size_full()
            .capture_any_mouse_down(cx.listener(move |this, _, _, cx| {
                let mut changed = false;
                if this.active_pane != pane {
                    this.active_pane = pane;
                    this.sync_sidebar_active(cx);
                    changed = true;
                }
                if this.status_popup != StatusPopup::None {
                    this.status_popup = StatusPopup::None;
                    changed = true;
                }
                if this.palette_open {
                    this.palette_open = false;
                    changed = true;
                }
                if changed {
                    cx.notify();
                }
            }))
            .when(show_header, |el| {
                el.child(
                    h_flex()
                        .h(px(24.))
                        .px_3()
                        .items_center()
                        .justify_between()
                        .border_b_1()
                        .border_color(border)
                        .text_xs()
                        .text_color(if is_focused_pane { fg } else { muted })
                        .child(header_title)
                        .when(pane == ActivePane::Secondary && self.tabs.len() > 1, |h| {
                            h.child(
                                h_flex()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .id("split-diff-btn")
                                            .text_color(accent)
                                            .cursor_pointer()
                                            .child("Сравнить (Diff)")
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation();
                                            })
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.toggle_diff_view(window, cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("split-next-file")
                                            .text_color(muted)
                                            .cursor_pointer()
                                            .hover(move |s| s.text_color(fg))
                                            .child("След. файл →")
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation();
                                            })
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.active_pane = ActivePane::Secondary;
                                                this.cycle_tab(true, window, cx);
                                            })),
                                    ),
                            )
                        }),
                )
            })
            .child(
                div().flex_1().min_h_0().size_full().child(
                    Editor::new(&editor_entity)
                        .size_full()
                        .appearance(false)
                        .bordered(false)
                        .text_size(px(font_size)),
                ),
            )
    }

    fn render_markdown_preview_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let border = theme.border;
        let bg = theme.background;
        let header_bg = theme.title_bar;
        let muted = theme.muted_foreground;
        let content = self
            .current_tab()
            .map(|t| t.editor.read(cx).value())
            .unwrap_or_default();

        v_flex()
            .size_full()
            .bg(bg)
            .border_l_1()
            .border_color(border)
            .child(
                h_flex()
                    .h(px(24.))
                    .px_3()
                    .items_center()
                    .justify_between()
                    .bg(header_bg)
                    .border_b_1()
                    .border_color(border)
                    .text_xs()
                    .text_color(muted)
                    .child("Предпросмотр Markdown")
                    .child(
                        Button::new("md-preview-close")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::X))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.markdown_preview = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .id("md-preview-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_5()
                    .child(
                        TextView::markdown("vellum-md-preview", content)
                            .selectable(true),
                    ),
            )
    }

    fn render_status_popup(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if self.status_popup == StatusPopup::None {
            return None;
        }
        let theme = cx.theme();
        let bg = theme.popover;
        let border = theme.border;
        let fg = theme.foreground;
        let muted = theme.muted_foreground;
        let hover_bg = theme.list_hover;
        let accent = theme.primary;

        match self.status_popup {
            StatusPopup::None => None,
            StatusPopup::Language => {
                let current_lang = self
                    .current_tab()
                    .map(|t| t.language.as_str())
                    .unwrap_or("text");

                Some(
                    v_flex()
                        .id("popup-language")
                        .occlude()
                        .absolute()
                        .bottom(px(28.))
                        .right(px(140.))
                        .w(px(180.))
                        .max_h(px(300.))
                        .overflow_y_scroll()
                        .bg(bg)
                        .border_1()
                        .border_color(border)
                        .rounded_md()
                        .shadow_md()
                        .py_1()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .child(
                            div()
                                .px_2p5()
                                .py_1()
                                .text_xs()
                                .text_color(muted)
                                .child("Синтаксис"),
                        )
                        .children(ALL_LANGUAGES.iter().enumerate().map(|(i, &(id, label))| {
                            let selected = id == current_lang;
                            h_flex()
                                .id(("lang-opt", i))
                                .h(px(26.))
                                .px_2p5()
                                .items_center()
                                .justify_between()
                                .cursor_pointer()
                                .text_xs()
                                .text_color(if selected { accent } else { fg })
                                .hover(move |s| s.bg(hover_bg))
                                .child(label)
                                .when(selected, |el| el.child("✓"))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.set_current_language(id, cx);
                                    }),
                                )
                        }))
                        .into_any_element(),
                )
            }
            StatusPopup::Encoding => {
                let current_enc = self
                    .current_tab()
                    .map(|t| t.encoding)
                    .unwrap_or(FileEncoding::Utf8);
                let has_file = self.current_tab().and_then(|t| t.path.as_ref()).is_some();

                Some(
                    v_flex()
                        .id("popup-encoding")
                        .occlude()
                        .absolute()
                        .bottom(px(28.))
                        .right(px(64.))
                        .w(px(220.))
                        .bg(bg)
                        .border_1()
                        .border_color(border)
                        .rounded_md()
                        .shadow_md()
                        .py_1()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .child(
                            div()
                                .px_2p5()
                                .py_1()
                                .text_xs()
                                .text_color(muted)
                                .child("Сохранить в кодировке"),
                        )
                        .children(FileEncoding::ALL.iter().enumerate().map(|(i, &enc)| {
                            let selected = enc == current_enc;
                            h_flex()
                                .id(("enc-save-opt", i))
                                .h(px(26.))
                                .px_2p5()
                                .items_center()
                                .justify_between()
                                .cursor_pointer()
                                .text_xs()
                                .text_color(if selected { accent } else { fg })
                                .hover(move |s| s.bg(hover_bg))
                                .child(enc.label())
                                .when(selected, |el| el.child("✓"))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.set_current_encoding(enc, false, window, cx);
                                    }),
                                )
                        }))
                        .when(has_file, |el| {
                            el.child(div().my_1().h(px(1.)).bg(border))
                                .child(
                                    div()
                                        .px_2p5()
                                        .py_1()
                                        .text_xs()
                                        .text_color(muted)
                                        .child("Переоткрыть с диска в"),
                                )
                                .children(FileEncoding::ALL.iter().enumerate().map(|(i, &enc)| {
                                    h_flex()
                                        .id(("enc-reopen-opt", i))
                                        .h(px(26.))
                                        .px_2p5()
                                        .items_center()
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(fg)
                                        .hover(move |s| s.bg(hover_bg))
                                        .child(enc.label())
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.set_current_encoding(enc, true, window, cx);
                                            }),
                                        )
                                }))
                        })
                        .into_any_element(),
                )
            }
            StatusPopup::Zoom => {
                let text_pct = ((self.font_size / 14.0) * 100.0).round() as i32;
                let ui_pct = (self.ui_scale * 100.0).round() as i32;
                let font_px = self.font_size.round() as i32;
                let btn_bg = theme.secondary;

                Some(
                    v_flex()
                        .id("popup-zoom")
                        .occlude()
                        .absolute()
                        .bottom(px(28. * self.ui_scale))
                        .right(px(12.))
                        .w(px(250.))
                        .bg(bg)
                        .border_1()
                        .border_color(border)
                        .rounded_md()
                        .shadow_md()
                        .p_3()
                        .gap_2p5()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(muted)
                                .child("Масштаб"),
                        )
                        // Text zoom row
                        .child(
                            h_flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .child(div().text_color(fg).child("Текст"))
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .id("zoom-text-minus")
                                                .w(px(24.))
                                                .h(px(22.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .rounded_sm()
                                                .bg(btn_bg)
                                                .text_color(fg)
                                                .cursor_pointer()
                                                .hover(move |s| s.bg(hover_bg))
                                                .child("−")
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.adjust_zoom(Some(-1.0), cx);
                                                    }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("zoom-text-reset")
                                                .min_w(px(74.))
                                                .text_center()
                                                .text_color(accent)
                                                .cursor_pointer()
                                                .child(format!("{text_pct}% ({font_px}px)"))
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.adjust_zoom(None, cx);
                                                    }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("zoom-text-plus")
                                                .w(px(24.))
                                                .h(px(22.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .rounded_sm()
                                                .bg(btn_bg)
                                                .text_color(fg)
                                                .cursor_pointer()
                                                .hover(move |s| s.bg(hover_bg))
                                                .child("+")
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.adjust_zoom(Some(1.0), cx);
                                                    }),
                                                ),
                                        ),
                                ),
                        )
                        // UI scale row
                        .child(
                            h_flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .child(div().text_color(fg).child("Интерфейс"))
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .id("zoom-ui-minus")
                                                .w(px(24.))
                                                .h(px(22.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .rounded_sm()
                                                .bg(btn_bg)
                                                .text_color(fg)
                                                .cursor_pointer()
                                                .hover(move |s| s.bg(hover_bg))
                                                .child("−")
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, window, cx| {
                                                        cx.stop_propagation();
                                                        this.adjust_ui_scale(
                                                            Some(-0.1),
                                                            window,
                                                            cx,
                                                        );
                                                    }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("zoom-ui-reset")
                                                .min_w(px(74.))
                                                .text_center()
                                                .text_color(accent)
                                                .cursor_pointer()
                                                .child(format!("{ui_pct}%"))
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, window, cx| {
                                                        cx.stop_propagation();
                                                        this.adjust_ui_scale(None, window, cx);
                                                    }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("zoom-ui-plus")
                                                .w(px(24.))
                                                .h(px(22.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .rounded_sm()
                                                .bg(btn_bg)
                                                .text_color(fg)
                                                .cursor_pointer()
                                                .hover(move |s| s.bg(hover_bg))
                                                .child("+")
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, window, cx| {
                                                        cx.stop_propagation();
                                                        this.adjust_ui_scale(
                                                            Some(0.1),
                                                            window,
                                                            cx,
                                                        );
                                                    }),
                                                ),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .pt_1()
                                .border_t_1()
                                .border_color(border)
                                .text_xs()
                                .text_color(muted)
                                .child("Текст: Ctrl ±/0 · UI: Ctrl+Alt ±/0"),
                        )
                        .into_any_element(),
                )
            }
        }
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let border = theme.border;
        let bg = theme.title_bar;
        let muted = theme.muted_foreground;
        let fg = theme.foreground;
        let accent = theme.primary;

        let tab = self.current_tab();
        let (
            line,
            col,
            lang_label,
            encoding_label,
            eol_label,
            path_label,
            has_disk_file,
            live_tail,
            is_md,
            bookmark_count,
        ) = match tab {
            Some(t) => {
                let (l, c) = t.last_cursor;
                let path_str = t
                    .path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                (
                    l + 1,
                    c + 1,
                    display_label_for_id(&t.language),
                    t.encoding.label(),
                    t.line_ending.label(),
                    path_str,
                    t.path.is_some(),
                    t.live_tail,
                    t.is_markdown(),
                    t.bookmarks.len(),
                )
            }
            None => (
                1,
                1,
                "Plain Text",
                "UTF-8",
                "CRLF",
                String::new(),
                false,
                false,
                false,
                0,
            ),
        };

        let left_text = self.status_message.clone().unwrap_or(path_label);
        let zoom_pct = ((self.font_size / 14.0) * 100.0).round() as i32;
        let ui_pct = (self.ui_scale * 100.0).round() as i32;
        let zoom_label = if ui_pct == 100 {
            format!("{zoom_pct}%")
        } else {
            format!("{zoom_pct}% · UI {ui_pct}%")
        };
        let lang_open = self.status_popup == StatusPopup::Language;
        let enc_open = self.status_popup == StatusPopup::Encoding;
        let zoom_open = self.status_popup == StatusPopup::Zoom;
        let md_open = self.markdown_preview;

        let update_badge = match &self.update_status {
            UpdateStatus::Idle => None,
            UpdateStatus::Available(info) => {
                let info_clone = info.clone();
                let label = format!("Доступна v{} · Обновить", info.version);
                Some(
                    div()
                        .id("status-update-available")
                        .px_2()
                        .py(px(1.))
                        .rounded_sm()
                        .bg(accent)
                        .text_color(theme.primary_foreground)
                        .cursor_pointer()
                        .child(SharedString::from(label))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.start_background_update(info_clone.clone(), cx);
                        }))
                        .into_any_element(),
                )
            }
            UpdateStatus::Downloading(ver) => Some(
                div()
                    .px_1p5()
                    .text_color(accent)
                    .child(SharedString::from(format!("Обновление v{ver}...")))
                    .into_any_element(),
            ),
            UpdateStatus::ReadyToRestart(prepared) => {
                let prepared_clone = prepared.clone();
                Some(
                    div()
                        .id("status-update-restart")
                        .px_2()
                        .py(px(1.))
                        .rounded_sm()
                        .bg(accent)
                        .text_color(theme.primary_foreground)
                        .cursor_pointer()
                        .child("Перезагрузить для применения обновлений")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.restart_for_update(prepared_clone.clone(), cx);
                        }))
                        .into_any_element(),
                )
            }
        };

        h_flex()
            .h(px(24. * self.ui_scale))
            .w_full()
            .px_3()
            .items_center()
            .justify_between()
            .bg(bg)
            .border_t_1()
            .border_color(border)
            .text_xs()
            .text_color(muted)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_2()
                    .pr_4()
                    .when_some(update_badge, |el, badge| el.child(badge))
                    .child(div().min_w_0().truncate().child(SharedString::from(left_text))),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_3()
                    .when(bookmark_count > 0, |row| {
                        row.child(
                            div()
                                .id("status-bookmarks")
                                .cursor_pointer()
                                .text_color(accent)
                                .child(format!("★ {}", bookmark_count))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.jump_bookmark(true, window, cx);
                                })),
                        )
                    })
                    .when(has_disk_file, |row| {
                        row.child(
                            div()
                                .id("status-live-tail")
                                .cursor_pointer()
                                .text_color(if live_tail { accent } else { muted })
                                .hover(move |s| s.text_color(fg))
                                .child(if live_tail {
                                    "● Автообн.: вкл"
                                } else {
                                    "Автообн.: выкл"
                                })
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_live_tail(window, cx);
                                })),
                        )
                    })
                    .when(is_md, |row| {
                        row.child(
                            div()
                                .id("status-md-preview")
                                .cursor_pointer()
                                .text_color(if md_open { accent } else { muted })
                                .hover(move |s| s.text_color(fg))
                                .child("Превью MD")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_markdown_preview(cx);
                                })),
                        )
                    })
                    .child(
                        div()
                            .id("status-cursor")
                            .cursor_pointer()
                            .hover(move |s| s.text_color(fg))
                            .child(format!("Стр {}, Стлб {}", line, col))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_command_palette(":", window, cx);
                            })),
                    )
                    .child(
                        div()
                            .id("status-lang")
                            .cursor_pointer()
                            .text_color(if lang_open { accent } else { muted })
                            .hover(move |s| s.text_color(fg))
                            .child(lang_label)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.status_popup = if this.status_popup == StatusPopup::Language {
                                    StatusPopup::None
                                } else {
                                    StatusPopup::Language
                                };
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("status-encoding")
                            .cursor_pointer()
                            .text_color(if enc_open { accent } else { muted })
                            .hover(move |s| s.text_color(fg))
                            .child(encoding_label)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.status_popup = if this.status_popup == StatusPopup::Encoding {
                                    StatusPopup::None
                                } else {
                                    StatusPopup::Encoding
                                };
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("status-whitespaces")
                            .cursor_pointer()
                            .text_color(if self.show_whitespaces { accent } else { muted })
                            .hover(move |s| s.text_color(fg))
                            .child(if self.show_whitespaces {
                                "¶ Скрытые: вкл"
                            } else {
                                "¶"
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_show_whitespaces(window, cx);
                            })),
                    )
                    .child(
                        div()
                            .id("status-eol")
                            .cursor_pointer()
                            .hover(move |s| s.text_color(fg))
                            .child(eol_label)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_line_ending(cx);
                            })),
                    )
                    .child(
                        div()
                            .id("status-zoom")
                            .cursor_pointer()
                            .text_color(if zoom_open { accent } else { muted })
                            .hover(move |s| s.text_color(fg))
                            .child(SharedString::from(zoom_label))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.status_popup = if this.status_popup == StatusPopup::Zoom {
                                    StatusPopup::None
                                } else {
                                    StatusPopup::Zoom
                                };
                                cx.notify();
                            })),
                    ),
            )
    }
}

impl Render for VellumApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bg = cx.theme().background;

        let editor_area = if let Some(diff) = &self.diff_view {
            diff.clone().into_any_element()
        } else if self.markdown_preview {
            h_resizable("vellum-md-split")
                .child(resizable_panel().child(self.render_editor_pane(
                    ActivePane::Primary,
                    self.active_tab,
                    false,
                    cx,
                )))
                .child(resizable_panel().child(self.render_markdown_preview_pane(cx)))
                .into_any_element()
        } else if self.split_enabled {
            let sec_idx = self
                .secondary_tab
                .unwrap_or(self.active_tab)
                .min(self.tabs.len().saturating_sub(1));

            h_resizable("vellum-split-panes")
                .child(resizable_panel().child(self.render_editor_pane(
                    ActivePane::Primary,
                    self.active_tab,
                    true,
                    cx,
                )))
                .child(resizable_panel().child(self.render_editor_pane(
                    ActivePane::Secondary,
                    sec_idx,
                    true,
                    cx,
                )))
                .into_any_element()
        } else {
            self.render_editor_pane(ActivePane::Primary, self.active_tab, false, cx)
                .into_any_element()
        };

        let workspace = if self.sidebar_open {
            h_resizable("vellum-workspace")
                .child(
                    resizable_panel()
                        .size(px(220.))
                        .size_range(px(150.)..px(420.))
                        .child(self.sidebar.clone()),
                )
                .child(resizable_panel().child(editor_area))
                .into_any_element()
        } else {
            editor_area
        };

        let popup = self.render_status_popup(cx);

        v_flex()
            .relative()
            .size_full()
            .bg(bg)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &NewTab, window, cx| {
                this.create_empty_tab(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenFile, window, cx| {
                this.prompt_open_file(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenFolder, window, cx| {
                this.prompt_open_folder(window, cx);
            }))
            .on_action(cx.listener(|this, _: &SaveFile, window, cx| {
                this.save_current_tab(false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SaveFileAs, window, cx| {
                this.save_current_tab(true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
                let idx = this.current_tab_index();
                this.close_tab(idx, window, cx);
            }))
            .on_action(cx.listener(|this, _: &NextTab, window, cx| {
                this.cycle_tab(true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &PrevTab, window, cx| {
                this.cycle_tab(false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
                this.toggle_sidebar(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleSplit, window, cx| {
                this.toggle_split(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleWordWrap, window, cx| {
                this.toggle_word_wrap(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleShowWhitespaces, window, cx| {
                this.toggle_show_whitespaces(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleTheme, window, cx| {
                this.toggle_theme(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| {
                this.adjust_zoom(Some(1.0), cx);
            }))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| {
                this.adjust_zoom(Some(-1.0), cx);
            }))
            .on_action(cx.listener(|this, _: &ZoomReset, _, cx| {
                this.adjust_zoom(None, cx);
            }))
            .on_action(cx.listener(|this, _: &UiZoomIn, window, cx| {
                this.adjust_ui_scale(Some(0.1), window, cx);
            }))
            .on_action(cx.listener(|this, _: &UiZoomOut, window, cx| {
                this.adjust_ui_scale(Some(-0.1), window, cx);
            }))
            .on_action(cx.listener(|this, _: &UiZoomReset, window, cx| {
                this.adjust_ui_scale(None, window, cx);
            }))
            .on_action(cx.listener(|this, _: &TriggerSearch, window, cx| {
                this.trigger_search(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleGlobalSearch, window, cx| {
                this.toggle_global_search(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleCommandPalette, window, cx| {
                if this.palette_open {
                    this.palette_open = false;
                    this.focus_current_editor(window, cx);
                    cx.notify();
                } else {
                    this.open_command_palette("", window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &OpenGoToLine, window, cx| {
                this.open_command_palette(":", window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleLineFilter, window, cx| {
                this.toggle_line_filter(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleMarkdownPreview, _, cx| {
                this.toggle_markdown_preview(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleDiffView, window, cx| {
                this.toggle_diff_view(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleAlwaysOnTop, window, cx| {
                this.toggle_always_on_top(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleBookmark, _, cx| {
                this.toggle_bookmark(cx);
            }))
            .on_action(cx.listener(|this, _: &NextBookmark, window, cx| {
                this.jump_bookmark(true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &PrevBookmark, window, cx| {
                this.jump_bookmark(false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &DismissPopups, window, cx| {
                let mut handled = false;
                if this.palette_open {
                    this.palette_open = false;
                    this.focus_current_editor(window, cx);
                    handled = true;
                } else if this.status_popup != StatusPopup::None {
                    this.status_popup = StatusPopup::None;
                    handled = true;
                } else if this.diff_view.is_some() {
                    this.diff_view = None;
                    this._diff_sub = None;
                    this.focus_current_editor(window, cx);
                    handled = true;
                } else if this.line_filter_open {
                    this.line_filter_open = false;
                    this.focus_current_editor(window, cx);
                    handled = true;
                } else if this.global_search_open {
                    this.global_search_open = false;
                    this.focus_current_editor(window, cx);
                    handled = true;
                }
                if handled {
                    cx.notify();
                }
            }))
            .child(self.render_top_bar(window, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                        for path in paths.paths() {
                            if path.is_dir() {
                                this.sidebar_open = true;
                                this.sidebar
                                    .update(cx, |sb, cx| sb.set_root(path.clone(), cx));
                            } else if path.is_file() {
                                this.open_path(path.clone(), window, cx);
                            }
                        }
                        this.schedule_autosave(cx);
                        cx.notify();
                    }))
                    .child(workspace),
            )
            .when(self.line_filter_open, |el| {
                el.child(self.line_filter.clone())
            })
            .when(self.global_search_open, |el| {
                el.child(self.global_search.clone())
            })
            .child(self.render_status_bar(cx))
            .when(self.palette_open, |el| el.child(self.palette.clone()))
            .when_some(popup, |el, p| el.child(p))
    }
}
