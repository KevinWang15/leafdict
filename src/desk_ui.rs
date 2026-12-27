use super::*;
use crate::content::PillStyle;
use crate::library::{HoverTrigger, TextScale, ThemeMode};
use crate::theme::{self, Theme};

const SECTIONS: [&str; 3] = ["Definitions", "Word forms", "Example sentences"];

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

mod chrome;
mod help;
mod navigation;
use help::ControlHelp;

fn heading_font() -> &'static str {
    if cfg!(target_os = "linux") {
        "DejaVu Serif"
    } else {
        "Georgia"
    }
}

fn button_base(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.5))
        .px(px(10.))
        .h(px(29.))
        .rounded(px(8.))
        .border_1()
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
}

fn tinted_button(
    id: &'static str,
    bg: u32,
    border: u32,
    fg: u32,
    hover_bg: u32,
    hover_border: u32,
    active_bg: u32,
) -> Stateful<Div> {
    button_base(id)
        .bg(rgb(bg))
        .border_color(rgb(border))
        .text_color(rgb(fg))
        .hover(move |style| style.bg(rgb(hover_bg)).border_color(rgb(hover_border)))
        .active(move |style| style.bg(rgb(active_bg)))
}

pub(super) fn button(id: &'static str, theme: Theme) -> Stateful<Div> {
    tinted_button(
        id,
        theme.btn_bg,
        theme.btn_border,
        theme.btn_fg,
        theme.btn_hover_bg,
        theme.btn_hover_border,
        theme.btn_active_bg,
    )
}

pub(super) fn primary_button(id: &'static str, theme: Theme) -> Stateful<Div> {
    tinted_button(
        id,
        theme.primary_bg,
        theme.primary_border,
        theme.primary_fg,
        theme.primary_hover_bg,
        theme.primary_hover_border,
        theme.primary_active_bg,
    )
}

pub(super) fn badge_pill(label: impl Into<SharedString>, style: PillStyle) -> Div {
    div()
        .flex_none()
        .px(px(7.5))
        .py(px(1.5))
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(style.border))
        .bg(rgb(style.bg))
        .text_size(px(11.))
        .line_height(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(style.fg))
        .child(label.into())
}

fn pinyin_row(reading: &str, tone_colors: bool, dark: bool, size: f32) -> Div {
    let mut row = div().flex().flex_wrap().items_baseline().gap(px(4.));
    for (syllable, tone) in lexicon::pinyin_syllables(reading) {
        row = row.child(
            div()
                .text_size(px(size))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(content::tone_color(tone, tone_colors, dark)))
                .child(syllable),
        );
    }
    row
}

