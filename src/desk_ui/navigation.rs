use super::*;
use std::sync::{Arc, LazyLock};

const RAIL: u32 = 0x292c32;
const RAIL_TEXT: u32 = 0xe8e9ec;
const RAIL_MUTED: u32 = 0xb2b6c1;
const RAIL_LINE: u32 = 0x43464c;
static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../../assets/brand/toolbar.png").to_vec(),
    ))
});

impl Desk {
    pub(super) fn show_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.navigate(page, cx);
        if page == Page::Search {
            window.focus(&self.field.read(cx).focus_handle(cx), cx);
        } else {
            window.focus(&self.focus, cx);
        }
    }

    pub(super) fn command_bar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let focused = self.field.read(cx).focus_handle(cx).is_focused(window);
        let mut arrows = div().flex().items_center();
        for (forward, id) in [(false, "previous"), (true, "next")] {
            let enabled = matches!(self.page, Page::Search | Page::History | Page::Saved)
                && !self.hits.is_empty()
                && if forward {
                    self.cursor + 1 < self.hits.len()
                } else {
                    self.cursor > 0
                };
            let color = if enabled { INK } else { 0xa7abb1 };
            arrows = arrows.child(
                div()
                    .id(id)
                    .rounded(px(3.))
                    .w(px(24.))
                    .h(px(25.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(enabled, |b| {
                        b.hover(|s| s.bg(rgb(0xdce0e5))).on_click(cx.listener(
                            move |desk, _, _, cx| {
                                desk.select(
                                    if forward {
                                        desk.cursor + 1
                                    } else {
                                        desk.cursor.saturating_sub(1)
                                    },
                                    cx,
                                )
                            },
                        ))
                    })
                    .child(if forward {
                        icon!("chevron-right", 14., color)
                    } else {
                        icon!("chevron-left", 14., color)
                    }),
            );
        }
        let search = div()
            .h(px(27.))
            .min_w_0()
            .max_w(px(405.))
            .flex_1()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .border_1()
            .rounded(px(4.))
            .border_color(rgb(if focused { 0x7a9fc2 } else { 0xb7bbc2 }))
            .bg(rgb(0xffffff))
            .child(icon!("search", 14., MUTED))
            .child(self.field.clone())
            .when(!self.field.read(cx).query().is_empty(), |b| {
                b.child(
                    div()
                        .id("clear-search")
                        .size(px(17.))
                        .rounded_sm()
                        .text_center()
                        .text_color(rgb(MUTED))
                        .hover(|s| s.bg(rgb(INDEX)))
                        .child("×")
                        .on_click(cx.listener(|desk, _, window, cx| {
                            desk.field
                                .update(cx, |f, cx| f.set_value(String::new(), cx));
                            desk.show_page(Page::Search, window, cx);
                        })),
                )
            });
        div()
            .h(px(43.))
            .px_2()
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .bg(rgb(0xedeef0))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(arrows)
            .child(div().h(px(18.)).w(px(1.)).bg(rgb(LINE)))
            .child(div().flex_1().min_w_0().flex().items_center().child(search))
            .child(
                button("clipboard-lookup")
                    .child(icon!("copy", 12., MUTED))
                    .child("Clipboard")
                    .on_click(cx.listener(|desk, _, window, cx| {
                        desk.open_request(quick_lookup::Request::Clipboard, window, cx)
                    })),
            )
    }

    pub(super) fn sidebar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let width = window.viewport_size().width;
        let sidebar = self
            .sidebar_width
            .unwrap_or(if width < px(790.) { px(177.) } else { px(216.) })
            .clamp(px(152.), (width - px(390.)).clamp(px(152.), px(310.)));
        let mut rail = div()
            .w(sidebar)
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(rgb(RAIL))
            .text_color(rgb(RAIL_TEXT))
            .child(
                div()
                    .h(px(43.))
                    .px_3()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_b_1()
                    .border_color(rgb(RAIL_LINE))
                    .child(img(LOGO.clone()).size(px(24.)))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(15.))
                            .child("Leafdict"),
                    ),
            );
        for (page, id, title) in [
            (Page::Search, "lookup", "Dictionary"),
            (Page::Saved, "words", "Word book"),
            (Page::Review, "review", "Flashcards"),
            (Page::History, "past", "History"),
            (Page::Dictionaries, "books", "Dictionaries"),
        ] {
            let active = self.page == page;
            let tint = if active { 0xffffff } else { RAIL_MUTED };
            let glyph = match page {
                Page::Search => icon!("book-a", 15., tint),
                Page::Saved => icon!("notebook-pen", 15., tint),
                Page::Review => icon!("layers", 15., tint),
                Page::History => icon!("clock", 15., tint),
                Page::Dictionaries => icon!("book-open", 15., tint),
            };
            rail = rail.child(
                div()
                    .id(id)
                    .mx(px(6.))
                    .when(page == Page::Search, |row| row.mt(px(6.)))
                    .px_2()
                    .h(px(27.))
                    .rounded(px(3.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(active, |row| {
                        row.bg(rgb(0x474c55)).font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!active, |row| row.hover(|s| s.bg(rgb(0x363a41))))
                    .child(glyph)
                    .child(title)
                    .on_click(
                        cx.listener(move |desk, _, window, cx| desk.show_page(page, window, cx)),
                    ),
            );
        }
        if matches!(self.page, Page::Search | Page::Saved | Page::History) {
            rail = rail.child(self.index(cx));
        }
        rail
    }

    fn index(&self, cx: &mut Context<Self>) -> Div {
        let title = match self.page {
            Page::History => "Recent lookups",
            Page::Saved => "Saved words",
            _ if self.field.read(cx).query().is_empty() => "Word index",
            _ => "Matches",
        };
        let mut list = div()
            .id("matches")
            .track_scroll(&self.list_scroll)
            .overflow_y_scroll()
            .flex_1()
            .min_h_0();
        for (position, &id) in self.hits.iter().enumerate() {
            let entry = &self.lex.0[id];
            let selected = self.cursor == position;
            let mut group = div().child(
                div()
                    .id(("match", position))
                    .h(px(25.))
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(selected, |row| row.bg(rgb(0x3c5b7c)))
                    .when(!selected, |row| row.hover(|s| s.bg(rgb(0x35393f))))
                    .child(div().truncate().min_w_0().child(entry.headword.clone()))
                    .child(
                        div()
                            .text_size(px(11.))
                            .truncate()
                            .min_w_0()
                            .text_color(rgb(if selected { 0xd7e6f3 } else { RAIL_MUTED }))
                            .child(entry.pronunciation()),
                    )
                    .on_click(cx.listener(move |desk, _, _, cx| desk.select(position, cx))),
            );
            if selected {
                let has_forms =
                    entry.source == lexicon::Source::Cedict || entry.forms().next().is_some();
                for (section, caption) in SECTIONS.iter().enumerate() {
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
                            .h(px(21.))
                            .pl(px(23.))
                            .pr_2()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_size(px(11.))
                            .text_color(rgb(RAIL_MUTED))
                            .hover(|s| s.bg(rgb(0x35393f)))
                            .child(icon!("chevron-right", 9., RAIL_MUTED))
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
        div()
            .mt_2()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .border_t_1()
            .border_color(rgb(RAIL_LINE))
            .child(
                div()
                    .px_3()
                    .h(px(29.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.))
                    .text_color(rgb(RAIL_MUTED))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(self.hits.len().to_string()),
            )
            .child(list)
            .when(self.page == Page::Saved && !self.hits.is_empty(), |rail| {
                rail.child(
                    div()
                        .px_2()
                        .py_1()
                        .border_t_1()
                        .border_color(rgb(RAIL_LINE))
                        .child(
                            div()
                                .id("export-words")
                                .px_1()
                                .text_size(px(12.))
                                .child("Copy word book as TSV")
                                .hover(|s| s.text_color(rgb(0xffffff)))
                                .on_click(cx.listener(|desk, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        import::export(desk.hits.iter().map(|&id| &desk.lex.0[id])),
                                    ));
                                    desk.notice = Some("Word book copied as TSV".into());
                                    cx.notify();
                                })),
                        ),
                )
            })
    }
}
