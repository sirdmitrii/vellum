use std::time::Duration;

use gpui::{
    AppContext as _, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Subscription, Task, Window, div,
    prelude::FluentBuilder as _, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit_assets::IconName;

#[derive(Debug, Clone)]
pub struct SearchMatch {
    pub tab_id: String,
    pub tab_title: String,
    pub line: u32,
    pub col: u32,
    pub preview: String,
}

#[derive(Debug, Clone)]
pub struct SearchableTab {
    pub id: String,
    pub title: String,
    pub content: String,
}

pub enum GlobalSearchEvent {
    JumpToMatch {
        tab_id: String,
        line: u32,
        col: u32,
    },
    RequestSearchData,
    Close,
}

pub struct GlobalSearchPanel {
    query_input: Entity<InputState>,
    case_sensitive: bool,
    results: Vec<SearchMatch>,
    truncated: bool,
    searching: bool,
    search_task: Option<Task<()>>,
    _sub: Subscription,
}

impl gpui::EventEmitter<GlobalSearchEvent> for GlobalSearchPanel {}

impl GlobalSearchPanel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Поиск по всем открытым файлам...")
        });

        let _sub = cx.subscribe_in(&query_input, window, |this, _, event, _, cx| {
            match event {
                InputEvent::Change => {
                    this.schedule_search(cx);
                }
                InputEvent::PressEnter { .. } => {
                    if let Some(first) = this.results.first().cloned() {
                        cx.emit(GlobalSearchEvent::JumpToMatch {
                            tab_id: first.tab_id,
                            line: first.line,
                            col: first.col,
                        });
                    }
                }
                _ => {}
            }
        });

        Self {
            query_input,
            case_sensitive: false,
            results: Vec::new(),
            truncated: false,
            searching: false,
            search_task: None,
            _sub,
        }
    }

    pub fn focus_input(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.query_input.update(cx, |input, cx| input.focus(window, cx));
    }

    pub fn schedule_search(&mut self, cx: &mut Context<Self>) {
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
            let _ = this.update(cx, |_, cx| {
                cx.emit(GlobalSearchEvent::RequestSearchData);
            });
        });
        self.search_task = Some(task);
    }

    pub fn run_search(&mut self, tabs: Vec<SearchableTab>, cx: &mut Context<Self>) {
        let query = self.query_input.read(cx).value().to_string();
        if query.is_empty() {
            self.results.clear();
            self.truncated = false;
            self.searching = false;
            cx.notify();
            return;
        }

        let case_sensitive = self.case_sensitive;
        self.searching = true;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { execute_search(&tabs, &query, case_sensitive) });

        cx.spawn(async move |this, cx| {
            let (results, truncated) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.results = results;
                this.truncated = truncated;
                this.searching = false;
                cx.notify();
            });
        })
        .detach();
    }
}

const MAX_RESULTS: usize = 500;

fn execute_search(
    tabs: &[SearchableTab],
    query: &str,
    case_sensitive: bool,
) -> (Vec<SearchMatch>, bool) {
    let needle = if case_sensitive {
        query.to_string()
    } else {
        query.to_lowercase()
    };

    let mut matches = Vec::new();
    let mut truncated = false;

    for tab in tabs {
        for (line_idx, line_str) in tab.content.lines().enumerate() {
            let found_byte = if case_sensitive {
                line_str.find(&needle)
            } else {
                line_str.to_lowercase().find(&needle)
            };

            if let Some(byte_pos) = found_byte {
                let col = line_str[..byte_pos.min(line_str.len())]
                    .chars()
                    .count() as u32;
                let preview = make_preview(line_str, col as usize);
                matches.push(SearchMatch {
                    tab_id: tab.id.clone(),
                    tab_title: tab.title.clone(),
                    line: line_idx as u32,
                    col,
                    preview,
                });

                if matches.len() >= MAX_RESULTS {
                    truncated = true;
                    return (matches, truncated);
                }
            }
        }
    }

    (matches, truncated)
}

fn make_preview(line: &str, match_char_col: usize) -> String {
    let trimmed = line.trim();
    if trimmed.chars().count() <= 140 {
        return trimmed.to_string();
    }
    let start = match_char_col.saturating_sub(40);
    let snippet: String = line.chars().skip(start).take(140).collect();
    if start > 0 {
        format!("…{}", snippet.trim_start())
    } else {
        format!("{}…", snippet.trim_end())
    }
}

impl Render for GlobalSearchPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let bg = theme.sidebar;
        let border = theme.border;
        let fg = theme.foreground;
        let muted = theme.muted_foreground;
        let hover_bg = theme.list_hover;
        let active_bg = theme.secondary;
        let accent = theme.primary;

        let count_label = if self.searching {
            "Поиск...".to_string()
        } else if self.query_input.read(cx).value().is_empty() {
            String::new()
        } else if self.truncated {
            format!("{}+ совпадений", self.results.len())
        } else {
            format!("{} совп.", self.results.len())
        };

        let case_sensitive = self.case_sensitive;

        v_flex()
            .h(px(210.))
            .w_full()
            .flex_shrink_0()
            .bg(bg)
            .border_t_1()
            .border_color(border)
            .child(
                h_flex()
                    .h(px(34.))
                    .px_3()
                    .gap_2()
                    .items_center()
                    .border_b_1()
                    .border_color(border)
                    .child(Icon::new(IconName::Search).xsmall().text_color(muted))
                    .child(
                        div()
                            .w(px(320.))
                            .child(Input::new(&self.query_input).xsmall()),
                    )
                    .child(
                        div()
                            .id("global-search-case")
                            .px_1p5()
                            .py(px(2.))
                            .rounded_sm()
                            .cursor_pointer()
                            .text_xs()
                            .text_color(if case_sensitive { accent } else { muted })
                            .when(case_sensitive, |el| el.bg(active_bg))
                            .hover(move |s| s.bg(hover_bg).text_color(fg))
                            .child("Aa")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.case_sensitive = !this.case_sensitive;
                                cx.emit(GlobalSearchEvent::RequestSearchData);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(muted)
                            .child(SharedString::from(count_label)),
                    )
                    .child(
                        Button::new("global-search-close")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::X))
                            .tooltip("Закрыть (Esc)")
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(GlobalSearchEvent::Close);
                            })),
                    ),
            )
            .child(
                v_flex()
                    .id("global-search-results")
                    .flex_1()
                    .overflow_y_scroll()
                    .py_1()
                    .children(self.results.iter().enumerate().map(|(idx, m)| {
                        let tab_id = m.tab_id.clone();
                        let line = m.line;
                        let col = m.col;
                        let loc = SharedString::from(format!("{}:{}", m.tab_title, m.line + 1));
                        let preview = SharedString::from(m.preview.clone());

                        h_flex()
                            .id(("search-match", idx))
                            .h(px(24.))
                            .px_3()
                            .gap_3()
                            .items_center()
                            .cursor_pointer()
                            .text_xs()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(GlobalSearchEvent::JumpToMatch {
                                    tab_id: tab_id.clone(),
                                    line,
                                    col,
                                });
                            }))
                            .child(
                                div()
                                    .w(px(170.))
                                    .flex_shrink_0()
                                    .truncate()
                                    .text_color(accent)
                                    .child(loc),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(fg)
                                    .child(preview),
                            )
                    })),
            )
    }
}
