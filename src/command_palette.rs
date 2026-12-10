use gpui::{
    AppContext as _, Context, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Render, StatefulInteractiveElement, Styled, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit_assets::IconName;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteCommand {
    FormatJson,
    MinifyJson,
    FormatXml,
    SortLinesAsc,
    SortLinesDesc,
    DedupLines,
    RemoveEmptyLines,
    TrimTrailingSpaces,
    ToUppercase,
    ToLowercase,
    Base64Encode,
    Base64Decode,
    UrlEncode,
    UrlDecode,
    ToggleLineFilter,
    ToggleLiveTail,
    ToggleMarkdownPreview,
    ToggleDiffView,
    ToggleAlwaysOnTop,
    ToggleBookmark,
    NextBookmark,
    PrevBookmark,
    ToggleSplit,
    ToggleSidebar,
    ToggleWordWrap,
    ToggleShowWhitespaces,
    ToggleTheme,
    ToggleGlobalSearch,
    SetDefaultApp,
    UiZoomIn,
    UiZoomOut,
    UiZoomReset,
    TextZoomIn,
    TextZoomOut,
    TextZoomReset,
}

#[derive(Debug, Clone)]
pub struct PaletteEntry {
    pub command: PaletteCommand,
    pub title: &'static str,
    pub shortcut: &'static str,
    pub keywords: &'static str,
}

pub const COMMANDS: &[PaletteEntry] = &[
    PaletteEntry {
        command: PaletteCommand::FormatJson,
        title: "Форматировать JSON",
        shortcut: "",
        keywords: "json pretty format beautify",
    },
    PaletteEntry {
        command: PaletteCommand::MinifyJson,
        title: "Сжать JSON (в одну строку)",
        shortcut: "",
        keywords: "json minify compact",
    },
    PaletteEntry {
        command: PaletteCommand::FormatXml,
        title: "Форматировать XML",
        shortcut: "",
        keywords: "xml format pretty indent",
    },
    PaletteEntry {
        command: PaletteCommand::SortLinesAsc,
        title: "Сортировать строки (А → Я)",
        shortcut: "",
        keywords: "sort lines asc алфавит",
    },
    PaletteEntry {
        command: PaletteCommand::SortLinesDesc,
        title: "Сортировать строки (Я → А)",
        shortcut: "",
        keywords: "sort lines desc",
    },
    PaletteEntry {
        command: PaletteCommand::DedupLines,
        title: "Удалить дубликаты строк",
        shortcut: "",
        keywords: "unique dedup duplicate повторы",
    },
    PaletteEntry {
        command: PaletteCommand::RemoveEmptyLines,
        title: "Удалить пустые строки",
        shortcut: "",
        keywords: "empty blank lines remove",
    },
    PaletteEntry {
        command: PaletteCommand::TrimTrailingSpaces,
        title: "Убрать пробелы в конце строк",
        shortcut: "",
        keywords: "trim whitespace trailing spaces",
    },
    PaletteEntry {
        command: PaletteCommand::ToUppercase,
        title: "Перевести текст в ВЕРХНИЙ РЕГИСТР",
        shortcut: "",
        keywords: "uppercase caps регистр",
    },
    PaletteEntry {
        command: PaletteCommand::ToLowercase,
        title: "Перевести текст в нижний регистр",
        shortcut: "",
        keywords: "lowercase регистр",
    },
    PaletteEntry {
        command: PaletteCommand::Base64Encode,
        title: "Кодировать в Base64",
        shortcut: "",
        keywords: "base64 encode",
    },
    PaletteEntry {
        command: PaletteCommand::Base64Decode,
        title: "Декодировать из Base64",
        shortcut: "",
        keywords: "base64 decode",
    },
    PaletteEntry {
        command: PaletteCommand::UrlEncode,
        title: "URL-кодирование (percent-encode)",
        shortcut: "",
        keywords: "url encode uri",
    },
    PaletteEntry {
        command: PaletteCommand::UrlDecode,
        title: "URL-декодирование",
        shortcut: "",
        keywords: "url decode uri",
    },
    PaletteEntry {
        command: PaletteCommand::ToggleLineFilter,
        title: "Фильтр строк для логов",
        shortcut: "Ctrl+Shift+L",
        keywords: "filter log grep lines",
    },
    PaletteEntry {
        command: PaletteCommand::ToggleLiveTail,
        title: "Автообновление файла (Live Tail)",
        shortcut: "",
        keywords: "tail watch live auto reload log",
    },
    PaletteEntry {
        command: PaletteCommand::ToggleMarkdownPreview,
        title: "Предпросмотр Markdown (.md / .markdown)",
        shortcut: "Ctrl+Shift+V",
        keywords: "markdown md preview",
    },
    PaletteEntry {
        command: PaletteCommand::ToggleDiffView,
        title: "Сравнить два файла (Diff View)",
        shortcut: "Ctrl+Shift+D",
        keywords: "diff compare сравнить",
    },
    PaletteEntry {
        command: PaletteCommand::ToggleAlwaysOnTop,
        title: "Поверх всех окон (Always on Top)",
        shortcut: "Ctrl+Shift+T",
        keywords: "pin top always on top поверх",
    },
    PaletteEntry {
        command: PaletteCommand::ToggleBookmark,
        title: "Поставить / снять закладку на строке",
        shortcut: "Ctrl+F2",
        keywords: "bookmark закладка",
    },
    PaletteEntry {
        command: PaletteCommand::NextBookmark,
        title: "Следующая закладка",
        shortcut: "F2",
        keywords: "bookmark next закладка",
    },
    PaletteEntry {
        command: PaletteCommand::PrevBookmark,
        title: "Предыдущая закладка",
        shortcut: "Shift+F2",
        keywords: "bookmark prev закладка",
    },
    PaletteEntry {
        command: PaletteCommand::ToggleGlobalSearch,
        title: "Поиск по всем открытым файлам",
        shortcut: "Ctrl+Shift+F",
        keywords: "search all tabs find",
    },
    PaletteEntry {
        command: PaletteCommand::ToggleSplit,
        title: "Разделить экран (Split-view)",
        shortcut: "Ctrl+\\",
        keywords: "split view",
    },
    PaletteEntry {
        command: PaletteCommand::ToggleSidebar,
        title: "Показать / скрыть дерево файлов",
        shortcut: "Ctrl+B",
        keywords: "sidebar tree files",
    },
    PaletteEntry {
        command: PaletteCommand::ToggleWordWrap,
        title: "Переключить перенос строк",
        shortcut: "Alt+Z",
        keywords: "wrap word перенос",
    },
    PaletteEntry {
        command: PaletteCommand::ToggleShowWhitespaces,
        title: "Показать / скрыть невидимые символы (¶)",
        shortcut: "Alt+W",
        keywords: "whitespace invisible hidden symbols пробелы табы скрытые символы",
    },
    PaletteEntry {
        command: PaletteCommand::ToggleTheme,
        title: "Переключить светлую / тёмную тему",
        shortcut: "",
        keywords: "theme dark light тема",
    },
    PaletteEntry {
        command: PaletteCommand::SetDefaultApp,
        title: "Сделать Vellum блокнотом по умолчанию в Windows",
        shortcut: "",
        keywords: "default app windows ассоциации",
    },
    PaletteEntry {
        command: PaletteCommand::UiZoomIn,
        title: "Увеличить масштаб интерфейса",
        shortcut: "Ctrl+Alt+=",
        keywords: "ui scale zoom интерфейс масштаб увеличить",
    },
    PaletteEntry {
        command: PaletteCommand::UiZoomOut,
        title: "Уменьшить масштаб интерфейса",
        shortcut: "Ctrl+Alt+-",
        keywords: "ui scale zoom интерфейс масштаб уменьшить",
    },
    PaletteEntry {
        command: PaletteCommand::UiZoomReset,
        title: "Сбросить масштаб интерфейса (100%)",
        shortcut: "Ctrl+Alt+0",
        keywords: "ui scale reset интерфейс масштаб сброс",
    },
    PaletteEntry {
        command: PaletteCommand::TextZoomIn,
        title: "Увеличить масштаб текста",
        shortcut: "Ctrl+=",
        keywords: "text font zoom текст шрифт масштаб увеличить",
    },
    PaletteEntry {
        command: PaletteCommand::TextZoomOut,
        title: "Уменьшить масштаб текста",
        shortcut: "Ctrl+-",
        keywords: "text font zoom текст шрифт масштаб уменьшить",
    },
    PaletteEntry {
        command: PaletteCommand::TextZoomReset,
        title: "Сбросить масштаб текста (100%)",
        shortcut: "Ctrl+0",
        keywords: "text font reset текст шрифт масштаб сброс",
    },
];

pub enum CommandPaletteEvent {
    RunCommand(PaletteCommand),
    GoToLine(u32),
}

pub struct CommandPalette {
    input: Entity<InputState>,
    selected_idx: usize,
    _sub: Subscription,
}

impl gpui::EventEmitter<CommandPaletteEvent> for CommandPalette {}

impl CommandPalette {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Введите команду или :номер_строки (например :150)...")
        });

        let _sub = cx.subscribe_in(&input, window, |this, _, event, _, cx| {
            match event {
                InputEvent::Change => {
                    this.selected_idx = 0;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.execute_selected(cx);
                }
                _ => {}
            }
        });

        Self {
            input,
            selected_idx: 0,
            _sub,
        }
    }

    pub fn open_with_prefix(&mut self, prefix: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.selected_idx = 0;
        let text = prefix.to_string();
        self.input.update(cx, |input, cx| {
            input.set_value(text, window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    fn parse_goto_line(&self, query: &str) -> Option<u32> {
        let trimmed = query.trim();
        let num_str = trimmed.strip_prefix(':')?;
        let n: u32 = num_str.trim().parse().ok()?;
        Some(n.saturating_sub(1))
    }

    fn filtered_commands(&self, query: &str) -> Vec<&'static PaletteEntry> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return COMMANDS.iter().collect();
        }
        COMMANDS
            .iter()
            .filter(|c| {
                c.title.to_lowercase().contains(&q) || c.keywords.to_lowercase().contains(&q)
            })
            .collect()
    }

    fn execute_selected(&self, cx: &mut Context<Self>) {
        let query = self.input.read(cx).value().to_string();
        if let Some(line) = self.parse_goto_line(&query) {
            cx.emit(CommandPaletteEvent::GoToLine(line));
            return;
        }
        let items = self.filtered_commands(&query);
        if let Some(entry) = items.get(self.selected_idx).or_else(|| items.first()) {
            cx.emit(CommandPaletteEvent::RunCommand(entry.command));
        }
    }
}

impl Render for CommandPalette {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let bg = theme.popover;
        let border = theme.border;
        let fg = theme.foreground;
        let muted = theme.muted_foreground;
        let hover_bg = theme.list_hover;
        let active_bg = theme.list_active;
        let accent = theme.primary;

        let query = self.input.read(cx).value().to_string();
        let goto_line = self.parse_goto_line(&query);
        let filtered = if goto_line.is_some() {
            Vec::new()
        } else {
            self.filtered_commands(&query)
        };

        v_flex()
            .id("command-palette-overlay")
            .occlude()
            .absolute()
            .top(px(44.))
            .left_1_2()
            .ml(px(-260.))
            .w(px(520.))
            .max_h(px(400.))
            .bg(bg)
            .border_1()
            .border_color(border)
            .rounded_lg()
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .child(
                h_flex()
                    .p_2()
                    .gap_2()
                    .items_center()
                    .border_b_1()
                    .border_color(border)
                    .child(Icon::new(IconName::Terminal).xsmall().text_color(muted))
                    .child(div().flex_1().child(Input::new(&self.input).small())),
            )
            .child(
                v_flex()
                    .id("palette-items-scroll")
                    .flex_1()
                    .max_h(px(330.))
                    .overflow_y_scroll()
                    .py_1()
                    .when_some(goto_line, |col, line_idx| {
                        col.child(
                            h_flex()
                                .id("palette-goto-item")
                                .h(px(32.))
                                .px_3()
                                .items_center()
                                .justify_between()
                                .bg(active_bg)
                                .cursor_pointer()
                                .text_xs()
                                .text_color(fg)
                                .child(format!("Перейти к строке {}", line_idx + 1))
                                .child(div().text_color(accent).child("Enter"))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |_, _, _, cx| {
                                        cx.stop_propagation();
                                        cx.emit(CommandPaletteEvent::GoToLine(line_idx));
                                    }),
                                ),
                        )
                    })
                    .when(goto_line.is_none() && filtered.is_empty(), |col| {
                        col.child(
                            div()
                                .px_3()
                                .py_4()
                                .text_xs()
                                .text_color(muted)
                                .child("Команды не найдены"),
                        )
                    })
                    .when(goto_line.is_none(), |col| {
                        col.children(filtered.into_iter().enumerate().map(|(idx, entry)| {
                            let is_sel = idx == self.selected_idx;
                            let cmd = entry.command;
                            h_flex()
                                .id(("palette-cmd", idx))
                                .h(px(30.))
                                .px_3()
                                .items_center()
                                .justify_between()
                                .cursor_pointer()
                                .text_xs()
                                .text_color(fg)
                                .when(is_sel, |el| el.bg(active_bg))
                                .hover(move |s| s.bg(hover_bg))
                                .child(entry.title)
                                .when(!entry.shortcut.is_empty(), |row| {
                                    row.child(div().text_color(muted).child(entry.shortcut))
                                })
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |_, _, _, cx| {
                                        cx.stop_propagation();
                                        cx.emit(CommandPaletteEvent::RunCommand(cmd));
                                    }),
                                )
                        }))
                    }),
            )
    }
}