impl Desk {
    fn copy_entry(&mut self, cx: &mut Context<Self>) {
        let Some(&id) = self.hits.get(self.cursor) else {
            return;
        };
        let entry = &self.lex.0[id];
        let definition = if mdict::is_book(entry.source.title()) {
            let Some((_, article)) = self
                .rich
                .as_ref()
                .filter(|(key, article)| key == &entry.key && article.ready())
            else {
                return;
            };
            article.plain_text()
        } else {
            entry.definitions().collect::<Vec<_>>().join("; ")
        };
        let heading = format!("{} {}", entry.headword, entry.pronunciation());
        cx.write_to_clipboard(ClipboardItem::new_string(format!(
            "{}\n{}\n— {}",
            heading.trim_end(),
            definition,
            entry.citation()
        )));
        let reset = cx.spawn(async move |desk, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(2))
                .await;
            let _ = desk.update(cx, |desk, cx| {
                desk.copied_entry = None;
                cx.notify();
            });
        });
        self.copied_entry = Some((id, reset));
        cx.notify();
    }

    fn section(
        &self,
        index: usize,
        title: &str,
        content: Div,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let open = self.expanded[index];
        let colorful = self.library.prefs.colorful_content;
        let dot_color = if colorful {
            theme.section_dots[index.min(2)]
        } else {
            theme.dim
        };
        div()
            .px(px(26.))
            .mb(px(18.))
            .max_w(px(780.))
            .flex_none()
            .child(
                div()
                    .id(("section", index))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .h(px(32.))
                    .border_b_1()
                    .border_color(rgb(theme.line_soft))
                    .cursor_pointer()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.ink_secondary))
                    .hover(move |s| s.text_color(rgb(theme.ink)))
                    .child(if open {
                        icon!("chevron-down", 13., theme.muted)
                    } else {
                        icon!("chevron-right", 13., theme.muted)
                    })
                    .child(div().size(px(6.)).rounded_full().bg(rgb(dot_color)))
                    .child(div().flex_1().min_w_0().truncate().child(title.to_owned()))
                    .on_click(cx.listener(move |desk, _, _, cx| {
                        desk.expanded[index] = !desk.expanded[index];
                        cx.notify();
                    })),
            )
            .when(open, |section| section.child(content))
    }

    fn familiarity_inline(&self, id: usize, theme: Theme, cx: &mut Context<Self>) -> Div {
        let key = &self.lex.0[id].key;
        let rating = self.library.rating(key);
        let colorful = self.library.prefs.colorful_content;
        let mut stars = div().flex().items_center().gap(px(2.));
        let levels = ["New", "Learning", "Familiar", "Confident", "Mastered"];
        for (index, label) in levels.iter().enumerate() {
            let level = index as u8 + 1;
            let active_star = if colorful {
                theme.star_active
            } else {
                theme.ink_secondary
            };
            let hover_star = if colorful {
                theme.star_hover
            } else {
                theme.ink
            };
            stars = stars.child(
                div()
                    .id(("rating", level as usize))
                    .help(
                        label,
                        if level == rating {
                            "Clear this familiarity rating."
                        } else {
                            "Set how well you know this word."
                        },
                        None,
                    )
                    .aria_toggled(if rating == level {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .cursor_pointer()
                    .text_size(px(17.))
                    .line_height(px(19.))
                    .text_color(rgb(if level <= rating {
                        active_star
                    } else {
                        theme.star_empty
                    }))
                    .hover(move |style| style.text_color(rgb(hover_star)))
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
        let level_label = rating
            .checked_sub(1)
            .and_then(|i| levels.get(i as usize))
            .copied()
            .unwrap_or("Unrated");
        let level_pill = content::familiarity_style(rating, colorful, theme.dark);

        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(theme.muted))
                    .child("Familiarity"),
            )
            .child(stars)
            .child(if rating > 0 {
                badge_pill(level_label, level_pill)
            } else {
                div()
                    .text_size(px(12.))
                    .text_color(rgb(theme.dim))
                    .child(level_label)
            })
    }

    fn note_panel(&self, id: usize, theme: Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let key = &self.lex.0[id].key;
        let note = self.library.note(key);
        let colorful = self.library.prefs.colorful_content;
        let editing = self
            .note_editor
            .as_ref()
            .filter(|(editing_id, _)| *editing_id == id);

        if let Some((_, editor)) = editing {
            Some(
                div()
                    .key_context("NoteEditor")
                    .mt(px(12.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .h(px(32.))
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .items_center()
                            .px(px(10.))
                            .border_1()
                            .rounded(px(8.))
                            .border_color(rgb(if colorful {
                                theme.note_accent
                            } else {
                                theme.search_focus_border
                            }))
                            .bg(rgb(if colorful { theme.note_bg } else { theme.card }))
                            .text_color(rgb(theme.ink))
                            .child(editor.clone()),
                    )
                    .child(
                        primary_button("save-note", theme)
                            .child("Save note")
                            .on_click(cx.listener(|desk, _, window, cx| {
                                desk.finish_note(cx);
                                window.focus(&desk.focus, cx);
                            })),
                    )
                    .child(
                        button("cancel-note", theme)
                            .child("Cancel")
                            .on_click(cx.listener(|desk, _, window, cx| {
                                desk.note_editor = None;
                                window.focus(&desk.focus, cx);
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            )
        } else if !note.is_empty() {
            let (bg, border, accent, label_fg) = if colorful {
                (
                    theme.note_bg,
                    theme.note_border,
                    theme.note_accent,
                    theme.note_label,
                )
            } else {
                (theme.panel, theme.line, theme.dim, theme.ink_secondary)
            };
            Some(
                div()
                    .id("study-note-card")
                    .mt(px(12.))
                    .px(px(12.))
                    .py(px(9.))
                    .rounded(px(8.))
                    .bg(rgb(bg))
                    .border_1()
                    .border_color(rgb(border))
                    .flex()
                    .gap(px(10.))
                    .items_start()
                    .when(self.page != Page::Review, |card| {
                        card.cursor_pointer().on_click(
                            cx.listener(move |desk, _, window, cx| desk.edit_note(id, window, cx)),
                        )
                    })
                    .child(
                        div()
                            .w(px(3.))
                            .self_stretch()
                            .rounded_full()
                            .bg(rgb(accent)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(label_fg))
                                    .child(icon!("notebook-pen", 11., label_fg))
                                    .child("My note"),
                            )
                            .child(
                                div()
                                    .mt(px(3.))
                                    .text_size(px(13.5))
                                    .line_height(px(20.))
                                    .text_color(rgb(theme.ink))
                                    .child(note.to_owned()),
                            ),
                    )
                    .into_any_element(),
            )
        } else {
            None
        }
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

    #[allow(clippy::too_many_arguments)]
    fn render_mdict_text_line(
        &self,
        index: usize,
        text: &str,
        runs: &[(std::ops::Range<usize>, HighlightStyle)],
        style: &article::BlockStyle,
        body_px: f32,
        line_px: f32,
        delta: f32,
        colorful: bool,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let font_px = style
            .font_size
            .map(|s| (s + delta).clamp(11.0, 26.0))
            .unwrap_or(body_px);
        let row_lh = (font_px * 1.54).max(line_px);
        let adapted_runs: Vec<_> = if theme.dark {
            runs.iter()
                .map(|(range, hl)| {
                    let mut hl = *hl;
                    if let Some(bg) = hl.background_color {
                        hl.background_color = Some(theme::adapt_mdict_bg(bg, true));
                    }
                    if let Some(fg) = hl.color {
                        hl.color = Some(theme::adapt_mdict_fg(fg, true));
                    }
                    if let Some(mut ul) = hl.underline
                        && let Some(c) = ul.color
                    {
                        ul.color = Some(theme::adapt_mdict_fg(c, true));
                        hl.underline = Some(ul);
                    }
                    (range.clone(), hl)
                })
                .collect()
        } else {
            runs.to_vec()
        };
        let styled = StyledText::new(text.to_owned()).with_highlights(adapted_runs);
        let text_el: AnyElement = if style.links.is_empty() {
            styled.into_any_element()
        } else {
            let ranges: Vec<_> = style.links.iter().map(|(range, _)| range.clone()).collect();
            let targets: Vec<_> = style
                .links
                .iter()
                .map(|(_, target)| target.clone())
                .collect();
            let entity = cx.entity().downgrade();
            InteractiveText::new(("mdict-text", index), styled)
                .on_click(ranges, move |ix, window, cx| {
                    if let Some(target) = targets.get(ix) {
                        let _ = entity.update(cx, |desk, cx| {
                            desk.jump_to_term(target, window, cx);
                        });
                    }
                })
                .into_any_element()
        };
        let inner: AnyElement = if let Some(marker) = &style.list_marker {
            div()
                .flex()
                .items_start()
                .gap(px(8.))
                .child(
                    div()
                        .min_w(px(14.))
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(if colorful {
                            theme.brand_dot
                        } else {
                            theme.muted
                        }))
                        .child(marker.clone()),
                )
                .child(div().flex_1().min_w_0().child(text_el))
                .into_any_element()
        } else {
            text_el
        };
        div()
            .text_size(px(font_px))
            .line_height(px(row_lh))
            .when(style.serif && text.is_ascii(), |el| {
                el.font_family(heading_font())
            })
            .text_color(rgb(theme.ink))
            .child(inner)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_mdict_article(
        &self,
        article: &article::Article,
        body_px: f32,
        line_px: f32,
        delta: f32,
        colorful: bool,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut container = div().pt(px(16.)).flex().flex_col().gap(px(7.));
        let blocks = &article.0;
        let mut index = 0usize;
        while index < blocks.len() {
            match &blocks[index] {
                article::Block::Notice(text) => {
                    container = container.child(
                        div()
                            .py_2()
                            .text_size(px(body_px))
                            .text_color(rgb(theme.muted))
                            .child(text.clone()),
                    );
                    index += 1;
                }
                article::Block::Divider(color) => {
                    container = container.child(
                        div().my(px(6.)).h(px(1.)).w_full().bg(color
                            .map(|c| theme::adapt_mdict_border(c, theme.dark))
                            .unwrap_or_else(|| rgb(theme.line).into())),
                    );
                    index += 1;
                }
                article::Block::Picture(image, width, height) => {
                    container = container.child(
                        div()
                            .my(px(6.))
                            .rounded(px(8.))
                            .overflow_hidden()
                            .border_1()
                            .border_color(rgb(theme.line))
                            .when(theme.dark, |frame| frame.bg(rgb(0xf6f5f0)).p(px(4.)))
                            .self_start()
                            .child(
                                img(image.clone())
                                    .w(px(*width))
                                    .max_w_full()
                                    .h(px(*height))
                                    .object_fit(ObjectFit::Contain),
                            ),
                    );
                    index += 1;
                }
                article::Block::Sound(key) => {
                    let key = key.clone();
                    let caption = key.rsplit('/').next().unwrap_or(&key).to_owned();
                    let (bg, border, fg) = if colorful {
                        (theme.sage_bg, theme.sage_border, theme.sage_fg)
                    } else {
                        (theme.surface_muted, theme.line_strong, theme.ink_secondary)
                    };
                    container = container.child(
                        div()
                            .id(("article-sound", index))
                            .my(px(4.))
                            .self_start()
                            .px(px(10.))
                            .h(px(28.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(rgb(border))
                            .bg(rgb(bg))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .cursor_pointer()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(fg))
                            .hover(|s| s.opacity(0.85))
                            .child(icon!("volume-2", 14., fg))
                            .child(format!("Play · {caption}"))
                            .on_click(cx.listener(move |desk, _, _, cx| {
                                desk.pronounce(Some(key.clone()), cx)
                            })),
                    );
                    index += 1;
                }
                article::Block::Text(text, runs, style) => {
                    let has_box = style.background.is_some()
                        || style.border_left.is_some()
                        || style.border_color.is_some();
                    if has_box {
                        let group = style.box_group;
                        let mut end = index + 1;
                        if let Some(group_id) = group {
                            while end < blocks.len() {
                                if let article::Block::Text(_, _, next_style) = &blocks[end]
                                    && next_style.box_group == Some(group_id)
                                {
                                    end += 1;
                                } else {
                                    break;
                                }
                            }
                        }
                        let mut lines = div().flex_1().min_w_0().flex().flex_col().gap(px(4.));
                        for (i, item) in blocks[index..end].iter().enumerate() {
                            if let article::Block::Text(t, r, s) = item {
                                lines = lines.child(self.render_mdict_text_line(
                                    index + i,
                                    t,
                                    r,
                                    s,
                                    body_px,
                                    line_px,
                                    delta,
                                    colorful,
                                    theme,
                                    cx,
                                ));
                            }
                        }
                        let radius = if style.border_radius > 0.0 {
                            style.border_radius
                        } else {
                            8.0
                        };
                        let mut box_div =
                            div().px(px(13.)).py(px(10.)).my(px(3.)).rounded(px(radius));
                        if style.indent > 0 {
                            box_div = box_div.ml(px(f32::from(style.indent) * 14.));
                        }
                        if let Some(bg) = style.background {
                            box_div = box_div.bg(theme::adapt_mdict_bg(bg, theme.dark));
                        }
                        if let Some(border) = style.border_color {
                            box_div = box_div
                                .border_1()
                                .border_color(theme::adapt_mdict_border(border, theme.dark));
                        }
                        if let Some((width, bar_color)) = style.border_left {
                            box_div = box_div
                                .flex()
                                .items_stretch()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .w(px(width.clamp(2.0, 3.5)))
                                        .flex_none()
                                        .rounded_full()
                                        .bg(theme::adapt_mdict_fg(bar_color, theme.dark)),
                                )
                                .child(lines);
                        } else {
                            box_div = box_div.child(lines);
                        }
                        container = container.child(box_div);
                        index = end;
                    } else {
                        let mut line = self.render_mdict_text_line(
                            index, text, runs, style, body_px, line_px, delta, colorful, theme, cx,
                        );
                        if style.indent > 0 {
                            line = line.ml(px(f32::from(style.indent) * 14.));
                        }
                        container = container.child(line);
                        index += 1;
                    }
                }
            }
        }
        container
    }

    fn review_controls(&self, id: usize, theme: Theme, cx: &mut Context<Self>) -> Div {
        let colorful = self.library.prefs.colorful_content;
        let mut bar = div()
            .px(px(28.))
            .py(px(12.))
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_end()
            .gap(px(10.))
            .border_t_1()
            .border_color(rgb(theme.line))
            .bg(rgb(theme.panel));
        let keycap = |key: &'static str, light: bool| {
            div()
                .ml(px(4.))
                .px(px(5.))
                .py(px(1.))
                .rounded(px(4.))
                .bg(rgba(if light {
                    0xffffff28
                } else if theme.dark {
                    0xffffff18
                } else {
                    0x00000010
                }))
                .text_size(px(10.5))
                .child(key)
        };
        if !self.revealed || !self.due_only {
            return bar.child(
                primary_button("advance-card", theme)
                    .h(px(34.))
                    .px(px(14.))
                    .child(if self.revealed {
                        "Next card"
                    } else {
                        "Show answer"
                    })
                    .child(keycap("Enter", true))
                    .on_click(cx.listener(|desk, _, _, cx| desk.advance_card(cx))),
            );
        }
        let days = self.library.remembered_days(&self.lex.0[id].key);
        let again = if colorful {
            tinted_button(
                "again",
                theme.danger_bg,
                theme.danger_border,
                theme.danger_fg,
                theme.danger_hover_bg,
                theme.danger_hover_border,
                theme.danger_active_bg,
            )
            .h(px(34.))
            .px(px(14.))
        } else {
            button("again", theme).h(px(34.)).px(px(14.))
        };
        let remembered = if colorful {
            tinted_button(
                "remembered",
                theme.remembered_bg,
                theme.remembered_border,
                theme.remembered_fg,
                theme.remembered_hover_bg,
                theme.remembered_hover_border,
                theme.remembered_hover_border,
            )
            .h(px(34.))
            .px(px(14.))
        } else {
            primary_button("remembered", theme).h(px(34.)).px(px(14.))
        };
        bar = bar.child(
            again
                .child("Again · 10 min")
                .child(keycap("1", false))
                .on_click(cx.listener(|desk, _, _, cx| desk.grade(false, cx))),
        );
        bar.child(
            remembered
                .child(format!(
                    "Remembered · {days} {}",
                    if days == 1 { "day" } else { "days" }
                ))
                .child(keycap("2", true))
                .on_click(cx.listener(|desk, _, _, cx| desk.grade(true, cx))),
        )
    }

    fn reading_pane(&mut self, theme: Theme, cx: &mut Context<Self>) -> Div {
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
        let colorful = self.library.prefs.colorful_content;
        let tone_colors = self.library.prefs.tone_colors;
        let dark = theme.dark;
        let scale = self.library.prefs.text_scale;
        let body_px = scale.body_px();
        let line_px = scale.line_px();
        let delta = scale.delta();

        let entry = self.hits.get(self.cursor).map(|&id| &self.lex.0[id]);
        let mut body = div()
            .id("article")
            .track_scroll(&self.article_scroll)
            .overflow_y_scroll()
            .scrollbar_color(rgb(theme.scrollbar))
            .flex_1()
            .min_h_0()
            .bg(rgb(theme.paper));

        if let Some(entry) = entry
            && review
            && !self.revealed
        {
            let src_style = content::source_style(&entry.source, colorful, dark);
            let show_trad = entry.source == lexicon::Source::Cedict
                && !entry.traditional.is_empty()
                && entry.traditional != entry.headword;
            body = body.child(
                div()
                    .w_full()
                    .px(px(30.))
                    .pt(px(46.))
                    .pb(px(32.))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(520.))
                            .px(px(32.))
                            .py(px(38.))
                            .rounded(px(14.))
                            .border_1()
                            .border_color(rgb(theme.line))
                            .bg(rgb(theme.card))
                            .when(!dark, |c| c.shadow_sm())
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(14.))
                            .child(badge_pill(entry.source.title().to_owned(), src_style))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_baseline()
                                    .justify_center()
                                    .gap(px(10.))
                                    .child(
                                        div()
                                            .text_size(px(38.))
                                            .line_height(px(46.))
                                            .when(entry.headword.is_ascii(), |word| {
                                                word.font_family(heading_font())
                                            })
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(theme.ink_heading))
                                            .child(entry.headword.clone()),
                                    )
                                    .when(show_trad, |row| {
                                        row.child(
                                            div()
                                                .text_size(px(20.))
                                                .text_color(rgb(theme.muted))
                                                .child(entry.traditional.clone()),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .mt(px(4.))
                                    .text_size(px(13.5))
                                    .text_color(rgb(theme.muted))
                                    .child("Recall the pronunciation and meaning."),
                            )
                            .child(
                                div()
                                    .mt(px(6.))
                                    .px(px(11.))
                                    .py(px(4.))
                                    .rounded_full()
                                    .bg(rgb(theme.surface_muted))
                                    .border_1()
                                    .border_color(rgb(theme.line))
                                    .text_size(px(11.5))
                                    .text_color(rgb(theme.muted))
                                    .child("Press Enter or Space to reveal"),
                            ),
                    ),
            );
        } else if let Some(entry) = entry {
            let entry_id = self.hits[self.cursor];
            let saved = self
                .library
                .saved
                .iter()
                .any(|key| key.as_str() == entry.key.as_str());
            let note = self.library.note(&entry.key);
            let editing_note = self
                .note_editor
                .as_ref()
                .is_some_and(|(editing_id, _)| *editing_id == entry_id);
            let reading = entry.pronunciation();
            let copy_ready = !mdict::is_book(entry.source.title())
                || rich.as_ref().is_some_and(|article| article.ready());
            let just_copied = self
                .copied_entry
                .as_ref()
                .is_some_and(|(id, _)| *id == entry_id);
            let show_trad = entry.source == lexicon::Source::Cedict
                && !entry.traditional.is_empty()
                && entry.traditional != entry.headword;
            let src_style = content::source_style(&entry.source, colorful, dark);
            let fields = content::ordered_forms(entry, &reading);
            let has_forms = !fields.is_empty();
            let samples = content::examples(entry);
            let multi_section = has_forms || !samples.is_empty();

            let listen_btn = if colorful {
                tinted_button(
                    "listen",
                    theme.sage_bg,
                    theme.sage_border,
                    theme.sage_fg,
                    theme.sage_hover_bg,
                    theme.sage_hover_border,
                    theme.sage_active_bg,
                )
            } else {
                button("listen", theme)
            }
            .help(
                "Play pronunciation",
                if first_sound.is_some() {
                    "Hear the recording from this dictionary."
                } else {
                    "Hear this headword read aloud by your device."
                },
                None,
            )
            .child(icon!(
                "volume-2",
                13.5,
                if colorful {
                    theme.sage_fg
                } else {
                    theme.ink_secondary
                }
            ))
            .child(if self.speaking {
                "Playing…"
            } else if first_sound.is_some() {
                "Play recording"
            } else {
                "Pronounce"
            })
            .on_click(cx.listener(move |desk, _, _, cx| desk.pronounce(first_sound.clone(), cx)));

            let reading_badge: Option<Div> =
                if entry.source == lexicon::Source::Cedict && !entry.reading.is_empty() {
                    Some(
                        div()
                            .px(px(9.))
                            .py(px(3.))
                            .rounded(px(7.))
                            .bg(rgb(theme.surface_muted))
                            .border_1()
                            .border_color(rgb(theme.line))
                            .flex()
                            .items_center()
                            .child(pinyin_row(&entry.reading, tone_colors, dark, 13.5)),
                    )
                } else if !reading.is_empty() {
                    Some(
                        div()
                            .px(px(9.))
                            .py(px(3.))
                            .rounded(px(7.))
                            .bg(rgb(theme.surface_muted))
                            .border_1()
                            .border_color(rgb(theme.line))
                            .flex()
                            .items_center()
                            .text_size(px(13.))
                            .text_color(rgb(theme.ink_secondary))
                            .child(format!("/{reading}/")),
                    )
                } else {
                    None
                };

            let note_btn =
                (!review && !editing_note).then(|| {
                    button("edit-note", theme)
                        .child(icon!("notebook-pen", 12.5, theme.ink_secondary))
                        .child(if note.is_empty() {
                            "Add note"
                        } else {
                            "Edit note"
                        })
                        .on_click(cx.listener(move |desk, _, window, cx| {
                            desk.edit_note(entry_id, window, cx)
                        }))
                });

            let save_btn = (!review).then(|| {
                if saved && colorful {
                    tinted_button(
                        "save-entry",
                        theme.terracotta_bg,
                        theme.terracotta_border,
                        theme.terracotta_fg,
                        theme.terracotta_hover_bg,
                        theme.terracotta_hover_border,
                        theme.terracotta_active_bg,
                    )
                } else if saved {
                    tinted_button(
                        "save-entry",
                        theme.track,
                        theme.line_strong,
                        theme.ink,
                        theme.rail_active,
                        theme.divider_hover,
                        theme.surface_muted,
                    )
                } else {
                    button("save-entry", theme)
                }
                .help(
                    if saved { "Unsave word" } else { "Save word" },
                    if saved {
                        "Remove this word from your word book and flashcards."
                    } else {
                        "Add this word to your word book and flashcards."
                    },
                    Some(if cfg!(target_os = "macos") {
                        "⌘S"
                    } else {
                        "Ctrl S"
                    }),
                )
                .child(if saved {
                    icon!(
                        "bookmark-filled",
                        13.,
                        if colorful {
                            theme.terracotta_fg
                        } else {
                            theme.ink_secondary
                        }
                    )
                } else {
                    icon!("bookmark", 13., theme.ink_secondary)
                })
                .child(if saved { "Saved" } else { "Save word" })
                .on_click(cx.listener(|desk, _, _, cx| desk.toggle(cx)))
            });

            let copy_btn = (!review).then(|| {
                if just_copied && colorful {
                    tinted_button(
                        "copy-entry",
                        theme.sage_bg,
                        theme.sage_border,
                        theme.sage_fg,
                        theme.sage_hover_bg,
                        theme.sage_hover_border,
                        theme.sage_active_bg,
                    )
                } else {
                    button("copy-entry", theme)
                }
                .min_w(px(90.))
                .help(
                    "Copy entry",
                    if copy_ready {
                        "Copy the word, definition, and source as plain text."
                    } else {
                        "The entry text is not available yet."
                    },
                    None,
                )
                .child(icon!(
                    "copy",
                    13.,
                    if just_copied && colorful {
                        theme.sage_fg
                    } else {
                        theme.ink_secondary
                    }
                ))
                .child(if just_copied {
                    "Copied ✓"
                } else {
                    "Copy entry"
                })
                .when(!copy_ready, |button| button.opacity(0.45))
                .when(copy_ready, |button| {
                    button.on_click(cx.listener(|desk, _, _, cx| desk.copy_entry(cx)))
                })
            });

            let action_bar = div()
                .mt(px(13.))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(7.))
                .child(listen_btn)
                .child(div().w(px(1.)).h(px(18.)).mx(px(1.)).bg(rgb(theme.line)))
                .child(self.familiarity_inline(entry_id, theme, cx))
                .children(note_btn)
                .children(save_btn)
                .children(copy_btn);

            let header_block = div()
                .px(px(26.))
                .pt(px(22.))
                .pb(if multi_section { px(14.) } else { px(0.) })
                .max_w(px(780.))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(10.))
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(10.))
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(34.))
                                        .line_height(px(40.))
                                        .when(entry.headword.is_ascii(), |word| {
                                            word.font_family(heading_font())
                                        })
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(theme.ink_heading))
                                        .child(entry.headword.clone()),
                                )
                                .when(show_trad, |row| {
                                    row.child(
                                        div()
                                            .px(px(7.5))
                                            .py(px(2.5))
                                            .rounded(px(6.))
                                            .bg(rgb(theme.surface_muted))
                                            .border_1()
                                            .border_color(rgb(theme.line))
                                            .text_size(px(12.5))
                                            .text_color(rgb(theme.ink_secondary))
                                            .child(format!("繁 {}", entry.traditional)),
                                    )
                                })
                                .children(reading_badge),
                        )
                        .child(
                            badge_pill(entry.source.title().to_owned(), src_style)
                                .px(px(10.))
                                .py(px(3.))
                                .rounded(px(7.))
                                .text_size(px(11.5)),
                        ),
                )
                .child(action_bar)
                .children(self.note_panel(entry_id, theme, cx))
                .when(!multi_section, |hdr| {
                    hdr.child(
                        div()
                            .mt(px(18.))
                            .h(px(1.))
                            .w_full()
                            .bg(rgb(theme.line_soft)),
                    )
                });

            body = body.child(header_block);

            let meanings = if let Some(article) = rich {
                self.render_mdict_article(&article, body_px, line_px, delta, colorful, theme, cx)
            } else if entry.source == lexicon::Source::Cedict {
                let parsed = content::parse_cedict_senses(entry.definitions());
                let mut block = div().pt(px(12.)).flex().flex_col().gap(px(9.));
                for (num, sense) in parsed.senses.iter().enumerate() {
                    let gloss =
                        content::format_cedict_gloss(&sense.body, colorful, tone_colors, dark);
                    let styled = StyledText::new(gloss.text).with_highlights(gloss.runs);
                    let gloss_el: AnyElement = if gloss.links.is_empty() {
                        styled.into_any_element()
                    } else {
                        let ranges: Vec<_> = gloss.links.iter().map(|(r, _)| r.clone()).collect();
                        let targets: Vec<_> = gloss.links.iter().map(|(_, t)| t.clone()).collect();
                        let entity = cx.entity().downgrade();
                        InteractiveText::new(("cedict-xref", num), styled)
                            .on_click(ranges, move |ix, window, cx| {
                                if let Some(target) = targets.get(ix) {
                                    let _ = entity.update(cx, |desk, cx| {
                                        desk.jump_to_term(target, window, cx);
                                    });
                                }
                            })
                            .into_any_element()
                    };

                    let mut line_row = div().flex().items_start().gap(px(10.)).child(
                        div()
                            .mt(px(2.))
                            .size(px(20.))
                            .flex_none()
                            .rounded_full()
                            .bg(rgb(theme.surface_muted))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.muted))
                            .child(format!("{}", num + 1)),
                    );

                    let mut right = div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .items_baseline()
                        .gap(px(6.));
                    for tag in &sense.tags {
                        right = right.child(badge_pill(
                            tag.clone(),
                            content::register_style(tag, colorful, dark),
                        ));
                    }
                    right = right.child(
                        div()
                            .flex_1()
                            .min_w(px(180.))
                            .text_size(px(body_px))
                            .line_height(px(line_px))
                            .text_color(rgb(theme.ink))
                            .child(gloss_el),
                    );
                    line_row = line_row.child(right);
                    block = block.child(line_row);
                }
                if !parsed.classifiers.is_empty() {
                    let mut cl_row = div()
                        .mt(px(6.))
                        .pt(px(10.))
                        .border_t_1()
                        .border_color(rgb(theme.line_soft))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .mr(px(2.))
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme.muted))
                                .child("Classifiers"),
                        );
                    for (idx, cl) in parsed.classifiers.iter().enumerate() {
                        let target = cl.simplified.clone();
                        cl_row = cl_row.child(
                            div()
                                .id(("classifier", idx))
                                .px(px(9.))
                                .py(px(3.))
                                .rounded(px(7.))
                                .border_1()
                                .border_color(rgb(if colorful {
                                    theme.classifier_border
                                } else {
                                    theme.line
                                }))
                                .bg(rgb(if colorful {
                                    theme.classifier_bg
                                } else {
                                    theme.panel
                                }))
                                .cursor_pointer()
                                .flex()
                                .items_baseline()
                                .gap(px(5.))
                                .hover(move |s| {
                                    s.bg(rgb(if colorful {
                                        theme.classifier_hover_bg
                                    } else {
                                        theme.track
                                    }))
                                    .border_color(rgb(
                                        if colorful {
                                            theme.classifier_hover_border
                                        } else {
                                            theme.line_strong
                                        },
                                    ))
                                })
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(theme.ink))
                                        .child(cl.simplified.clone()),
                                )
                                .when(!cl.reading.is_empty(), |chip| {
                                    chip.child(pinyin_row(&cl.reading, tone_colors, dark, 11.5))
                                })
                                .on_click(cx.listener(move |desk, _, window, cx| {
                                    desk.jump_to_term(&target, window, cx);
                                })),
                        );
                    }
                    block = block.child(cl_row);
                }
                block
            } else {
                let mut block = div().pt(px(12.)).flex().flex_col().gap(px(9.));
                for (num, sense) in entry.definitions().enumerate() {
                    let parsed = content::parse_ecdict_sense(sense);
                    let mut row = div().flex().items_start().gap(px(10.)).child(
                        div()
                            .mt(px(2.))
                            .size(px(20.))
                            .flex_none()
                            .rounded_full()
                            .bg(rgb(theme.surface_muted))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.muted))
                            .child(format!("{}", num + 1)),
                    );

                    let mut content_row = div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.));
                    if let Some(pos) = parsed.pos {
                        let style = content::pos_style(&pos, colorful, dark);
                        content_row = content_row.child(badge_pill(pos, style));
                    }
                    for domain in parsed.domains {
                        let style = content::domain_style(&domain, colorful, dark);
                        content_row = content_row.child(badge_pill(domain, style));
                    }
                    content_row = content_row.child(
                        div()
                            .flex_1()
                            .min_w(px(180.))
                            .text_size(px(body_px))
                            .line_height(px(line_px))
                            .text_color(rgb(theme.ink))
                            .child(parsed.text),
                    );
                    row = row.child(content_row);
                    block = block.child(row);
                }
                block
            };

            let mut forms = div().pt(px(10.)).flex().flex_wrap().gap(px(8.));
            for (idx, (caption, value)) in fields.iter().enumerate() {
                let is_pinyin = *caption == "Pinyin";
                let clickable = !is_pinyin
                    && *value != entry.headword.as_str()
                    && entry.source != lexicon::Source::Cedict;
                let target = (*value).to_owned();
                let mut card = div()
                    .id(("word-form", idx))
                    .min_w(px(116.))
                    .px(px(11.))
                    .py(px(7.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(theme.line))
                    .bg(rgb(theme.panel))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme.muted))
                            .child(*caption),
                    );
                if is_pinyin && entry.source == lexicon::Source::Cedict {
                    card = card.child(pinyin_row(&entry.reading, tone_colors, dark, 13.5));
                } else {
                    card = card.child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if clickable && colorful {
                                theme.link_fg
                            } else {
                                theme.ink
                            }))
                            .child((*value).to_owned()),
                    );
                }
                if clickable {
                    card = card
                        .cursor_pointer()
                        .hover(move |s| {
                            s.bg(rgb(if colorful {
                                theme.form_hover_bg
                            } else {
                                theme.track
                            }))
                            .border_color(rgb(if colorful {
                                theme.form_hover_border
                            } else {
                                theme.line_strong
                            }))
                        })
                        .on_click(cx.listener(move |desk, _, window, cx| {
                            desk.jump_to_term(&target, window, cx);
                        }));
                }
                forms = forms.child(card);
            }

            body = body
                .child(if multi_section {
                    self.section(0, SECTIONS[0], meanings, theme, cx)
                } else {
                    meanings.px(px(26.)).max_w(px(780.))
                })
                .when(has_forms, |body| {
                    body.child(self.section(1, SECTIONS[1], forms, theme, cx))
                });
            if !samples.is_empty() {
                let mut sentences = div().pt(px(10.)).flex().flex_col().gap(px(8.));
                let (card_bg, card_border, accent_bar) = if colorful {
                    (theme.example_bg, theme.example_border, theme.example_bar)
                } else {
                    (theme.panel, theme.line, theme.dim)
                };
                for &(primary, translation) in samples {
                    let runs = content::highlight_term(primary, &entry.headword, colorful, dark);
                    sentences = sentences.child(
                        div()
                            .px(px(13.))
                            .py(px(10.))
                            .rounded(px(8.))
                            .bg(rgb(card_bg))
                            .border_1()
                            .border_color(rgb(card_border))
                            .flex()
                            .items_stretch()
                            .gap(px(10.))
                            .child(
                                div()
                                    .w(px(2.5))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(rgb(accent_bar)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(body_px))
                                            .line_height(px(line_px))
                                            .text_color(rgb(theme.ink))
                                            .child(StyledText::new(primary).with_highlights(runs)),
                                    )
                                    .child(
                                        div()
                                            .mt(px(3.))
                                            .text_size(px((body_px - 1.0).max(12.0)))
                                            .line_height(px((line_px - 2.0).max(18.0)))
                                            .text_color(rgb(theme.example_translation))
                                            .child(translation),
                                    ),
                            ),
                    );
                }
                body = body.child(self.section(2, SECTIONS[2], sentences, theme, cx));
            }
            body = body.child(
                div()
                    .px(px(26.))
                    .pt(px(10.))
                    .pb(px(24.))
                    .max_w(px(780.))
                    .text_size(px(11.5))
                    .text_color(rgb(theme.dim))
                    .child(format!("Source · {}", entry.citation())),
            );
        } else if review
            && self.due_only
            && let Some(next) = self.next_due()
        {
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
                    .px(px(30.))
                    .pt(px(56.))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(440.))
                            .p(px(28.))
                            .rounded(px(14.))
                            .border_1()
                            .border_color(rgb(theme.line))
                            .bg(rgb(theme.card))
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(10.))
                            .child(badge_pill(
                                format!("Next review {when}"),
                                if colorful {
                                    PillStyle::new(theme.sage_bg, theme.sage_border, theme.sage_fg)
                                } else {
                                    PillStyle::mono(dark)
                                },
                            ))
                            .child(
                                div()
                                    .text_size(px(20.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(theme.ink_heading))
                                    .child("All caught up"),
                            )
                            .child(
                                div()
                                    .text_center()
                                    .text_size(px(13.))
                                    .line_height(px(20.))
                                    .text_color(rgb(theme.muted))
                                    .child("You can still review every saved word in Free practice without changing due dates."),
                            )
                            .child(
                                primary_button("caught-up-practice", theme)
                                    .mt(px(6.))
                                    .child("Practice all")
                                    .on_click(cx.listener(|desk, _, _, cx| {
                                        desk.due_only = false;
                                        desk.navigate(Page::Review, cx);
                                    })),
                            ),
                    ),
            );
        } else if self.page == Page::Search && self.field.read(cx).query().trim().is_empty() {
            let mod_key = if cfg!(target_os = "macos") {
                "⌘"
            } else {
                "Ctrl+"
            };
            let hint_chip = |key: String, label: &'static str| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .px(px(6.5))
                            .py(px(2.))
                            .rounded(px(5.))
                            .bg(rgb(theme.surface_muted))
                            .border_1()
                            .border_color(rgb(theme.line))
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme.ink_secondary))
                            .child(key),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(theme.muted))
                            .child(label),
                    )
            };
            body = body.child(
                div().px(px(30.)).pt(px(136.)).flex().justify_center().child(
                    div()
                        .w_full()
                        .max_w(px(520.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(10.))
                        .child(img(navigation::LOGO.clone()).size(px(36.)))
                        .child(
                            div()
                                .mt(px(4.))
                                .font_family(heading_font())
                                .text_size(px(21.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(theme.ink_heading))
                                .child("Look up a word"),
                        )
                        .child(
                            div()
                                .text_center()
                                .text_size(px(13.))
                                .line_height(px(20.))
                                .text_color(rgb(theme.muted))
                                .child(
                                    "Search English, Chinese characters, pinyin, or any linked dictionary.",
                                ),
                        )
                        .child(
                            div()
                                .mt(px(10.))
                                .flex()
                                .flex_wrap()
                                .justify_center()
                                .gap(px(14.))
                                .child(hint_chip(format!("{mod_key}K"), "Search"))
                                .child(hint_chip(format!("{mod_key}Shift+L"), "Clipboard"))
                                .child(hint_chip(format!("{mod_key}Shift+H"), "Hover lookup")),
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
                    "Reimport their dictionaries from Dictionaries to read them again.",
                ),
                _ => (
                    "No saved words yet",
                    "Choose Save word on any dictionary entry to build your word book and flashcards.",
                ),
            };
            body = body.child(
                div().px(px(30.)).pt(px(56.)).flex().justify_center().child(
                    div()
                        .w_full()
                        .max_w(px(420.))
                        .p(px(28.))
                        .rounded(px(14.))
                        .border_1()
                        .border_color(rgb(theme.line))
                        .bg(rgb(theme.card))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .size(px(40.))
                                .rounded_full()
                                .bg(rgb(theme.surface_muted))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon!("search", 18., theme.muted)),
                        )
                        .child(
                            div()
                                .mt(px(4.))
                                .text_size(px(17.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme.ink_heading))
                                .child(headline),
                        )
                        .child(
                            div()
                                .text_center()
                                .text_size(px(13.))
                                .line_height(px(20.))
                                .text_color(rgb(theme.muted))
                                .child(detail),
                        )
                        .when(self.page != Page::Search, |panel| {
                            panel.child(
                                primary_button("empty-lookup", theme)
                                    .mt(px(8.))
                                    .child("Find a word")
                                    .on_click(cx.listener(|desk, _, window, cx| {
                                        desk.focus_search(window, cx);
                                    })),
                            )
                        }),
                ),
            );
        }

        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .when(
                review && (!self.hits.is_empty() || self.next_due().is_some()),
                |pane| {
                    pane.child(
                        div()
                            .px(px(28.))
                            .py(px(9.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .border_b_1()
                            .border_color(rgb(theme.line))
                            .bg(rgb(theme.panel))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(badge_pill(
                                        if self.due_only {
                                            "Due review"
                                        } else {
                                            "Free practice"
                                        },
                                        if colorful {
                                            if self.due_only {
                                                PillStyle::new(
                                                    theme.terracotta_bg,
                                                    theme.terracotta_border,
                                                    theme.terracotta_fg,
                                                )
                                            } else {
                                                PillStyle::new(
                                                    theme.sage_bg,
                                                    theme.sage_border,
                                                    theme.sage_fg,
                                                )
                                            }
                                        } else {
                                            PillStyle::mono(dark)
                                        },
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(rgb(theme.muted))
                                            .child(if self.due_only {
                                                format!("{} remaining", self.hits.len())
                                            } else {
                                                format!(
                                                    "{} of {}",
                                                    self.cursor + 1,
                                                    self.hits.len()
                                                )
                                            }),
                                    ),
                            )
                            .child(
                                button("switch-practice", theme)
                                    .h(px(26.))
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
                },
            )
            .when(!self.suggestions.is_empty(), |pane| {
                let (bg, border, chip_bg, chip_border, chip_fg, chip_hover) = if colorful {
                    (
                        theme.suggestion_bg,
                        theme.suggestion_border,
                        theme.suggestion_chip_bg,
                        theme.suggestion_chip_border,
                        theme.suggestion_chip_fg,
                        theme.suggestion_chip_hover,
                    )
                } else {
                    (
                        theme.panel,
                        theme.line,
                        theme.card,
                        theme.line_strong,
                        theme.ink_secondary,
                        theme.track,
                    )
                };
                let mut row = div()
                    .px(px(28.))
                    .py(px(9.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .bg(rgb(bg))
                    .border_b_1()
                    .border_color(rgb(border))
                    .text_size(px(12.5));
                if self.correction_preview {
                    row = row
                        .child(
                            div()
                                .text_color(rgb(theme.ink_secondary))
                                .child(format!("Showing results for “{}”", self.suggestions[0])),
                        )
                        .child(
                            button("literal-spelling", theme)
                                .h(px(25.))
                                .child("Search as typed")
                                .on_click(cx.listener(|desk, _, _, cx| {
                                    desk.correction_preview = false;
                                    desk.hits.clear();
                                    desk.cursor = 0;
                                    desk.article_scroll.set_offset(Point::default());
                                    cx.notify();
                                })),
                        );
                } else {
                    row = row.child(div().text_color(rgb(theme.muted)).child("Did you mean:"));
                    for (index, word) in self.suggestions.iter().enumerate() {
                        let query = word.to_string();
                        row = row.child(
                            div()
                                .id(("suggestion", index))
                                .role(Role::Button)
                                .cursor_pointer()
                                .px(px(9.))
                                .py(px(2.))
                                .rounded_full()
                                .border_1()
                                .border_color(rgb(chip_border))
                                .bg(rgb(chip_bg))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(chip_fg))
                                .hover(move |s| s.bg(rgb(chip_hover)))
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
                }
                pane.child(row)
            })
            .child(body)
            .when(review, |pane| {
                pane.children(
                    self.hits
                        .get(self.cursor)
                        .map(|&id| self.review_controls(id, theme, cx)),
                )
            })
    }

    fn settings_view(&self, theme: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let state = cx.global::<desktop::Desktop>();
        let prefs = &self.library.prefs;
        let colorful = prefs.colorful_content;
        let dark = theme.dark;
        let surface = if cfg!(target_os = "macos") {
            "menu bar"
        } else {
            "system tray"
        };
        let startup = if desktop::available(cx) {
            format!("Start quietly in the {surface} when you sign in.")
        } else {
            "Open the dictionary window when you sign in.".into()
        };
        let closing = if desktop::available(cx) {
            format!(
                "Closing the window leaves Leafdict in the {surface}. Choose Open Leafdict to return or Quit Leafdict to exit."
            )
        } else {
            "No system tray is available on this desktop. Closing the window quits Leafdict.".into()
        };

        let switch_track = |on: bool| {
            div()
                .w(px(36.))
                .h(px(21.))
                .p(px(2.5))
                .flex_none()
                .flex()
                .items_center()
                .rounded_full()
                .bg(rgb(if on {
                    if colorful {
                        theme.switch_on
                    } else {
                        theme.switch_on_mono
                    }
                } else {
                    theme.switch_off
                }))
                .when(on, |switch| switch.justify_end())
                .child(
                    div()
                        .size(px(16.))
                        .rounded_full()
                        .bg(rgb(theme.switch_knob))
                        .when(!dark, |k| k.shadow_xs()),
                )
        };

        let section_card = |title: &'static str| {
            div().flex().flex_col().gap(px(7.)).child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.muted))
                    .child(title),
            )
        };

        let mod_key = if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl+"
        };
        let hover_status = hover::status(cx);
        let shortcuts = [
            (format!("{mod_key}K"), "Search dictionary"),
            (format!("{mod_key}1–5"), "Switch sidebar view"),
            (format!("{mod_key}[ / ]"), "Back / Forward"),
            (format!("{mod_key}S"), "Save or unsave word"),
            (format!("{mod_key}Shift+L"), "Look up clipboard"),
            (format!("{mod_key}Shift+H"), "Toggle hover-to-lookup"),
            (format!("{mod_key},"), "Open Settings"),
        ];
        let mut shortcut_grid = div().flex().flex_wrap().gap(px(10.));
        for (keys, desc) in shortcuts {
            shortcut_grid = shortcut_grid.child(
                div()
                    .w(px(268.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .py(px(3.))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(theme.ink))
                            .child(desc),
                    )
                    .child(
                        div()
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(5.))
                            .bg(rgb(theme.card))
                            .border_1()
                            .border_color(rgb(theme.line_strong))
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme.ink_secondary))
                            .child(keys),
                    ),
            );
        }

        let mut theme_bar = div()
            .flex()
            .p(px(2.))
            .rounded(px(8.))
            .bg(rgb(theme.track))
            .gap(px(2.));
        for (option, id) in [
            (ThemeMode::System, "theme-system"),
            (ThemeMode::Light, "theme-light"),
            (ThemeMode::Dark, "theme-dark"),
        ] {
            let active = prefs.theme == option;
            theme_bar = theme_bar.child(
                div()
                    .id(id)
                    .px(px(10.))
                    .h(px(24.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .text_size(px(12.))
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(rgb(if active { theme.ink } else { theme.muted }))
                    .when(active, |tab| {
                        tab.bg(rgb(theme.track_active))
                            .border_1()
                            .border_color(rgb(theme.track_active_border))
                            .when(!dark, |t| t.shadow_xs())
                    })
                    .on_click(cx.listener(move |desk, _, _, cx| {
                        desk.library.prefs.theme = option;
                        desk.persist();
                        hover::sync_prefs(&desk.library.prefs, cx);
                        cx.notify();
                    }))
                    .child(option.label()),
            );
        }

        let mut trigger_bar = div()
            .flex()
            .p(px(2.))
            .rounded(px(8.))
            .bg(rgb(theme.track))
            .gap(px(2.));
        for (option, id) in [
            (HoverTrigger::Auto, "hover-trigger-auto"),
            (HoverTrigger::Ctrl, "hover-trigger-ctrl"),
            (HoverTrigger::Alt, "hover-trigger-alt"),
            (HoverTrigger::Shift, "hover-trigger-shift"),
        ] {
            let active = prefs.hover_trigger == option;
            trigger_bar = trigger_bar.child(
                div()
                    .id(id)
                    .px(px(9.))
                    .h(px(24.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .text_size(px(11.5))
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(rgb(if active { theme.ink } else { theme.muted }))
                    .when(active, |tab| {
                        tab.bg(rgb(theme.track_active))
                            .border_1()
                            .border_color(rgb(theme.track_active_border))
                            .when(!dark, |t| t.shadow_xs())
                    })
                    .on_click(cx.listener(move |desk, _, _, cx| {
                        desk.library.prefs.hover_trigger = option;
                        desk.persist();
                        hover::sync_prefs(&desk.library.prefs, cx);
                        cx.notify();
                    }))
                    .child(option.label()),
            );
        }

        let (hover_badge_label, hover_badge_style, hover_dot_color) = if !hover_status.supported {
            ("Unavailable", PillStyle::mono(dark), theme.dim)
        } else if !prefs.hover_lookup {
            ("Off", PillStyle::mono(dark), theme.dim)
        } else if hover_status.needs_permission {
            (
                "Permission needed",
                PillStyle::new(theme.danger_bg, theme.danger_border, theme.danger_fg),
                theme.note_accent,
            )
        } else if hover_status.ready {
            (
                "Active",
                PillStyle::new(theme.sage_bg, theme.sage_border, theme.sage_fg),
                theme.brand_dot,
            )
        } else {
            (
                "Waiting",
                PillStyle::new(
                    theme.terracotta_bg,
                    theme.terracotta_border,
                    theme.terracotta_fg,
                ),
                theme.star_active,
            )
        };

        let mut scale_bar = div()
            .flex()
            .p(px(2.))
            .rounded(px(8.))
            .bg(rgb(theme.track))
            .gap(px(2.));
        for (option, id, label) in [
            (TextScale::Compact, "scale-compact", "Compact"),
            (TextScale::Standard, "scale-standard", "Standard"),
            (TextScale::Large, "scale-large", "Large"),
        ] {
            let active = prefs.text_scale == option;
            scale_bar = scale_bar.child(
                div()
                    .id(id)
                    .px(px(10.))
                    .h(px(24.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .text_size(px(12.))
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(rgb(if active { theme.ink } else { theme.muted }))
                    .when(active, |tab| {
                        tab.bg(rgb(theme.track_active))
                            .border_1()
                            .border_color(rgb(theme.track_active_border))
                            .when(!dark, |t| t.shadow_xs())
                    })
                    .on_click(cx.listener(move |desk, _, _, cx| {
                        desk.library.prefs.text_scale = option;
                        desk.persist();
                        hover::sync_prefs(&desk.library.prefs, cx);
                        cx.notify();
                    }))
                    .child(label),
            );
        }

        let content = div()
            .flex()
            .flex_col()
            .px(px(30.))
            .py(px(20.))
            .max_w(px(680.))
            .gap(px(14.))
            .child(
                div()
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_family(heading_font())
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(theme.ink_heading))
                            .child("Settings"),
                    )
                    .child(
                        div()
                            .mt(px(3.))
                            .text_size(px(12.5))
                            .text_color(rgb(theme.muted))
                            .child(
                                "Customize appearance, hover lookup, reading colors, and desktop behavior.",
                            ),
                    ),
            )
            .child(
                section_card("HOVER-TO-LOOKUP").child(
                    div()
                        .rounded(px(10.))
                        .border_1()
                        .border_color(rgb(theme.line))
                        .bg(rgb(theme.panel))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .id("toggle-hover-lookup")
                                .role(Role::Switch)
                                .aria_label("Hover-to-lookup")
                                .aria_toggled((prefs.hover_lookup && hover_status.supported).into())
                                .when(hover_status.supported, |row| row.cursor_pointer())
                                .px(px(15.))
                                .py(px(10.))
                                .border_b_1()
                                .border_color(rgb(theme.line_soft))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(14.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .items_center()
                                                .gap(px(7.))
                                                .child(
                                                    div()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_size(px(13.5))
                                                        .child("Hover-to-lookup"),
                                                )
                                                .child(badge_pill(
                                                    hover_badge_label,
                                                    hover_badge_style,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .mt(px(3.))
                                                .text_size(px(12.))
                                                .text_color(rgb(theme.muted))
                                                .child("Show a floating definition card when pointing at English or Chinese words in other apps."),
                                        ),
                                )
                                .child(switch_track(prefs.hover_lookup && hover_status.supported))
                                .when(hover_status.supported, |row| {
                                    row.on_click(cx.listener(|desk, _, _, cx| {
                                        desk.library.prefs.hover_lookup =
                                            !desk.library.prefs.hover_lookup;
                                        desk.persist();
                                        hover::sync_prefs(&desk.library.prefs, cx);
                                        cx.notify();
                                    }))
                                }),
                        )
                        .child(
                            div()
                                .px(px(15.))
                                .py(px(10.))
                                .border_b_1()
                                .border_color(rgb(theme.line_soft))
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(200.))
                                        .child(
                                            div()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_size(px(13.5))
                                                .child("Trigger"),
                                        )
                                        .child(
                                            div()
                                                .mt(px(2.))
                                                .text_size(px(12.))
                                                .text_color(rgb(theme.muted))
                                                .child(prefs.hover_trigger.summary()),
                                        ),
                                )
                                .child(trigger_bar),
                        )
                        .child(
                            div()
                                .px(px(15.))
                                .py(px(9.))
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(220.))
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .size(px(7.))
                                                .flex_none()
                                                .rounded_full()
                                                .bg(rgb(hover_dot_color)),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .line_height(px(17.5))
                                                .text_color(rgb(theme.muted))
                                                .child(hover_status.summary.clone()),
                                        ),
                                )
                                .when(hover_status.needs_permission, |row| {
                                    row.child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(
                                                primary_button("grant-accessibility", theme)
                                                    .h(px(26.))
                                                    .child("Grant access…")
                                                    .on_click(|_, _, cx| {
                                                        hover::request_permission(cx);
                                                    }),
                                            )
                                            .child(
                                                button("refresh-accessibility", theme)
                                                    .h(px(26.))
                                                    .child("Refresh")
                                                    .on_click(|_, _, cx| {
                                                        hover::refresh_status(cx);
                                                    }),
                                            ),
                                    )
                                })
                                .when(
                                    hover_status.supported
                                        && !hover_status.ready
                                        && !hover_status.needs_permission,
                                    |row| {
                                        row.child(
                                            button("recheck-hover-bus", theme)
                                                .h(px(26.))
                                                .child("Recheck")
                                                .on_click(|_, _, cx| {
                                                    hover::refresh_status(cx);
                                                }),
                                        )
                                    },
                                ),
                        ),
                ),
            )
            .child(
                section_card("APPEARANCE & READING").child(
                    div()
                        .rounded(px(10.))
                        .border_1()
                        .border_color(rgb(theme.line))
                        .bg(rgb(theme.panel))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .px(px(15.))
                                .py(px(10.))
                                .border_b_1()
                                .border_color(rgb(theme.line_soft))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(14.))
                                .child(
                                    div()
                                        .flex_1()
                                        .child(
                                            div()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_size(px(13.5))
                                                .child("Appearance"),
                                        )
                                        .child(
                                            div()
                                                .mt(px(2.))
                                                .text_size(px(12.))
                                                .text_color(rgb(theme.muted))
                                                .child("Match your system theme, or keep warm parchment Light or Night Botanical Dark."),
                                        ),
                                )
                                .child(theme_bar),
                        )
                        .child(
                            div()
                                .id("toggle-colorful")
                                .role(Role::Switch)
                                .aria_label("Colorful dictionary content")
                                .aria_toggled(prefs.colorful_content.into())
                                .cursor_pointer()
                                .px(px(15.))
                                .py(px(10.))
                                .border_b_1()
                                .border_color(rgb(theme.line_soft))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(14.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .items_center()
                                                .gap(px(6.))
                                                .child(
                                                    div()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_size(px(13.5))
                                                        .child("Colorful dictionary content"),
                                                )
                                                .child(badge_pill(
                                                    "n.",
                                                    content::pos_style(
                                                        "n.",
                                                        prefs.colorful_content,
                                                        dark,
                                                    ),
                                                ))
                                                .child(badge_pill(
                                                    "vt.",
                                                    content::pos_style(
                                                        "vt.",
                                                        prefs.colorful_content,
                                                        dark,
                                                    ),
                                                ))
                                                .child(badge_pill(
                                                    "a.",
                                                    content::pos_style(
                                                        "a.",
                                                        prefs.colorful_content,
                                                        dark,
                                                    ),
                                                ))
                                                .child(badge_pill(
                                                    "计",
                                                    content::domain_style(
                                                        "计",
                                                        prefs.colorful_content,
                                                        dark,
                                                    ),
                                                )),
                                        )
                                        .child(
                                            div()
                                                .mt(px(3.))
                                                .text_size(px(12.))
                                                .text_color(rgb(theme.muted))
                                                .child("Color-code parts of speech, subject chips, register tags, and highlights."),
                                        ),
                                )
                                .child(switch_track(prefs.colorful_content))
                                .on_click(cx.listener(|desk, _, _, cx| {
                                    desk.library.prefs.colorful_content =
                                        !desk.library.prefs.colorful_content;
                                    desk.persist();
                                    hover::sync_prefs(&desk.library.prefs, cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("toggle-tone-colors")
                                .role(Role::Switch)
                                .aria_label("Tone-colored pinyin")
                                .aria_toggled(prefs.tone_colors.into())
                                .cursor_pointer()
                                .px(px(15.))
                                .py(px(10.))
                                .border_b_1()
                                .border_color(rgb(theme.line_soft))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(14.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .items_center()
                                                .gap(px(8.))
                                                .child(
                                                    div()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_size(px(13.5))
                                                        .child("Tone-colored pinyin"),
                                                )
                                                .child(
                                                    div()
                                                        .px(px(8.))
                                                        .py(px(2.))
                                                        .rounded(px(6.))
                                                        .bg(rgb(theme.card))
                                                        .border_1()
                                                        .border_color(rgb(theme.line))
                                                        .child(pinyin_row(
                                                            "ma1 ma2 ma3 ma4 ma5",
                                                            prefs.tone_colors,
                                                            dark,
                                                            12.5,
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .mt(px(3.))
                                                .text_size(px(12.))
                                                .text_color(rgb(theme.muted))
                                                .child("Highlight Mandarin tones in pinyin readings and cross-references."),
                                        ),
                                )
                                .child(switch_track(prefs.tone_colors))
                                .on_click(cx.listener(|desk, _, _, cx| {
                                    desk.library.prefs.tone_colors =
                                        !desk.library.prefs.tone_colors;
                                    desk.persist();
                                    hover::sync_prefs(&desk.library.prefs, cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .px(px(15.))
                                .py(px(10.))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(14.))
                                .child(
                                    div()
                                        .flex_1()
                                        .child(
                                            div()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_size(px(13.5))
                                                .child("Article text size"),
                                        )
                                        .child(
                                            div()
                                                .mt(px(2.))
                                                .text_size(px(12.))
                                                .text_color(rgb(theme.muted))
                                                .child("Adjust definition and article reading size."),
                                        ),
                                )
                                .child(scale_bar),
                        ),
                ),
            )
            .child(
                section_card("DESKTOP & STARTUP").child(
                    div()
                        .rounded(px(10.))
                        .border_1()
                        .border_color(rgb(theme.line))
                        .bg(rgb(theme.panel))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .id("launch-at-login")
                                .role(Role::Switch)
                                .aria_label("Launch at login")
                                .aria_toggled(state.login.into())
                                .aria_description(startup.clone())
                                .cursor_pointer()
                                .px(px(15.))
                                .py(px(10.))
                                .border_b_1()
                                .border_color(rgb(theme.line_soft))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(14.))
                                .child(
                                    div()
                                        .flex_1()
                                        .child(
                                            div()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_size(px(13.5))
                                                .child("Launch at login"),
                                        )
                                        .child(
                                            div()
                                                .mt(px(2.))
                                                .text_size(px(12.))
                                                .text_color(rgb(theme.muted))
                                                .child(startup),
                                        ),
                                )
                                .child(switch_track(state.login))
                                .on_click(|_, _, cx| {
                                    desktop::toggle(cx);
                                }),
                        )
                        .when_some(state.error.clone(), |card, error| {
                            card.child(
                                div()
                                    .px(px(15.))
                                    .py(px(8.))
                                    .bg(rgb(theme.danger_bg))
                                    .text_size(px(12.))
                                    .text_color(rgb(theme.danger_fg))
                                    .child(format!("Login setting: {error}")),
                            )
                        })
                        .child(
                            div()
                                .px(px(15.))
                                .py(px(9.))
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_size(px(13.))
                                        .child("Window behavior"),
                                )
                                .child(
                                    div()
                                        .mt(px(2.))
                                        .text_size(px(12.))
                                        .line_height(px(18.))
                                        .text_color(rgb(theme.muted))
                                        .child(closing),
                                ),
                        ),
                ),
            )
            .child(
                section_card("KEYBOARD SHORTCUTS").child(
                    div()
                        .rounded(px(10.))
                        .border_1()
                        .border_color(rgb(theme.line))
                        .bg(rgb(theme.panel))
                        .px(px(15.))
                        .py(px(11.))
                        .child(shortcut_grid),
                ),
            );

        div()
            .id("settings-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .scrollbar_color(rgb(theme.scrollbar))
            .bg(rgb(theme.paper))
            .child(content)
    }
}

impl Render for Desk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::resolve(self.library.prefs.theme, window.appearance());
        window.set_appearance_override(Some(theme.window_appearance()));
        let radius = px(0.);
        if cx.compositor_name() == "Wayland" {
            window.set_client_corner_radii(Corners::all(radius));
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme.paper))
            .when(cfg!(target_os = "linux"), |root| {
                root.font_family("DejaVu Sans")
            })
            .text_color(rgb(theme.ink))
            .text_size(px(13.))
            .key_context(match self.page {
                Page::Search | Page::Saved | Page::History => "Leafdict ResultList",
                Page::Review if self.revealed && self.due_only => "Leafdict GradeCard",
                Page::Review if !self.revealed && !self.hits.is_empty() => "Leafdict ReviewFront",
                Page::Settings => "Leafdict DesktopSettings",
                _ => "Leafdict",
            })
            .track_focus(&self.focus)
            .on_action(cx.listener(|desk, _: &ShowDictionary, window, cx| {
                desk.show_page(Page::Search, window, cx)
            }))
            .on_action(cx.listener(|desk, _: &ShowWordBook, window, cx| {
                desk.show_page(Page::Saved, window, cx)
            }))
            .on_action(cx.listener(|desk, _: &ShowFlashcards, window, cx| {
                desk.show_page(Page::Review, window, cx)
            }))
            .on_action(cx.listener(|desk, _: &ShowHistory, window, cx| {
                desk.show_page(Page::History, window, cx)
            }))
            .on_action(cx.listener(|desk, _: &ShowDictionaries, window, cx| {
                desk.show_page(Page::Dictionaries, window, cx)
            }))
            .on_action(cx.listener(|desk, _: &ShowSettings, window, cx| {
                desk.show_page(Page::Settings, window, cx)
            }))
            .on_action(cx.listener(|desk, _: &GoBack, window, cx| desk.go_back(window, cx)))
            .on_action(cx.listener(|desk, _: &GoForward, window, cx| desk.go_forward(window, cx)))
            .on_action(cx.listener(|desk, _: &ToggleSave, _, cx| {
                if matches!(desk.page, Page::Search | Page::Saved | Page::History) {
                    desk.toggle(cx);
                }
            }))
            .on_action(cx.listener(|desk, _: &GradeAgain, _, cx| desk.grade(false, cx)))
            .on_action(cx.listener(|desk, _: &GradeRemembered, _, cx| desk.grade(true, cx)))
            .on_action(cx.listener(|desk, _: &QuitLeafdict, _, cx| {
                desk.finish_note(cx);
                cx.quit();
            }))
            .on_mouse_move(cx.listener(|desk, event: &MouseMoveEvent, window, cx| {
                if let Some(origin) = desk.title_drag_origin {
                    if event.pressed_button != Some(MouseButton::Left) {
                        desk.title_drag_origin = None;
                    } else if (event.position - origin).magnitude() >= 3.0 {
                        desk.title_drag_origin = None;
                        window.start_window_move();
                    }
                }
                if desk.resizing {
                    if event.pressed_button == Some(MouseButton::Left) {
                        desk.sidebar_width = Some(event.position.x.clamp(
                            px(164.),
                            (window.viewport_size().width - px(400.)).clamp(px(164.), px(320.)),
                        ));
                    } else {
                        desk.resizing = false;
                    }
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|desk, _, _, _| {
                    desk.title_drag_origin = None;
                    desk.resizing = false;
                }),
            )
            .on_action(cx.listener(|desk, _: &LookupClipboard, window, cx| {
                desk.open_request(quick_lookup::Request::Clipboard, window, cx)
            }))
            .on_action(cx.listener(|desk, _: &ToggleHoverLookup, _, cx| {
                desk.library.prefs.hover_lookup = !desk.library.prefs.hover_lookup;
                desk.persist();
                hover::sync_prefs(&desk.library.prefs, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|desk, _: &Find, window, cx| {
                desk.focus_search(window, cx);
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
                    desk.browse_book(cx);
                } else if desk.page == Page::Settings {
                    desktop::toggle(cx);
                } else if desk.page == Page::Review {
                    desk.advance_card(cx)
                } else {
                    desk.select(desk.cursor, cx)
                }
            }))
            .child(self.title_bar(window, theme, cx, radius))
            .when_some(
                self.search_problem
                    .map(str::to_owned)
                    .or_else(|| self.notice.clone())
                    .or_else(|| self.warning.clone()),
                |desk, message| {
                    desk.child(
                        div()
                            .px(px(16.))
                            .py(px(7.))
                            .flex_none()
                            .flex()
                            .gap_2()
                            .items_center()
                            .border_b_1()
                            .border_color(rgb(theme.banner_border))
                            .bg(rgb(theme.banner_bg))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(12.))
                                    .text_color(rgb(theme.banner_fg))
                                    .child(message),
                            )
                            .child(
                                button("dismiss-message", theme)
                                    .h(px(24.))
                                    .child("Dismiss")
                                    .on_click(cx.listener(|desk, _, _, cx| {
                                        if desk.search_problem.take().is_none()
                                            && desk.notice.take().is_none()
                                        {
                                            desk.warning = None;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                },
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .rounded_bl(radius)
                    .rounded_br(radius)
                    .overflow_hidden()
                    .child(self.sidebar(window, theme, cx))
                    .child(
                        div()
                            .id("pane-divider")
                            .w(px(1.))
                            .h_full()
                            .flex_none()
                            .cursor(CursorStyle::ResizeColumn)
                            .bg(rgb(theme.line))
                            .hover(move |s| s.w(px(3.)).bg(rgb(theme.divider_hover)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|desk, event: &MouseDownEvent, _, cx| {
                                    desk.resizing = event.click_count == 1;
                                    if event.click_count == 2 {
                                        desk.sidebar_width = None;
                                    }
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .bg(rgb(theme.paper))
                            .when(self.page == Page::Settings, |pane| {
                                pane.child(self.settings_view(theme, cx))
                            })
                            .when(
                                !matches!(self.page, Page::Dictionaries | Page::Settings),
                                |pane| pane.child(self.reading_pane(theme, cx)),
                            )
                            .when(self.page == Page::Dictionaries, |pane| {
                                pane.child(self.catalog_view(theme, cx))
                            }),
                    ),
            )
            .children(chrome::resize_handles(window))
    }
}
