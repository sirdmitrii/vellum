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
pub struct FilteredLine {
    pub line_num: u32,
    pub text: String,
}

pub enum LineFilterEvent {
    JumpToLine(u32),
    RequestContent,
    ExtractToNewTab(String),
    Close,
}

pub struct LineFilterPanel {
    query_input: Entity<InputState>,
    case_sensitive: bool,
    invert: bool,
    total_lines: usize,
    matched: Vec<FilteredLine>,
    truncated: bool,
    filtering: bool,
    debounce_task: Option<Task<()>>,
    _sub: Subscription,
}

impl gpui::EventEmitter<LineFilterEvent> for LineFilterPanel {}

const MAX_DISPLAY_LINES: usize = 3000;

impl LineFilterPanel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Фильтр строк (например: ERROR, WARN, timeout)...")
        });

        let _sub = cx.subscribe_in(&query_input, window, |this, _, event, _, cx| {
            match event {
                InputEvent::Change => this.schedule_filter(cx),
                InputEvent::PressEnter { .. } => {
                    if let Some(first) = this.matched.first() {
                        cx.emit(LineFilterEvent::JumpToLine(first.line_num));
                    }
                }
                _ => {}
            }
        });

        Self {
            query_input,
            case_sensitive: false,
            invert: false,
            total_lines: 0,
            matched: Vec::new(),
            truncated: false,
            filtering: false,
            debounce_task: None,
            _sub,
        }
    }

    pub fn focus_input(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.query_input.update(cx, |i, cx| i.focus(window, cx));
    }

    pub fn schedule_filter(&mut self, cx: &mut Context<Self>) {
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
            let _ = this.update(cx, |_, cx| {
                cx.emit(LineFilterEvent::RequestContent);
            });
        });
        self.debounce_task = Some(task);
    }

    pub fn run_filter(&mut self, content: String, cx: &mut Context<Self>) {
        let query = self.query_input.read(cx).value().to_string();
        if query.is_empty() {
            self.matched.clear();
            self.total_lines = 0;
            self.truncated = false;
            self.filtering = false;
            cx.notify();
            return;
        }

        let case_sensitive = self.case_sensitive;
        let invert = self.invert;
        self.filtering = true;
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            let needle = if case_sensitive {
                query
            } else {
                query.to_lowercase()
            };
            let mut matched = Vec::new();
            let mut total = 0usize;
            let mut truncated = false;

            for (idx, line) in content.lines().enumerate() {
                total += 1;
                let has_match = if case_sensitive {
                    line.contains(&needle)
                } else {
                    line.to_lowercase().contains(&needle)
                };
                if has_match != invert {
                    if matched.len() < MAX_DISPLAY_LINES {
                        matched.push(FilteredLine {
                            line_num: idx as u32,
                            text: line.to_string(),
                        });
                    } else {
                        truncated = true;
                    }
                }
            }

            (matched, total, truncated)
        });

        cx.spawn(async move |this, cx| {
            let (matched, total, truncated) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.matched = matched;
                this.total_lines = total;
                this.truncated = truncated;
                this.filtering = false;
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for LineFilterPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let bg = theme.sidebar;
        let border = theme.border;
        let fg = theme.foreground;
        let muted = theme.muted_foreground;
        let hover_bg = theme.list_hover;
        let active_bg = theme.secondary;
        let accent = theme.primary;
        let mono_font = theme.mono_font_family.clone();

        let case_sensitive = self.case_sensitive;
        let invert = self.invert;
        let has_results = !self.matched.is_empty();

        let status = if self.filtering {
            "Фильтрация...".to_string()
        } else if self.query_input.read(cx).value().is_empty() {
            String::new()
        } else if self.truncated {
            format!("{}+ из {} строк", self.matched.len(), self.total_lines)
        } else {
            format!("{} из {} строк", self.matched.len(), self.total_lines)
        };

        v_flex()
            .h(px(230.))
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
                            .id("filter-case")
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
                                cx.emit(LineFilterEvent::RequestContent);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("filter-invert")
                            .px_1p5()
                            .py(px(2.))
                            .rounded_sm()
                            .cursor_pointer()
                            .text_xs()
                            .text_color(if invert { accent } else { muted })
                            .when(invert, |el| el.bg(active_bg))
                            .hover(move |s| s.bg(hover_bg).text_color(fg))
                            .child("Исключить")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.invert = !this.invert;
                                cx.emit(LineFilterEvent::RequestContent);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(muted)
                            .child(SharedString::from(status)),
                    )
                    .when(has_results, |bar| {
                        bar.child(
                            div()
                                .id("filter-extract")
                                .px_2()
                                .py(px(2.))
                                .rounded_sm()
                                .cursor_pointer()
                                .text_xs()
                                .text_color(accent)
                                .hover(move |s| s.bg(hover_bg))
                                .child("В новую вкладку")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let text = this
                                        .matched
                                        .iter()
                                        .map(|l| l.text.as_str())
                                        .collect::<Vec<_>>()
                                        .join("\n");
                                    cx.emit(LineFilterEvent::ExtractToNewTab(text));
                                })),
                        )
                    })
                    .child(
                        Button::new("filter-close")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::X))
                            .tooltip("Закрыть фильтр (Esc)")
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(LineFilterEvent::Close);
                            })),
                    ),
            )
            .child(
                v_flex()
                    .id("filter-results-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .py_1()
                    .font_family(mono_font)
                    .children(self.matched.iter().enumerate().map(|(idx, item)| {
                        let line_num = item.line_num;
                        h_flex()
                            .id(("filter-row", idx))
                            .min_h(px(22.))
                            .px_3()
                            .gap_3()
                            .items_center()
                            .cursor_pointer()
                            .text_xs()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(LineFilterEvent::JumpToLine(line_num));
                            }))
                            .child(
                                div()
                                    .w(px(54.))
                                    .flex_shrink_0()
                                    .text_right()
                                    .text_color(accent)
                                    .child(SharedString::from((line_num + 1).to_string())),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(fg)
                                    .child(SharedString::from(item.text.clone())),
                            )
                    })),
            )
    }
}
