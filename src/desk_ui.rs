use super::*;

const BLUE: u32 = 0x326fa7;
const INDEX: u32 = 0xf5f6f8;
const SECTIONS: [&str; 3] = [
    "Chinese–English Dictionary",
    "Word forms",
    "Example sentences",
];

macro_rules! icon {
    ($name:literal, $size:expr, $color:expr) => {
        svg()
            .static_data(
                $name,
                include_bytes!(concat!("../assets/icons/", $name, ".svg")),
            )
            .size(px($size))
            .flex_none()
            .text_color(rgb($color))
    };
}

fn gradient(top: u32, bottom: u32) -> Background {
    linear_gradient(
        180.,
        linear_color_stop(rgb(top), 0.),
        linear_color_stop(rgb(bottom), 1.),
    )
}

pub(super) fn button(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .px_2()
        .py(px(3.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(0xb6bec7))
        .bg(gradient(0xffffff, 0xe7ebef))
        .text_size(px(12.))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(0xe3effa)))
}

fn examples(entry: &lexicon::Entry) -> &'static [(&'static str, &'static str)] {
    if entry.source != lexicon::Source::Cedict {
        return &[];
    }
    let word = entry.headword.as_str();
    if word == "苹果" && entry.reading != "ping2 guo3" {
        return &[];
    }
    match word {
        "顺路" => &[
            (
                "我去车站，顺路送你回家。",
                "I’m going to the station. I can drop you home on the way.",
            ),
            (
                "我们顺路去看看她吧。",
                "Let’s stop by and see her on the way.",
            ),
        ],
        "顺带一提" => &[
            (
                "顺带一提，图书馆星期一不开门。",
                "By the way, the library is closed on Mondays.",
            ),
            (
                "顺带一提，我也看过那本书。",
                "Incidentally, I’ve read that book too.",
            ),
        ],
        "茶" => &[
            ("这杯茶有一点儿苦。", "This cup of tea is a little bitter."),
            ("请坐，我给你泡茶。", "Have a seat. I’ll make you some tea."),
        ],
        "词典" | "字典" | "辞书" => match word {
            "词典" => &[(
                "我用词典查这个词。",
                "I use a dictionary to look up this word.",
            )],
            "字典" => &[(
                "这个字在字典的哪一页？",
                "What page of the character dictionary is this character on?",
            )],
            _ => &[(
                "这本辞书收录了很多方言词。",
                "This reference dictionary includes many dialect words.",
            )],
        },
        "苹果" => &[("她把苹果切成四块。", "She cut the apple into four pieces.")],
        _ => &[],
    }
}

