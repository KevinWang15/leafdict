use super::*;
use std::sync::{Arc, LazyLock};

static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../../assets/brand/toolbar.png").to_vec(),
    ))
});

impl Desk {
    pub(super) fn toolbar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let compact = window.viewport_size().width < px(790.);
        let focused = self.field.read(cx).focus_handle(cx).is_focused(window);
        let empty = self.field.read(cx).query().is_empty();
        let mut modes = div().flex().items_center().gap(px(2.)).flex_none();
        for (page, id, title) in [
            (
                Page::Search,
                "lookup",
                if compact { "Lookup" } else { "Dictionary" },
            ),
            (
                Page::Saved,
                "words",
                if compact { "Saved" } else { "Word book" },
            ),
            (
                Page::Review,
                "study",
                if compact { "Review" } else { "Flashcards" },
            ),
            (Page::History, "past", "History"),
            (Page::Dictionaries, "catalog", "Books"),
        ] {
            let active = self.page == page;
            let tint = if active { 0x205c60 } else { MUTED };
            let glyph = match page {
                Page::Search => icon!("book-a", 18., tint),
                Page::Saved => icon!("notebook-pen", 18., tint),
                Page::Review => icon!("layers", 18., tint),
                Page::History => icon!("clock", 18., tint),
                Page::Dictionaries => icon!("book-open", 18., tint),
            };
            modes = modes.child(
                div()
                    .id(id)
                    .w(px(if compact { 56. } else { 70. }))
                    .h(px(48.))
                    .rounded(px(7.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .items_center()
                    .justify_center()
                    .text_color(rgb(tint))
                    .when(active, |tab| {
                        tab.bg(rgb(0xe0eeea)).font_weight(FontWeight::SEMIBOLD)
                    })
                    .cursor_pointer()
                    .hover(|tab| tab.bg(rgb(0xe8f0ee)))
                    .child(glyph)
                    .child(div().text_size(px(11.)).child(title))
                    .on_click(cx.listener(move |desk, _, window, cx| {
                        desk.navigate(page, cx);
                        if page == Page::Search {
                            window.focus(&desk.field.read(cx).focus_handle(cx), cx);
                        } else {
                            window.focus(&desk.focus, cx);
                        }
                    })),
            );
        }
        let search = div()
            .h(px(35.))
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_2()
            .px_2()
            .rounded(px(7.))
            .border_1()
            .border_color(rgb(if focused { 0x588d8e } else { 0xc3d0d0 }))
            .bg(rgb(0xffffff))
            .child(icon!("search", 16., BLUE))
            .child(self.field.clone())
            .when(!empty, |bar| {
                bar.child(
                    div()
                        .id("clear-search")
                        .flex_none()
                        .cursor_pointer()
                        .w(px(20.))
                        .text_center()
                        .rounded_sm()
                        .text_color(rgb(MUTED))
                        .hover(|s| s.bg(rgb(0xe3eeeb)))
                        .child("×")
                        .on_click(cx.listener(|desk, _, window, cx| {
                            desk.field
                                .update(cx, |field, cx| field.set_value(String::new(), cx));
                            desk.navigate(Page::Search, cx);
                            window.focus(&desk.field.read(cx).focus_handle(cx), cx);
                        })),
                )
            })
            .when(empty && !compact, |bar| {
                bar.child(
                    div()
                        .flex_none()
                        .rounded_sm()
                        .px_1()
                        .text_size(px(10.))
                        .text_color(rgb(MUTED))
                        .bg(rgb(INDEX))
                        .child(if cfg!(target_os = "macos") {
                            "⌘ K"
                        } else {
                            "Ctrl K"
                        }),
                )
            });
        div()
            .flex()
            .h(px(64.))
            .flex_none()
            .items_center()
            .gap_3()
            .px_3()
            .bg(rgb(0xfafbf9))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_none()
                    .child(img(LOGO.clone()).size(px(38.)))
                    .when(!compact, |brand| {
                        brand.child(
                            div()
                                .child(
                                    div()
                                        .text_size(px(19.))
                                        .line_height(px(23.))
                                        .font_weight(FontWeight::BOLD)
                                        .child("Leafdict"),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .text_color(rgb(MUTED))
                                        .child("Offline dictionary"),
                                ),
                        )
                    }),
            )
            .when(self.page != Page::Review, |bar| bar.child(search))
            .when(self.page == Page::Review, |bar| bar.child(div().flex_1()))
            .child(modes)
    }

