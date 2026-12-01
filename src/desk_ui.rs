use super::*;

const BLUE: u32 = 0x2f657a;
const INDEX: u32 = 0xf4f7f6;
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
                include_bytes!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/assets/icons/",
                    $name,
                    ".svg"
                )),
            )
            .size(px($size))
            .flex_none()
            .text_color(rgb($color))
    };
}

mod navigation;

pub(super) fn button(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .px_2()
        .py(px(3.))
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(0xc6d4d7))
        .bg(rgb(0xffffff))
        .text_size(px(12.))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(0xeaf3f2)).border_color(rgb(0x91aeaf)))
}

pub(super) fn primary_button(id: &'static str) -> Stateful<Div> {
    button(id)
        .bg(rgb(0x285e62))
        .border_color(rgb(0x285e62))
        .text_color(rgb(0xffffff))
        .hover(|style| style.bg(rgb(0x194e52)).border_color(rgb(0x194e52)))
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
    fn section(&self, index: usize, title: &str, content: Div, cx: &mut Context<Self>) -> Div {
        let open = self.expanded[index];
        div()
            .mx_5()
            .mb_4()
            .flex_none()
            .child(
                div()
                    .id(("section", index))
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(30.))
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .cursor_pointer()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(BLUE))
                    .child(
                        div()
                            .text_color(rgb(MUTED))
                            .text_size(px(10.))
                            .child(format!("{:02}", index + 1)),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(title.to_owned()))
                    .child(if open {
                        icon!("chevron-down", 13., BLUE)
                    } else {
                        icon!("chevron-right", 13., BLUE)
                    })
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
        let title = match self.page {
            Page::Review => "Flashcards",
            Page::Saved => "Word book",
            Page::History => "History",
            _ => "Dictionary",
        };
        let ribbon = div()
            .flex_none()
            .h(px(36.))
            .px_5()
            .flex()
            .items_center()
            .justify_between()
            .bg(linear_gradient(
                90.,
                linear_color_stop(rgb(0x254e68), 0.),
                linear_color_stop(rgb(0x396e79), 1.),
            ))
            .text_color(rgb(0xffffff))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon!("book-open", 14., 0xc4dcd9))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    ),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(rgb(0xe3edeb))
                    .child(if review && !self.revealed {
                        "Recall the entry".to_owned()
                    } else {
                        entry
                            .map_or("Offline library", |entry| entry.source.title())
                            .to_owned()
                    }),
            );
        if let Some(entry) = entry
            && review
            && !self.revealed
        {
            body = body.bg(rgb(INDEX)).child(
                div().w_full().p_5().flex().justify_center().child(
                    div()
                        .w_full()
                        .max_w(px(560.))
                        .bg(rgb(0xfffffc))
                        .rounded_lg()
                        .border_1()
                        .border_color(rgb(0xc9d8d1))
                        .child(
                            div()
                                .px_4()
                                .py_3()
                                .flex()
                                .justify_between()
                                .border_b_1()
                                .border_color(rgb(LINE))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .text_sm()
                                        .text_color(rgb(BLUE))
                                        .child(icon!("layers", 15., BLUE))
                                        .child("Recall"),
                                )
                                .child(div().text_sm().text_color(rgb(MUTED)).child(format!(
                                    "{} / {}",
                                    self.cursor + 1,
                                    self.hits.len()
                                ))),
                        )
                        .child(
                            div()
                                .px_4()
                                .py_5()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(35.))
                                        .text_center()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(entry.headword.clone()),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .text_center()
                                        .text_color(rgb(MUTED))
                                        .child("Say the word and recall its meaning."),
                                )
                                .child(
                                    primary_button("reveal")
                                        .mt_3()
                                        .px_4()
                                        .py_2()
                                        .child("Reveal meaning")
                                        .on_click(
                                            cx.listener(|desk, _, _, cx| desk.advance_card(cx)),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(rgb(MUTED))
                                        .child("or press Enter"),
                                ),
                        ),
                ),
            );
        } else if let Some(entry) = entry {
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
                            .when(saved, |btn| {
                                btn.bg(rgb(0xe8f1e8)).border_color(rgb(0xaccab7))
                            })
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
                                desk.notice = Some("Entry copied to clipboard".into());
                                cx.notify();
                            })),
                    );
            } else if self.due_only {
                tools = tools
                    .child(
                        button("again")
                            .child("Again · 10 min")
                            .on_click(cx.listener(|desk, _, _, cx| desk.grade(false, cx))),
                    )
                    .child(
                        primary_button("remembered")
                            .child("Remembered ✓")
                            .on_click(cx.listener(|desk, _, _, cx| desk.grade(true, cx))),
                    );
            } else {
                tools = tools.child(
                    primary_button("next-card")
                        .child("Next card →")
                        .on_click(cx.listener(|desk, _, _, cx| desk.advance_card(cx))),
                );
            }
            body = body.child(
                div()
                    .px_5()
                    .pt_4()
                    .pb_3()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .min_w_0()
                                    .text_size(px(32.))
                                    .line_height(px(39.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(entry.headword.clone()),
                            )
                            .child(tools),
                    )
                    .child(
                        div()
                            .mt_2()
                            .flex()
                            .gap_2()
                            .items_center()
                            .text_sm()
                            .text_color(rgb(BLUE))
                            .child(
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
                            .child(reading.clone()),
                    )
                    .child(self.study_marks(self.hits[self.cursor], cx)),
            );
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
                            .py(px(3.))
                            .child(
                                div()
                                    .min_w(px(19.))
                                    .text_size(px(12.))
                                    .text_color(rgb(BLUE))
                                    .child(format!("{:02}", num + 1)),
                            )
                            .child(div().flex_1().child(sense.to_string())),
                    );
                }
            }
            let mut forms = div().pt_2().flex().flex_wrap().gap_2();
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
                        .rounded(px(5.))
                        .px_3()
                        .py_1()
                        .bg(rgb(INDEX))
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
                            .pl_3()
                            .border_l_2()
                            .border_color(rgb(0xb2cdc3))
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
                let days = minutes.div_ceil(1440);
                format!("in {days} {}", if days == 1 { "day" } else { "days" })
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
            let (headline, detail) = match self.page {
                Page::Search => (
                    "No matching entries",
                    "Try another spelling, a Chinese character, or pinyin.",
                ),
                Page::History => (
                    "No recent lookups",
                    "Select a search result or press Enter to keep it in History.",
                ),
                _ if !self.library.saved.is_empty() => (
                    "Saved entries unavailable",
                    "Reimport their dictionaries from Books to read them again.",
                ),
                _ => (
                    "No saved words yet",
                    "Choose Save word on a dictionary entry to add it to your word book and flashcards.",
                ),
            };
            body = body.child(
                div()
                    .p_5()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(headline),
                    )
                    .child(div().mt_1().text_sm().text_color(rgb(MUTED)).child(detail))
                    .when(self.page != Page::Search, |panel| {
                        panel.child(button("empty-lookup").mt_3().child("Find a word").on_click(
                            cx.listener(|desk, _, window, cx| {
                                desk.navigate(Page::Search, cx);
                                window.focus(&desk.field.read(cx).focus_handle(cx), cx);
                            }),
                        ))
                    }),
            );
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compact = window.viewport_size().width < px(790.);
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
                desk.field.update(cx, |field, cx| field.select_contents(cx));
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
            .child(self.toolbar(window, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(
                        self.page != Page::Review && self.page != Page::Dictionaries,
                        |body| body.child(self.index(compact, cx)),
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
                    .h(px(25.))
                    .flex_none()
                    .px_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .bg(rgb(0xf6f8f6))
                    .text_color(rgb(MUTED))
                    .text_size(px(11.))
                    .child(
                        self.warning
                            .clone()
                            .or_else(|| self.notice.clone())
                            .unwrap_or_else(|| {
                                format!(
                                    "Offline library   ·   {} entries",
                                    grouped(self.lex.0.len())
                                )
                            }),
                    )
                    .child(format!("{} saved", self.library.saved.len())),
            )
    }
}
