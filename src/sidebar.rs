use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder as _, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit_assets::IconName;

use crate::io::{DirEntryItem, read_dir_blocking};

#[derive(Debug, Clone)]
pub struct TreeRow {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub depth: usize,
    pub expanded: bool,
}

pub enum SidebarEvent {
    OpenFile(PathBuf),
    RequestOpenFolder,
}

pub struct FileSidebar {
    root: Option<PathBuf>,
    rows: Vec<TreeRow>,
    expanded: HashSet<PathBuf>,
    loading: bool,
    active_file: Option<PathBuf>,
}

impl gpui::EventEmitter<SidebarEvent> for FileSidebar {}

impl FileSidebar {
    pub fn new(initial_root: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let mut sidebar = Self {
            root: initial_root.clone(),
            rows: Vec::new(),
            expanded: HashSet::new(),
            loading: false,
            active_file: None,
        };
        if let Some(dir) = initial_root {
            sidebar.set_root(dir, cx);
        }
        sidebar
    }

    pub fn root(&self) -> Option<&PathBuf> {
        self.root.as_ref()
    }

    pub fn set_active_file(&mut self, path: Option<PathBuf>, cx: &mut Context<Self>) {
        if self.active_file != path {
            self.active_file = path;
            cx.notify();
        }
    }

    pub fn set_root(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        self.root = Some(dir.clone());
        self.expanded.clear();
        self.rows.clear();
        self.loading = true;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { read_dir_blocking(&dir) });

        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.loading = false;
                if let Ok(entries) = result {
                    this.rows = entries
                        .into_iter()
                        .map(|e| TreeRow {
                            name: e.name,
                            path: e.path,
                            is_dir: e.is_dir,
                            depth: 0,
                            expanded: false,
                        })
                        .collect();
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn toggle_dir(&mut self, row_index: usize, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(row_index).cloned() else {
            return;
        };
        if !row.is_dir {
            cx.emit(SidebarEvent::OpenFile(row.path));
            return;
        }

        if row.expanded {
            // Collapse: remove all subsequent rows with greater depth.
            self.expanded.remove(&row.path);
            if let Some(target) = self.rows.get_mut(row_index) {
                target.expanded = false;
            }
            let base_depth = row.depth;
            let mut end = row_index + 1;
            while end < self.rows.len() && self.rows[end].depth > base_depth {
                self.expanded.remove(&self.rows[end].path);
                end += 1;
            }
            self.rows.drain((row_index + 1)..end);
            cx.notify();
            return;
        }

        // Expand asynchronously off UI thread.
        let dir_path = row.path.clone();
        let child_depth = row.depth + 1;
        self.expanded.insert(dir_path.clone());
        if let Some(target) = self.rows.get_mut(row_index) {
            target.expanded = true;
        }
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { read_dir_blocking(&dir_path) });

        cx.spawn(async move |this, cx| {
            let result: Result<Vec<DirEntryItem>, String> = task.await;
            let _ = this.update(cx, |this, cx| {
                let Ok(entries) = result else {
                    return;
                };
                // Re-find row in case rows shifted while loading.
                let Some(idx) = this.rows.iter().position(|r| r.path == row.path) else {
                    return;
                };
                if !this.rows[idx].expanded {
                    return;
                }
                // Guard against duplicate insertion.
                if this
                    .rows
                    .get(idx + 1)
                    .is_some_and(|next| next.depth > row.depth)
                {
                    return;
                }
                let children: Vec<TreeRow> = entries
                    .into_iter()
                    .map(|e| TreeRow {
                        name: e.name,
                        path: e.path,
                        is_dir: e.is_dir,
                        depth: child_depth,
                        expanded: false,
                    })
                    .collect();
                this.rows.splice((idx + 1)..(idx + 1), children);
                cx.notify();
            });
        })
        .detach();
    }

    fn root_name(&self) -> String {
        self.root
            .as_deref()
            .and_then(Path::file_name)
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Файлы".to_string())
    }
}

impl Render for FileSidebar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let bg = theme.sidebar;
        let border = theme.border;
        let muted = theme.muted_foreground;
        let fg = theme.foreground;
        let hover_bg = theme.list_hover;
        let active_bg = theme.list_active;

        let header = h_flex()
            .h(px(30.))
            .px_2p5()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .text_xs()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(muted)
                    .truncate()
                    .child(self.root_name()),
            )
            .child(
                Button::new("sidebar-open-folder")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(IconName::FolderOpen))
                    .tooltip("Открыть папку (Ctrl+Shift+O)")
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.emit(SidebarEvent::RequestOpenFolder);
                    })),
            );

        let body = if self.root.is_none() {
            v_flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_2()
                .p_4()
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child("Папка не открыта"),
                )
                .child(
                    Button::new("sidebar-empty-open")
                        .ghost()
                        .small()
                        .label("Открыть папку")
                        .on_click(cx.listener(|_, _, _, cx| {
                            cx.emit(SidebarEvent::RequestOpenFolder);
                        })),
                )
                .into_any_element()
        } else if self.loading {
            v_flex()
                .flex_1()
                .items_center()
                .justify_center()
                .child(div().text_xs().text_color(muted).child("Загрузка..."))
                .into_any_element()
        } else {
            let active_file = self.active_file.clone();
            v_flex()
                .id("sidebar-tree-scroll")
                .flex_1()
                .overflow_y_scroll()
                .py_1()
                .children(self.rows.iter().enumerate().map(|(idx, row)| {
                    let is_active = !row.is_dir
                        && active_file
                            .as_ref()
                            .is_some_and(|active| active == &row.path);
                    let indent = px(8. + (row.depth as f32) * 14.);
                    let icon_name = if row.is_dir {
                        if row.expanded {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        }
                    } else {
                        IconName::FileText
                    };

                    h_flex()
                        .id(("tree-row", idx))
                        .h(px(26.))
                        .pl(indent)
                        .pr_2()
                        .gap_1p5()
                        .items_center()
                        .cursor_pointer()
                        .text_xs()
                        .text_color(if is_active { fg } else { muted })
                        .when(is_active, |el| el.bg(active_bg))
                        .hover(move |style| style.bg(hover_bg).text_color(fg))
                        .child(Icon::new(icon_name).xsmall().text_color(muted))
                        .child(
                            div()
                                .flex_1()
                                .truncate()
                                .child(SharedString::from(row.name.clone())),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_dir(idx, cx);
                        }))
                }))
                .into_any_element()
        };

        v_flex()
            .size_full()
            .bg(bg)
            .border_r_1()
            .border_color(border)
            .child(header)
            .child(body)
    }
}