impl Desk {
    fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        let mut modes = div().flex().items_center().gap_1();
        for (page, id, title, color, glyph) in [
            (
                Page::Search,
                "lookup",
                "Dictionary",
                0x407aa8,
                icon!("book-a", 19., 0xffffff),
            ),
            (
                Page::Saved,
                "words",
                "Word book",
                0xab7a43,
                icon!("notebook-pen", 19., 0xffffff),
            ),
            (
                Page::Review,
                "study",
                "Flashcards",
                0x678457,
                icon!("layers", 19., 0xffffff),
            ),
            (
                Page::History,
                "past",
                "History",
                0x827291,
                icon!("clock", 19., 0xffffff),
            ),
            (
                Page::Dictionaries,
                "catalog",
                "Books",
                0x527c7c,
                icon!("book-open", 19., 0xffffff),
            ),
        ] {
            let active = self.page == page;
            modes = modes.child(
                div()
                    .id(id)
                    .h(px(48.))
                    .w(px(64.))
                    .rounded(px(4.))
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(if active {
                        rgb(0xaebdcc)
                    } else {
                        rgba(0x00000000)
                    })
                    .when(active, |tab| tab.bg(gradient(0xc7d6e4, 0xe6edf4)))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(0xdbe5ef)))
                    .child(
                        div()
                            .rounded(px(3.))
                            .size(px(24.))
                            .bg(rgb(color))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(glyph),
                    )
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
        div()
            .flex_none()
            .flex()
            .flex_col()
            .border_b_1()
            .border_color(rgb(0xb2b9c0))
            .bg(gradient(0xf7f8fa, 0xdadce0))
            .child(
                div()
                    .w_full()
                    .text_center()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .pt(px(3.))
                    .child("Leafdict Dictionary"),
            )
            .child(
                div()
                    .px_3()
                    .pb(px(5.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .w(px(202.))
                            .min_w_0()
                            .when(self.page != Page::Review, |area| {
                                area.child(
                                    div()
                                        .h(px(28.))
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .px_2()
                                        .bg(rgb(0xffffff))
                                        .border_1()
                                        .border_color(rgb(0xaeb9c4))
                                        .rounded(px(5.))
                                        .child(icon!("search", 14., MUTED))
                                        .child(self.field.clone()),
                                )
                            })
                            .when(self.page == Page::Review, |area| {
                                area.child(
                                    div()
                                        .text_sm()
                                        .text_color(rgb(MUTED))
                                        .child("Vocabulary review"),
                                )
                            }),
                    )
                    .child(modes)
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .child(
                                button("previous")
                                    .child(icon!("chevron-left", 14., INK))
                                    .on_click(cx.listener(|desk, _, _, cx| {
                                        desk.select(desk.cursor.saturating_sub(1), cx)
                                    })),
                            )
                            .child(
                                button("next")
                                    .child(icon!("chevron-right", 14., INK))
                                    .on_click(cx.listener(|desk, _, _, cx| {
                                        desk.select(
                                            (desk.cursor + 1)
                                                .min(desk.hits.len().saturating_sub(1)),
                                            cx,
                                        )
                                    })),
                            ),
                    ),
            )
    }

    fn index(&self, cx: &mut Context<Self>) -> Div {
        let title = match self.page {
            Page::Saved => "Saved words",
            Page::History => "Recent lookups",
            _ => "Word index",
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
            let mut group = div().child(
                div()
                    .id(("match", position))
                    .h(px(23.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .px_2()
                    .cursor_pointer()
                    .when(selected, |row| row.bg(rgb(0xd2deea)))
                    .hover(|style| style.bg(rgb(0xe0e8ef)))
                    .child(if selected {
                        icon!("chevron-down", 11., MUTED)
                    } else {
                        icon!("file-text", 11., MUTED)
                    })
                    .child(div().text_sm().truncate().child(entry.headword.clone()))
                    .child(
                        div()
                            .text_size(px(11.))
                            .truncate()
                            .text_color(rgb(MUTED))
                            .child(entry.pronunciation()),
                    )
                    .on_click(cx.listener(move |desk, _, _, cx| desk.select(position, cx))),
            );
            if selected {
                for (section, title) in SECTIONS.iter().enumerate() {
                    if section == 1
                        && entry.source != lexicon::Source::Cedict
                        && entry.forms().next().is_none()
                    {
                        continue;
                    }
                    let title = if section == 0 {
                        entry.source.title()
                    } else {
                        title
                    };
                    if section == 2 && examples(entry).is_empty() {
                        continue;
                    }
                    group = group.child(
                        div()
                            .id(("jump", section))
                            .pl(px(22.))
                            .h(px(21.))
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_size(px(11.))
                            .text_color(rgb(0x4e6172))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0xe0e8ef)))
                            .child(icon!("chevron-right", 10., MUTED))
                            .child(title.to_owned())
                            .on_click(cx.listener(move |desk, _, _, cx| {
                                desk.expanded[section] = true;
                                desk.article_scroll.scroll_to_top_of_item(section + 1);
                                cx.notify();
                            })),
                    );
                }
            }
            list = list.child(group);
        }
        div()
            .w(px(204.))
            .flex_none()
            .flex()
            .flex_col()
            .bg(rgb(INDEX))
            .border_r_1()
            .border_color(rgb(0xc3cbd3))
            .child(
                div()
                    .px_2()
                    .h(px(27.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(12.))
                            .child(title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child(self.hits.len().to_string()),
                    )
                    .when(self.page == Page::Saved && !self.hits.is_empty(), |bar| {
                        bar.child(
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
                        )
                    }),
            )
            .child(list)
    }

    fn section(&self, index: usize, title: &str, content: Div, cx: &mut Context<Self>) -> Div {
        let open = self.expanded[index];
        div()
            .mx_4()
            .mb_3()
            .flex_none()
            .child(
                div()
                    .id(("section", index))
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(px(26.))
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .cursor_pointer()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(BLUE))
                    .child(if open {
                        icon!("chevron-down", 13., BLUE)
                    } else {
                        icon!("chevron-right", 13., BLUE)
                    })
                    .child(title.to_owned())
                    .on_click(cx.listener(move |desk, _, _, cx| {
                        desk.expanded[index] = !desk.expanded[index];
                        cx.notify();
                    })),
            )
            .when(open, |section| section.child(content))
    }

    fn study_marks(&self, id: usize, cx: &mut Context<Self>) -> Div {
        let key = &self.lex.0[id].key;
        let rating = self.library.rating(key);
        let note = self.library.note(key);
        let mut stars = div().flex().items_center().gap(px(2.));
        for level in 1..=5_u8 {
            stars = stars.child(
                div()
                    .id(("rating", level as usize))
                    .cursor_pointer()
                    .text_size(px(19.))
                    .text_color(rgb(if level <= rating { 0xa86916 } else { 0x84909b }))
                    .hover(|style| style.text_color(rgb(0xc37c17)))
                    .child(if level <= rating { "★" } else { "☆" })
                    .on_click(cx.listener(move |desk, _, _, cx| {
                        let key = &desk.lex.0[id].key;
                        let previous = desk.library.rating(key);
                        desk.library
                            .set_rating(key, if previous == level { 0 } else { level });
                        desk.persist();
                        cx.notify();
                    })),
            );
        }
        let editing = self
            .note_editor
            .as_ref()
            .filter(|(editing_id, _)| *editing_id == id);
        let mut panel = div().mt_2().child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().text_xs().text_color(rgb(MUTED)).child("Familiarity"))
                .child(stars)
                .child(div().text_xs().text_color(rgb(MUTED)).child(match rating {
                    1 => "New",
                    2 => "Learning",
                    3 => "Getting familiar",
                    4 => "Confident",
                    5 => "Mastered",
                    _ => "Unrated",
                }))
                .when(self.page != Page::Review && editing.is_none(), |row| {
                    row.child(
                        button("edit-note")
                            .ml_2()
                            .child(icon!("notebook-pen", 12., BLUE))
                            .child(if note.is_empty() {
                                "Add note"
                            } else {
                                "Edit note"
                            })
                            .on_click(cx.listener(move |desk, _, window, cx| {
                                desk.edit_note(id, window, cx)
                            })),
                    )
                }),
        );
        if let Some((_, editor)) = editing {
            panel = panel.child(
                div()
                    .key_context("NoteEditor")
                    .mt_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .h(px(29.))
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .items_center()
                            .px_2()
                            .border_1()
                            .rounded(px(4.))
                            .border_color(rgb(BLUE))
                            .bg(rgb(0xfffcf2))
                            .child(editor.clone()),
                    )
                    .child(button("save-note").child("Save note").on_click(cx.listener(
                        |desk, _, window, cx| {
                            desk.finish_note(cx);
                            window.focus(&desk.focus, cx);
                        },
                    )))
                    .child(button("cancel-note").child("Cancel").on_click(cx.listener(
                        |desk, _, window, cx| {
                            desk.note_editor = None;
                            window.focus(&desk.focus, cx);
                            cx.notify();
                        },
                    ))),
            );
        } else if !note.is_empty() {
            panel = panel.child(
                div()
                    .mt_2()
                    .px_3()
                    .py_2()
                    .bg(rgb(0xfffae9))
                    .border_l_2()
                    .border_color(rgb(0xc69c51))
                    .child(div().text_xs().text_color(rgb(0x836327)).child("My note"))
                    .child(div().text_sm().child(note.to_owned())),
            );
        }
        panel
    }

    fn selected_article(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<std::rc::Rc<article::Article>> {
        let entry = &self.lex.0[*self.hits.get(self.cursor)?];
        if !mdict::is_book(entry.source.title()) {
            self.rich = None;
            return None;
        }
        if let Some((key, article)) = &self.rich
            && key == &entry.key
        {
            return Some(article.clone());
        }
        let path = self.mdict_path(entry.source.title())?;
        let word = entry.headword.clone();
        let pending = std::rc::Rc::new(article::Article::message("Opening entry…".into()));
        self.rich = Some((entry.key.clone(), pending.clone()));
        let request = pending.clone();
        cx.spawn(async move |desk, cx| {
            let article = cx
                .background_executor()
                .spawn(async move {
                    mdict::read_article(&path, &word).unwrap_or_else(|err| {
                        article::Article::message(format!("Could not display this entry: {err}"))
                    })
                })
                .await;
            let _ = desk.update(cx, |desk, cx| {
                if let Some((_, current)) = &mut desk.rich
                    && std::rc::Rc::ptr_eq(current, &request)
                {
                    *current = std::rc::Rc::new(article);
                    cx.notify();
                }
            });
        })
        .detach();
        Some(pending)
    }

    fn reading_pane(&mut self, cx: &mut Context<Self>) -> Div {
        let review = self.page == Page::Review;
        let rich = if !review || self.revealed {
            self.selected_article(cx)
        } else {
            None
        };
        let first_sound = rich
            .as_ref()
            .and_then(|article| article.first_sound())
            .map(str::to_owned);
        let entry = self.hits.get(self.cursor).map(|&id| &self.lex.0[id]);
        let mut body = div()
            .id("article")
            .track_scroll(&self.article_scroll)
            .overflow_y_scroll()
            .flex_1()
            .min_h_0()
            .bg(rgb(0xffffff));
        let title = if review { "Study" } else { "Dictionary" };
        let ribbon = div()
            .flex_none()
            .h(px(33.))
            .px_3()
            .flex()
            .items_center()
            .justify_between()
            .bg(gradient(0x579fdb, 0x418bce))
            .text_color(rgb(0xffffff))
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child(entry.map_or_else(|| "Lookup".into(), |value| value.headword.clone())),
            )
            .child(
                div()
                    .italic()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            );
        if let Some(entry) = entry {
            let saved = self
                .library
                .saved
                .iter()
                .any(|key| key.as_str() == entry.key.as_str());
            let reading = entry.pronunciation();
            let mut tools = div().flex().items_center().gap_2();
            if !review {
                tools = tools
                    .child(
                        button("save-entry")
                            .child(icon!("bookmark", 13., if saved { 0xbb822b } else { BLUE }))
                            .child(if saved {
                                "Saved · remove"
                            } else {
                                "Save word"
                            })
                            .on_click(cx.listener(|desk, _, _, cx| desk.toggle(cx))),
                    )
                    .child(
                        button("copy-entry")
                            .child(icon!("copy", 13., MUTED))
                            .child("Copy")
                            .on_click(cx.listener(|desk, _, _, cx| {
                                let entry = &desk.lex.0[desk.hits[desk.cursor]];
                                cx.write_to_clipboard(ClipboardItem::new_string(format!(
                                    "{} {}\n{}\n— {}",
                                    entry.headword,
                                    entry.pronunciation(),
                                    entry.definitions().collect::<Vec<_>>().join("; "),
                                    entry.citation()
                                )));
                            })),
                    );
            } else if self.due_only && self.revealed {
                tools = tools
                    .child(
                        button("again")
                            .child("Again · 10 min")
                            .on_click(cx.listener(|desk, _, _, cx| desk.grade(false, cx))),
                    )
                    .child(
                        button("remembered")
                            .child("Remembered ✓")
                            .on_click(cx.listener(|desk, _, _, cx| desk.grade(true, cx))),
                    );
            } else {
                tools = tools.child(
                    button("reveal")
                        .child(if self.revealed {
                            "Next card →"
                        } else {
                            "Reveal meaning"
                        })
                        .on_click(cx.listener(|desk, _, _, cx| desk.advance_card(cx))),
                );
            }
            body = body.child(
                div()
                    .p_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(27.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(entry.headword.clone()),
                            )
                            .child(tools),
                    )
                    .child(
                        div()
                            .mt_1()
                            .flex()
                            .gap_2()
                            .items_center()
                            .text_sm()
                            .text_color(rgb(BLUE))
                            .when(!review || self.revealed, |row| {
                                row.child(
                                    button("listen")
                                        .child(icon!("volume-2", 13., BLUE))
                                        .child(if self.speaking {
                                            "Playing…"
                                        } else if first_sound.is_some() {
                                            "Play recording"
                                        } else {
                                            "Listen"
                                        })
                                        .on_click(cx.listener(move |desk, _, _, cx| {
                                            desk.pronounce(first_sound.clone(), cx)
                                        })),
                                )
                            })
                            .child(if !review || self.revealed {
                                reading.clone()
                            } else {
                                format!(
                                    "Card {} of {} · Recall the reading and meaning.",
                                    self.cursor + 1,
                                    self.hits.len()
                                )
                            }),
                    )
                    .when(!review || self.revealed, |header| {
                        header.child(self.study_marks(self.hits[self.cursor], cx))
                    }),
            );
            if !review || self.revealed {
                let mut meanings = div().pt_2();
                if let Some(article) = rich {
                    for (index, block) in article.0.iter().enumerate() {
                        meanings = match block {
                            article::Block::Text(text, runs) => meanings.child(div().mb_1().child(
                                StyledText::new(text.clone()).with_highlights(runs.iter().cloned()),
                            )),
                            article::Block::Picture(image, width, height) => meanings.child(
                                div().my_1().child(
                                    img(image.clone())
                                        .w(px(*width))
                                        .max_w_full()
                                        .h(px(*height))
                                        .object_fit(ObjectFit::Contain),
                                ),
                            ),
                            article::Block::Sound(key) => {
                                let key = key.clone();
                                let caption = key.rsplit('/').next().unwrap_or(&key);
                                meanings.child(
                                    div()
                                        .id(("article-sound", index))
                                        .my_1()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .cursor_pointer()
                                        .text_color(rgb(BLUE))
                                        .child(icon!("volume-2", 14., BLUE))
                                        .child(format!("Play · {caption}"))
                                        .on_click(cx.listener(move |desk, _, _, cx| {
                                            desk.pronounce(Some(key.clone()), cx)
                                        })),
                                )
                            }
                        };
                    }
                } else {
                    for (num, sense) in entry.definitions().enumerate() {
                        meanings = meanings.child(
                            div()
                                .flex()
                                .gap_2()
                                .py(px(2.))
                                .child(div().text_color(rgb(MUTED)).child(format!("{}.", num + 1)))
                                .child(div().flex_1().child(sense.to_string())),
                        );
                    }
                }
                let mut forms = div().pt_2().flex().flex_wrap().gap_4();
                let chinese_forms = [
                    ("Simplified", entry.headword.as_str()),
                    ("Traditional", entry.traditional.as_str()),
                    ("Pinyin", &reading),
                ];
                let fields: Vec<_> = if entry.source == lexicon::Source::Cedict {
                    chinese_forms.to_vec()
                } else {
                    entry.forms().collect()
                };
                let has_forms = !fields.is_empty();
                for (caption, value) in fields {
                    forms = forms.child(
                        div()
                            .child(div().text_xs().text_color(rgb(MUTED)).child(caption))
                            .child(div().child(value.to_string())),
                    );
                }
                body = body
                    .child(self.section(0, entry.source.title(), meanings, cx))
                    .when(has_forms, |body| {
                        body.child(self.section(1, SECTIONS[1], forms, cx))
                    });
                let samples = examples(entry);
                if !samples.is_empty() {
                    let mut sentences = div().pt_2();
                    for &(chinese, english) in samples {
                        sentences = sentences.child(
                            div()
                                .mb_2()
                                .pl_2()
                                .border_l_2()
                                .border_color(rgb(0xcbddef))
                                .child(chinese)
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(rgb(BLUE))
                                        .child(english),
                                ),
                        );
                    }
                    body = body.child(self.section(2, SECTIONS[2], sentences, cx));
                }
            }
        } else if review
            && self.due_only
            && self
                .library
                .saved
                .iter()
                .any(|key| self.ids.contains_key(key.as_str()))
        {
            let next = self
                .library
                .saved
                .iter()
                .filter(|key| self.ids.contains_key(key.as_str()))
                .map(|key| self.library.due(key))
                .min()
                .unwrap_or(0);
            let minutes = next.saturating_sub(library::now()).div_ceil(60);
            let when = if minutes == 0 {
                "now".into()
            } else if minutes < 1440 {
                format!("in {minutes} min")
            } else {
                format!("in {} days", minutes.div_ceil(1440))
            };
            body = body.child(
                div()
                    .p_4()
                    .child(div().text_xl().child("All caught up"))
                    .child(div().my_2().child(format!(
                        "Next review {when}. You can still practice without changing the schedule."
                    )))
                    .child(
                        button("refresh-due").child("Check due cards").on_click(
                            cx.listener(|desk, _, _, cx| desk.navigate(Page::Review, cx)),
                        ),
                    ),
            );
        } else {
            body = body.child(div().p_4().child(match self.page {
                Page::Search => "No matching entries. Try another word or pinyin spelling.",
                Page::History => "No recent lookups. Select a dictionary result to add one.",
                _ => "No saved words yet. Open a dictionary entry and choose Save word.",
            }));
            if !self.suggestions.is_empty() {
                let mut row = div()
                    .px_4()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child("Did you mean");
                for (index, word) in self.suggestions.iter().enumerate() {
                    let query = word.to_string();
                    row = row.child(
                        div()
                            .id(("suggestion", index))
                            .cursor_pointer()
                            .text_color(rgb(BLUE))
                            .underline()
                            .child(word.clone())
                            .on_click(cx.listener(move |desk, _, window, cx| {
                                desk.open_request(
                                    quick_lookup::Request::Lookup(query.clone()),
                                    window,
                                    cx,
                                )
                            })),
                    );
                }
                body = body.child(row);
            }
        }
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(ribbon)
            .when(review, |pane| {
                pane.child(
                    div()
                        .px_3()
                        .py_1()
                        .flex()
                        .items_center()
                        .gap_2()
                        .border_b_1()
                        .border_color(rgb(LINE))
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(MUTED))
                                .child(if self.due_only {
                                    format!("Due review · {} remaining", self.hits.len())
                                } else {
                                    format!("Free practice · {} cards", self.hits.len())
                                }),
                        )
                        .child(
                            button("switch-practice")
                                .child(if self.due_only {
                                    "Practice all"
                                } else {
                                    "Review due"
                                })
                                .on_click(cx.listener(|desk, _, _, cx| {
                                    desk.due_only = !desk.due_only;
                                    desk.navigate(Page::Review, cx);
                                })),
                        ),
                )
            })
            .child(body)
    }
}

