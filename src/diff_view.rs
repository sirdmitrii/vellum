use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px, rgba,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit_assets::IconName;
use similar::{ChangeTag, TextDiff};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    Equal,
    Insert,
    Delete,
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub kind: DiffKind,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub text: String,
}

pub enum DiffViewEvent {
    Close,
}

pub struct DiffView {
    left_title: String,
    right_title: String,
    lines: Vec<DiffLine>,
    added: usize,
    removed: usize,
    truncated: bool,
}

impl gpui::EventEmitter<DiffViewEvent> for DiffView {}

const MAX_DIFF_LINES: usize = 8000;

impl DiffView {
    pub fn new(
        left_title: String,
        left_text: &str,
        right_title: String,
        right_text: &str,
    ) -> Self {
        let diff = TextDiff::from_lines(left_text, right_text);
        let mut lines = Vec::new();
        let mut added = 0usize;
        let mut removed = 0usize;
        let mut truncated = false;

        for change in diff.iter_all_changes() {
            let kind = match change.tag() {
                ChangeTag::Equal => DiffKind::Equal,
                ChangeTag::Insert => {
                    added += 1;
                    DiffKind::Insert
                }
                ChangeTag::Delete => {
                    removed += 1;
                    DiffKind::Delete
                }
            };
            if lines.len() < MAX_DIFF_LINES {
                let text = change
                    .value()
                    .trim_end_matches(&['\r', '\n'][..])
                    .to_string();
                lines.push(DiffLine {
                    kind,
                    old_line: change.old_index().map(|i| i + 1),
                    new_line: change.new_index().map(|i| i + 1),
                    text,
                });
            } else {
                truncated = true;
            }
        }

        Self {
            left_title,
            right_title,
            lines,
            added,
            removed,
            truncated,
        }
    }
}

impl Render for DiffView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let bg = theme.background;
        let header_bg = theme.title_bar;
        let border = theme.border;
        let fg = theme.foreground;
        let muted = theme.muted_foreground;
        let mono_font = theme.mono_font_family.clone();

        let add_bg = rgba(0x22c55e24);
        let del_bg = rgba(0xef444424);
        let add_fg = rgba(0x22c55eff);
        let del_fg = rgba(0xef4444ff);

        let stats = if self.truncated {
            format!("+{} / -{} (показаны первые {} строк)", self.added, self.removed, MAX_DIFF_LINES)
        } else if self.added == 0 && self.removed == 0 {
            "Файлы идентичны".to_string()
        } else {
            format!("+{} / -{}", self.added, self.removed)
        };

        v_flex()
            .size_full()
            .bg(bg)
            .child(
                h_flex()
                    .h(px(30.))
                    .px_3()
                    .items_center()
                    .justify_between()
                    .bg(header_bg)
                    .border_b_1()
                    .border_color(border)
                    .text_xs()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_color(fg).child(SharedString::from(format!(
                                "Сравнение: {} ↔ {}",
                                self.left_title, self.right_title
                            ))))
                            .child(div().text_color(muted).child(SharedString::from(stats))),
                    )
                    .child(
                        Button::new("diff-close")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::X))
                            .tooltip("Закрыть сравнение (Esc)")
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(DiffViewEvent::Close);
                            })),
                    ),
            )
            .child(
                v_flex()
                    .id("diff-lines-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .font_family(mono_font)
                    .text_xs()
                    .children(self.lines.iter().enumerate().map(|(idx, line)| {
                        let (row_bg, sign, sign_color) = match line.kind {
                            DiffKind::Equal => (bg, " ", muted),
                            DiffKind::Insert => (add_bg.into(), "+", add_fg.into()),
                            DiffKind::Delete => (del_bg.into(), "-", del_fg.into()),
                        };
                        let old_str = line
                            .old_line
                            .map(|n| n.to_string())
                            .unwrap_or_default();
                        let new_str = line
                            .new_line
                            .map(|n| n.to_string())
                            .unwrap_or_default();

                        h_flex()
                            .id(("diff-row", idx))
                            .w_full()
                            .min_h(px(20.))
                            .px_2()
                            .gap_2()
                            .bg(row_bg)
                            .items_center()
                            .child(
                                div()
                                    .w(px(40.))
                                    .flex_shrink_0()
                                    .text_right()
                                    .text_color(muted)
                                    .child(SharedString::from(old_str)),
                            )
                            .child(
                                div()
                                    .w(px(40.))
                                    .flex_shrink_0()
                                    .text_right()
                                    .text_color(muted)
                                    .child(SharedString::from(new_str)),
                            )
                            .child(
                                div()
                                    .w(px(12.))
                                    .flex_shrink_0()
                                    .text_color(sign_color)
                                    .child(sign),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(fg)
                                    .child(SharedString::from(line.text.clone())),
                            )
                    })),
            )
    }
}
