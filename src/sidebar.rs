use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gpui::{
    Context, ExternalPaths, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder as _,
    px,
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
    Changed,
}

pub struct FileSidebar {
    root: Option<PathBuf>,
    rows: Vec<TreeRow>,
    expanded: HashSet<PathBuf>,
    pinned_files: Vec<PathBuf>,
    loading: bool,
    active_file: Option<PathBuf>,
}

impl gpui::EventEmitter<SidebarEvent> for FileSidebar {}

impl FileSidebar {
    pub fn new(
        initial_root: Option<PathBuf>,
        initial_pinned: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut sidebar = Self {
            root: initial_root.clone(),
            rows: Vec::new(),
            expanded: HashSet::new(),
            pinned_files: initial_pinned,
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

    pub fn pinned_files(&self) -> &[PathBuf] {
        &self.pinned_files
    }

    pub fn set_active_file(&mut self, path: Option<PathBuf>, cx: &mut Context<Self>) {
        if self.active_file != path {
            self.active_file = path;
            cx.notify();
        }
    }

    /// Accepts dropped files and folders from Windows Explorer.
    /// Files are added to the sidebar list without duplicates; a dropped folder opens as root.
    pub fn add_dropped_paths(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let mut first_dir: Option<PathBuf> = None;
        let mut added_any = false;

        for path in paths {
            if path.is_dir() {
                if first_dir.is_none() {
                    first_dir = Some(path.clone());
                }
            } else if path.is_file() && !self.pinned_files.iter().any(|p| p == path) {
                self.pinned_files.push(path.clone());
                added_any = true;
            }
        }

        if let Some(dir) = first_dir {
            self.set_root(dir, cx);
            added_any = true;
        }

        if added_any {
            cx.emit(SidebarEvent::Changed);
            cx.notify();
        }
    }

    fn remove_pinned(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.pinned_files.len() {
            self.pinned_files.remove(idx);
            cx.emit(SidebarEvent::Changed);
            cx.notify();
        }
    }

    fn clear_pinned(&mut self, cx: &mut Context<Self>) {
        if !self.pinned_files.is_empty() {
            self.pinned_files.clear();
            cx.emit(SidebarEvent::Changed);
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
                let Some(idx) = this.rows.iter().position(|r| r.path == row.path) else {
                    return;
                };
                if !this.rows[idx].expanded {
                    return;
                }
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
        let accent = theme.primary;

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

        let is_empty = self.root.is_none() && self.pinned_files.is_empty();

        let body = if is_empty {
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
                        .child("Перетащите сюда файлы или папку"),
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
        } else {
            let active_file = self.active_file.clone();
            let has_pinned = !self.pinned_files.is_empty();
            let has_root = self.root.is_some();

            v_flex()
                .id("sidebar-tree-scroll")
                .flex_1()
                .overflow_y_scroll()
                .py_1()
                // Dropped / pinned files section
                .when(has_pinned, |col| {
                    col.child(
                        h_flex()
                            .h(px(22.))
                            .px_2p5()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("Добавленные ({})", self.pinned_files.len()))
                            .child(
                                div()
                                    .id("pinned-clear")
                                    .cursor_pointer()
                                    .hover(move |s| s.text_color(fg))
                                    .child("Очистить")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.clear_pinned(cx);
                                    })),
                            ),
                    )
                    .children(self.pinned_files.iter().enumerate().map(|(idx, path)| {
                        let is_active = active_file.as_ref().is_some_and(|a| a == path);
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| path.display().to_string());
                        let path_for_open = path.clone();

                        h_flex()
                            .id(("pinned-file", idx))
                            .h(px(26.))
                            .pl_2p5()
                            .pr_1p5()
                            .gap_1p5()
                            .items_center()
                            .cursor_pointer()
                            .text_xs()
                            .text_color(if is_active { fg } else { muted })
                            .when(is_active, |el| el.bg(active_bg))
                            .hover(move |style| style.bg(hover_bg).text_color(fg))
                            .child(Icon::new(IconName::FileText).xsmall().text_color(muted))
                            .child(div().flex_1().truncate().child(SharedString::from(name)))
                            .child(
                                div()
                                    .id(("pinned-remove", idx))
                                    .p(px(2.))
                                    .rounded_sm()
                                    .text_color(muted)
                                    .hover(move |s| s.text_color(fg))
                                    .child(Icon::new(IconName::X).size(px(11.)))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.remove_pinned(idx, cx);
                                    })),
                            )
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(SidebarEvent::OpenFile(path_for_open.clone()));
                            }))
                            .on_mouse_down(
                                MouseButton::Middle,
                                cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.remove_pinned(idx, cx);
                                }),
                            )
                    }))
                    .when(has_root, |el| el.child(div().my_1().h(px(1.)).bg(border)))
                })
                // Folder tree section
                .when(self.loading, |col| {
                    col.child(
                        div()
                            .px_3()
                            .py_2()
                            .text_xs()
                            .text_color(muted)
                            .child("Загрузка..."),
                    )
                })
                .when(!self.loading, |col| {
                    col.children(self.rows.iter().enumerate().map(|(idx, row)| {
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
                })
                .into_any_element()
        };

        v_flex()
            .id("file-sidebar-root")
            .size_full()
            .bg(bg)
            .border_r_1()
            .border_color(border)
            .drag_over::<ExternalPaths>(move |style, _, _, _| {
                style.border_2().border_color(accent)
            })
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                cx.stop_propagation();
                this.add_dropped_paths(paths.paths(), cx);
            }))
            .child(header)
            .child(body)
    }
}