impl Render for Desk {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0xffffff))
            .text_color(rgb(INK))
            .text_size(px(14.))
            .key_context("Leafdict")
            .track_focus(&self.focus)
            .on_action(cx.listener(|desk, _: &LookupClipboard, window, cx| {
                desk.open_request(quick_lookup::Request::Clipboard, window, cx)
            }))
            .on_action(cx.listener(|desk, _: &Find, window, cx| {
                desk.navigate(Page::Search, cx);
                window.focus(&desk.field.read(cx).focus_handle(cx), cx);
            }))
            .on_action(cx.listener(|desk, _: &Previous, _, cx| {
                desk.select(desk.cursor.saturating_sub(1), cx)
            }))
            .on_action(cx.listener(|desk, _: &Next, _, cx| {
                desk.select((desk.cursor + 1).min(desk.hits.len().saturating_sub(1)), cx)
            }))
            .on_action(cx.listener(|desk, _: &CancelNote, window, cx| {
                desk.note_editor = None;
                window.focus(&desk.focus, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|desk, _: &Open, window, cx| {
                if desk.note_editor.is_some() {
                    desk.finish_note(cx);
                    window.focus(&desk.focus, cx);
                } else if desk.page == Page::Dictionaries {
                    desk.import_typed_path(cx);
                } else if desk.page == Page::Review {
                    desk.advance_card(cx)
                } else {
                    desk.select(desk.cursor, cx)
                }
            }))
            .child(self.toolbar(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(
                        self.page != Page::Review && self.page != Page::Dictionaries,
                        |body| body.child(self.index(cx)),
                    )
                    .when(self.page != Page::Dictionaries, |body| {
                        body.child(self.reading_pane(cx))
                    })
                    .when(self.page == Page::Dictionaries, |body| {
                        body.child(self.catalog_view(cx))
                    }),
            )
            .child(
                div()
                    .h(px(23.))
                    .flex_none()
                    .px_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .bg(rgb(0xf0f1f3))
                    .text_color(rgb(MUTED))
                    .text_size(px(11.))
                    .child(
                        self.warning
                            .clone()
                            .or_else(|| self.notice.clone())
                            .unwrap_or_else(|| {
                                format!("Leafdict   ·   {} entries   ·   Offline", self.lex.0.len())
                            }),
                    )
                    .child(format!("{} saved", self.library.saved.len())),
            )
    }
}
