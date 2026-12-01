use super::*;
use std::sync::{Arc, LazyLock};

const RAIL_TEXT: u32 = 0xf6f6f6;
const RAIL_MUTED: u32 = 0xd9d9d9;
const RAIL_LINE: u32 = 0x4c4c4c;
pub(super) static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../../assets/brand/toolbar.png").to_vec(),
    ))
});

impl Desk {
    pub(super) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_page(Page::Search, window, cx);
        self.field.update(cx, |field, cx| field.select_contents(cx));
    }
    pub(crate) fn show_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if page != self.page {
            if self.page == Page::Search {
                self.last_lookup = self
                    .hits
                    .get(self.cursor)
                    .map(|id| self.lex.0[*id].key.clone());
            }
            self.navigate(page, cx);
            if page == Page::Search
                && let Some(id) = self.last_lookup.as_ref().and_then(|key| self.ids.get(key))
                && let Some(index) = self.hits.iter().position(|hit| hit == id)
            {
                self.cursor = index;
                self.list_scroll.scroll_to_item(index);
            }
        } else {
            self.finish_note(cx);
        }
        if page == Page::Search {
            window.focus(&self.field.read(cx).focus_handle(cx), cx);
        } else {
            window.focus(&self.focus, cx);
        }
    }

    fn result_steps(&self, cx: &mut Context<Self>) -> Div {
        let mut arrows = div().flex().items_center();
        for (forward, id) in [(false, "previous"), (true, "next")] {
            let enabled = if forward {
                self.cursor + 1 < self.hits.len()
            } else {
                self.cursor > 0
            };
            let color = if enabled { RAIL_TEXT } else { 0x909090 };
            arrows = arrows.child(
                div()
                    .id(id)
                    .rounded(px(3.))
                    .w(px(24.))
                    .h(px(25.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .help(
                        if forward {
                            "Next result"
                        } else {
                            "Previous result"
                        },
                        if enabled {
                            "Open the adjacent entry in this list."
                        } else {
                            "No more entries in this direction."
                        },
                        Some(if forward { "↓" } else { "↑" }),
                    )
                    .when(enabled, |b| {
                        b.hover(|s| s.bg(rgba(0xffffff26))).on_click(cx.listener(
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
                        icon!("chevron-down", 14., color)
                    } else {
                        icon!("chevron-up", 14., color)
                    }),
            );
        }
        arrows
    }

    pub(super) fn command_bar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let focused = self.field.read(cx).focus_handle(cx).is_focused(window);
        let can_clear = self.page == Page::Search && !self.field.read(cx).query().is_empty();
        let search = div()
            .id("dictionary-search")
            .h(px(29.))
            .min_w_0()
            .w(px(405.))
            .flex_initial()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .when(can_clear, |field| field.pr(px(3.)))
            .border_1()
            .rounded(px(6.))
            .border_color(rgb(if focused { 0x666666 } else { 0xb8b8b8 }))
            .bg(rgb(0xffffff))
            .child(icon!("search", 14., MUTED))
            .when(self.page == Page::Search, |field| {
                field.child(self.field.clone())
            })
            .when(self.page != Page::Search, |field| {
                field
                    .role(Role::Button)
                    .aria_label("Search dictionary")
                    .cursor(CursorStyle::IBeam)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(rgb(MUTED))
                            .child("Search dictionary…"),
                    )
                    .child(div().text_xs().text_color(rgb(MUTED)).child(
                        if cfg!(target_os = "macos") {
                            "⌘K"
                        } else {
                            "Ctrl K"
                        },
                    ))
                    .on_click(cx.listener(|desk, _, window, cx| desk.focus_search(window, cx)))
            })
            .when(can_clear, |b| {
                b.child(
                    div()
                        .id("clear-search")
                        .help(
                            "Clear search",
                            "Clear the search field and return to the word index.",
                            None,
                        )
                        .size(px(23.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(INDEX)))
                        .child(icon!("window-close", 12., MUTED))
                        .on_click(cx.listener(|desk, _, window, cx| {
                            desk.field
                                .update(cx, |f, cx| f.set_value(String::new(), cx));
                            desk.navigate(Page::Search, cx);
                            window.focus(&desk.field.read(cx).focus_handle(cx), cx);
                        })),
                )
            });
        div()
            .h_full()
            .px_2()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .child(search)
            .child(chrome::drag_area(window, cx).flex_1().min_w(px(4.)))
    }

    pub(super) fn sidebar_width(&self, window: &Window) -> Pixels {
        let width = window.viewport_size().width;
        self.sidebar_width
            .unwrap_or(if width < px(790.) { px(177.) } else { px(216.) })
            .clamp(px(152.), (width - px(390.)).clamp(px(152.), px(310.)))
    }

    pub(super) fn sidebar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let mut rail = div()
            .w(self.sidebar_width(window))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(chrome::Material::Sidebar.fill(window))
            .text_color(rgb(RAIL_TEXT));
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
                Page::Settings => unreachable!(),
            };
            rail = rail.child(
                div()
                    .id(id)
                    .mx(px(6.))
                    .when(page == Page::Search, |row| row.mt(px(6.)))
                    .px_2()
                    .h(px(29.))
                    .rounded(px(5.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(active, |row| {
                        row.bg(rgba(0xffffff28)).font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!active, |row| row.hover(|s| s.bg(rgba(0xffffff14))))
                    .child(glyph)
                    .child(title)
                    .on_click(
                        cx.listener(move |desk, _, window, cx| desk.show_page(page, window, cx)),
                    ),
            );
        }
        if matches!(self.page, Page::Search | Page::Saved | Page::History) {
            rail = rail.child(self.index(cx));
        } else {
            rail = rail.child(div().flex_1());
        }
        rail.child(
            div().border_t_1().border_color(rgb(RAIL_LINE)).p_1().child(
                div()
                    .id("settings")
                    .role(Role::Button)
                    .aria_label("Settings")
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .h(px(30.))
                    .rounded(px(5.))
                    .when(self.page == Page::Settings, |row| row.bg(rgba(0xffffff28)))
                    .hover(|s| s.bg(rgba(0xffffff20)))
                    .child(icon!("sliders", 15., RAIL_TEXT))
                    .child("Settings")
                    .on_click(cx.listener(|desk, _, window, cx| {
                        desk.show_page(Page::Settings, window, cx)
                    })),
            ),
        )
    }

    fn index(&self, cx: &mut Context<Self>) -> Div {
        let title = match self.page {
            Page::History => "Recent lookups",
            Page::Saved => "Saved words",
            _ if self.field.read(cx).query().is_empty() => "Word index",
            _ if self.hits.len() == 64 => "Top matches",
            _ => "Matches",
        };
        let previews = self.page == Page::Search
            && self.hits.len() > 1
            && !self.field.read(cx).query().trim().is_empty();
        let mut list = div()
            .id("matches")
            .track_scroll(&self.list_scroll)
            .overflow_y_scroll()
            .scrollbar_color(rgb(RAIL_MUTED))
            .flex_1()
            .min_h_0();
        for (position, &id) in self.hits.iter().enumerate() {
            let entry = &self.lex.0[id];
            let selected = self.cursor == position;
            let mut group = div().child(
                div()
                    .id(("match", position))
                    .mx(px(6.))
                    .rounded(px(4.))
                    .h(px(if previews { 42. } else { 25. }))
                    .px_2()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .when(selected, |row| {
                        row.bg(rgba(0xffffff26)).font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!selected, |row| row.hover(|s| s.bg(rgba(0xffffff14))))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(div().truncate().min_w_0().child(entry.headword.clone()))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .truncate()
                                    .min_w_0()
                                    .text_color(rgb(if selected { 0xf8f8f8 } else { RAIL_MUTED }))
                                    .child(entry.pronunciation()),
                            ),
                    )
                    .when(previews, |row| {
                        let meaning = entry
                            .definitions()
                            .find(|sense| !sense.trim().is_empty())
                            .unwrap_or("");
                        let gloss = if meaning.starts_with("@@@LINK=") || meaning.is_empty() {
                            entry.source.title()
                        } else {
                            meaning
                        };
                        row.child(
                            div()
                                .truncate()
                                .text_size(px(11.))
                                .line_height(px(15.))
                                .font_weight(FontWeight::NORMAL)
                                .text_color(rgb(RAIL_MUTED))
                                .child(gloss.chars().take(100).collect::<String>()),
                        )
                    })
                    .on_click(cx.listener(move |desk, _, _, cx| desk.select(position, cx))),
            );
            if selected && (self.page != Page::Review || self.revealed) {
                let has_forms =
                    entry.source == lexicon::Source::Cedict || entry.forms().next().is_some();
                let has_examples = !examples(entry).is_empty();
                let visible = [has_forms || has_examples, has_forms, has_examples];
                for (offset, (section, caption)) in SECTIONS
                    .iter()
                    .copied()
                    .enumerate()
                    .filter(|(section, _)| visible[*section])
                    .enumerate()
                {
                    let target = offset + 1;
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
                            .hover(|s| s.bg(rgba(0xffffff14)))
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
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(self.hits.len().to_string())
                            .when(self.hits.len() > 1, |row| row.child(self.result_steps(cx))),
                    ),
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
                                    desk.copy_word_book(cx);
                                })),
                        ),
                )
            })
    }
}