    pub(super) fn index(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let title = match self.page {
            Page::Saved => "Word book",
            Page::History => "Recent lookups",
            _ if self.field.read(cx).query().is_empty() => "Browse words",
            _ => "Search results",
        };
        let mut list = div()
            .id("matches")
            .track_scroll(&self.list_scroll)
            .overflow_y_scroll()
            .flex_1()
            .min_h_0();
        for (position, &id) in self.hits.iter().enumerate() {
            let entry = &self.lex.0[id];
            let selected = position == self.cursor;
            let first = entry.definitions().next().unwrap_or("");
            let preview = if let Some(word) = first.strip_prefix("@@@LINK=") {
                format!("See {}", word.chars().take(80).collect::<String>())
            } else {
                first.chars().take(80).collect()
            };
            let mut group = div().child(
                div()
                    .id(("match", position))
                    .mx_1()
                    .mt(px(2.))
                    .px_2()
                    .py_1()
                    .rounded(px(5.))
                    .border_l_2()
                    .border_color(if selected { rgb(0x468579) } else { rgba(0) })
                    .when(selected, |row| row.bg(rgb(0xdeebe6)))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(0xe5edeb)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(entry.headword.clone()),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(11.))
                                    .text_color(rgb(MUTED))
                                    .child(entry.pronunciation()),
                            ),
                    )
                    .when(!preview.is_empty(), |row| {
                        row.child(
                            div()
                                .truncate()
                                .text_size(px(11.))
                                .line_height(px(15.))
                                .text_color(rgb(MUTED))
                                .child(preview),
                        )
                    })
                    .on_click(cx.listener(move |desk, _, _, cx| desk.select(position, cx))),
            );
            if selected {
                for (section, caption) in SECTIONS.iter().enumerate() {
                    let has_forms =
                        entry.source == lexicon::Source::Cedict || entry.forms().next().is_some();
                    if section == 1 && !has_forms || section == 2 && examples(entry).is_empty() {
                        continue;
                    }
                    let caption = if section == 0 {
                        entry.source.title()
                    } else {
                        caption
                    };
                    let target = if section == 2 && !has_forms {
                        2
                    } else {
                        section + 1
                    };
                    group = group.child(
                        div()
                            .id(("jump", section))
                            .pl(px(19.))
                            .h(px(20.))
                            .flex()
                            .items_center()
                            .gap_1()
                            .cursor_pointer()
                            .text_size(px(11.))
                            .text_color(rgb(BLUE))
                            .hover(|s| s.bg(rgb(0xe5edeb)))
                            .child(icon!("chevron-right", 10., MUTED))
                            .child(div().truncate().child(caption.to_owned()))
                            .on_click(cx.listener(move |desk, _, _, cx| {
                                desk.expanded[section] = true;
                                desk.article_scroll.scroll_to_top_of_item(target);
                                cx.notify();
                            })),
                    );
                }
            }
            list = list.child(group);
        }
        let mut controls = div().flex().items_center().gap_1();
        for (forward, id) in [(false, "previous"), (true, "next")] {
            let enabled = !self.hits.is_empty()
                && if forward {
                    self.cursor + 1 < self.hits.len()
                } else {
                    self.cursor > 0
                };
            controls = controls.child(
                div()
                    .id(id)
                    .size(px(22.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_sm()
                    .when(enabled, |b| {
                        b.cursor_pointer()
                            .hover(|s| s.bg(rgb(0xdce9e4)))
                            .on_click(cx.listener(move |desk, _, _, cx| {
                                desk.select(
                                    if forward {
                                        desk.cursor + 1
                                    } else {
                                        desk.cursor.saturating_sub(1)
                                    },
                                    cx,
                                )
                            }))
                    })
                    .child(if forward {
                        icon!("chevron-right", 13., if enabled { INK } else { 0xb8c4c5 })
                    } else {
                        icon!("chevron-left", 13., if enabled { INK } else { 0xb8c4c5 })
                    }),
            );
        }
        div()
            .w(px(if compact { 182. } else { 224. }))
            .flex_none()
            .flex()
            .flex_col()
            .bg(rgb(INDEX))
            .border_r_1()
            .border_color(rgb(LINE))
            .child(
                div()
                    .h(px(36.))
                    .flex_none()
                    .px_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .px_1()
                                    .rounded_sm()
                                    .bg(rgb(0xe3ebe8))
                                    .text_size(px(11.))
                                    .child(self.hits.len().to_string()),
                            ),
                    )
                    .child(controls),
            )
            .child(list)
            .when(self.page == Page::Saved && !self.hits.is_empty(), |index| {
                index.child(
                    div().p_2().border_t_1().border_color(rgb(LINE)).child(
                        button("export-words")
                            .child("Copy TSV")
                            .on_click(cx.listener(|desk, _, _, cx| {
                                let text =
                                    import::export(desk.hits.iter().map(|&id| &desk.lex.0[id]));
                                cx.write_to_clipboard(ClipboardItem::new_string(text));
                                desk.notice = Some(format!(
                                    "Copied {} saved entries without private notes",
                                    desk.hits.len()
                                ));
                                cx.notify();
                            })),
                    ),
                )
            })
    }
}
