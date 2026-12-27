use crate::{
    article, content, lexicon,
    library::ReadingPrefs,
    mdict, speech,
    theme::{self, Theme},
};
use gpui::{prelude::*, *};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, LazyLock};

static POPUP_LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Svg,
        include_bytes!("../../assets/brand/leaf.svg").to_vec(),
    ))
});

fn heading_font() -> &'static str {
    if cfg!(target_os = "linux") {
        "DejaVu Serif"
    } else {
        "Georgia"
    }
}

macro_rules! popup_icon {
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

fn mini_pill(label: impl Into<SharedString>, style: content::PillStyle) -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(5.))
        .border_1()
        .border_color(rgb(style.border))
        .bg(rgb(style.bg))
        .text_size(px(10.5))
        .line_height(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(style.fg))
        .child(label.into())
}

fn mini_button(
    id: &'static str,
    bg: u32,
    border: u32,
    fg: u32,
    hover_bg: u32,
    hover_border: u32,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.))
        .px(px(8.5))
        .h(px(25.))
        .rounded(px(7.))
        .border_1()
        .bg(rgb(bg))
        .border_color(rgb(border))
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(fg))
        .hover(move |s| s.bg(rgb(hover_bg)).border_color(rgb(hover_border)))
}

#[derive(Clone)]
pub struct PopupEntry {
    pub key: SharedString,
    pub source: lexicon::Source,
    pub headword: SharedString,
    pub traditional: SharedString,
    pub reading: SharedString,
    pub senses: Vec<String>,
    pub forms: Vec<(&'static str, String)>,
    pub mdict_path: Option<PathBuf>,
    pub saved: bool,
}

impl PopupEntry {
    pub fn from_lex_entry(
        entry: &lexicon::Entry,
        saved: bool,
        mdict_path: Option<PathBuf>,
    ) -> Self {
        let senses = entry
            .definitions()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .take(8)
            .map(str::to_owned)
            .collect();
        let forms = entry
            .forms()
            .filter(|(label, form)| *label != "Base form" && !form.is_empty())
            .take(4)
            .map(|(label, form)| (label, form.to_owned()))
            .collect();
        Self {
            key: entry.key.clone(),
            source: entry.source.clone(),
            headword: entry.headword.clone(),
            traditional: entry.traditional.clone(),
            reading: entry.reading.clone(),
            senses,
            forms,
            mdict_path,
            saved,
        }
    }

    pub fn estimated_height(&self, multiple_sources: bool) -> f32 {
        let mut h = 108.0;
        if multiple_sources {
            h += 30.0;
        }
        if mdict::is_book(self.source.title()) {
            h += 156.0;
        } else {
            let rows = self.senses.len().clamp(1, 5) as f32;
            h += rows * 26.0 + 18.0;
            if !self.forms.is_empty() {
                h += 34.0;
            }
        }
        h.clamp(168.0, 336.0)
    }
}

pub struct HoverCard {
    query: String,
    entries: Vec<PopupEntry>,
    selected: usize,
    prefs: ReadingPrefs,
    speaking: bool,
    rich: Option<(SharedString, Rc<article::Article>)>,
    scroll: ScrollHandle,
}

impl HoverCard {
    pub fn new(query: String, entries: Vec<PopupEntry>, prefs: ReadingPrefs) -> Self {
        Self {
            query,
            entries,
            selected: 0,
            prefs,
            speaking: false,
            rich: None,
            scroll: ScrollHandle::new(),
        }
    }

    fn current(&self) -> Option<&PopupEntry> {
        self.entries.get(self.selected)
    }

    fn load_rich_if_needed(&mut self, cx: &mut Context<Self>) -> Option<Rc<article::Article>> {
        let entry = self.entries.get(self.selected)?;
        if !mdict::is_book(entry.source.title()) {
            self.rich = None;
            return None;
        }
        if let Some((key, art)) = &self.rich
            && key == &entry.key
        {
            return Some(art.clone());
        }
        let path = entry.mdict_path.clone()?;
        let word = entry.headword.clone();
        let pending = Rc::new(article::Article::message("Loading entry…".into()));
        self.rich = Some((entry.key.clone(), pending.clone()));
        let token = pending.clone();
        cx.spawn(async move |card, cx| {
            let loaded = cx
                .background_executor()
                .spawn(async move {
                    mdict::read_article(&path, &word).unwrap_or_else(|err| {
                        article::Article::message(format!("Could not read entry: {err}"))
                    })
                })
                .await;
            let _ = card.update(cx, |card, cx| {
                if let Some((_, current)) = &mut card.rich
                    && Rc::ptr_eq(current, &token)
                {
                    *current = Rc::new(loaded);
                    cx.notify();
                }
            });
        })
        .detach();
        Some(pending)
    }

    fn pronounce(&mut self, cx: &mut Context<Self>) {
        if self.speaking {
            return;
        }
        let Some(entry) = self.current() else {
            return;
        };
        let word = entry.headword.clone();
        let recording = self
            .rich
            .as_ref()
            .filter(|(k, _)| k == &entry.key)
            .and_then(|(_, art)| art.first_sound())
            .map(str::to_owned);
        let book = entry.mdict_path.clone();
        let player = cx.global::<speech::RecordingPlayer>().clone();
        self.speaking = true;
        cx.notify();
        cx.spawn(async move |card, cx| {
            let _ = cx
                .background_executor()
                .spawn(async move {
                    match (recording, book) {
                        (Some(key), Some(path)) => mdict::recording(&path, &key)
                            .map_err(|e| e.to_string())
                            .and_then(|data| player.play(data)),
                        _ => speech::speak(&word).map_err(|e| e.to_string()),
                    }
                })
                .await;
            let _ = card.update(cx, |card, cx| {
                card.speaking = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn toggle_save(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self.entries.get_mut(self.selected) else {
            return;
        };
        let key = entry.key.clone();
        let saved = super::toggle_saved_word(&key, cx);
        entry.saved = saved;
        cx.notify();
    }

    fn open_in_main(&self, window: &mut Window, cx: &mut Context<Self>) {
        let term = self
            .current()
            .map(|e| e.headword.to_string())
            .unwrap_or_else(|| self.query.clone());
        super::clear_popup_state(cx);
        window.remove_window();
        cx.defer(move |cx| super::open_in_main_window(&term, cx));
    }

    fn render_pinyin(&self, reading: &str, dark: bool) -> Div {
        let mut row = div().flex().flex_wrap().items_baseline().gap(px(3.5));
        for (syllable, tone) in lexicon::pinyin_syllables(reading) {
            row = row.child(
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(content::tone_color(tone, self.prefs.tone_colors, dark)))
                    .child(syllable),
            );
        }
        row
    }

    fn render_body(&mut self, theme: Theme, cx: &mut Context<Self>) -> Stateful<Div> {
        let rich = self.load_rich_if_needed(cx);
        let Some(entry) = self.entries.get(self.selected) else {
            return div().id("hover-card-body-empty");
        };
        let colorful = self.prefs.colorful_content;
        let tone_colors = self.prefs.tone_colors;
        let dark = theme.dark;

        let mut body = div()
            .id("hover-card-body")
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .scrollbar_color(rgb(theme.scrollbar))
            .flex_1()
            .min_h_0()
            .bg(rgb(theme.paper))
            .px(px(13.))
            .py(px(9.))
            .flex()
            .flex_col()
            .gap(px(6.));

        if let Some(article) = rich {
            let mut rendered_lines = 0usize;
            for block in &article.0 {
                if rendered_lines >= 10 {
                    break;
                }
                match block {
                    article::Block::Notice(text) => {
                        body = body.child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(theme.muted))
                                .child(text.clone()),
                        );
                        rendered_lines += 1;
                    }
                    article::Block::Divider(_) => {
                        body = body.child(div().my(px(2.)).h(px(1.)).w_full().bg(rgb(theme.line)));
                    }
                    article::Block::Text(text, runs, style) => {
                        let font_px = style
                            .font_size
                            .map(|s| (s - 1.5).clamp(11.0, 15.0))
                            .unwrap_or(12.5);
                        let adapted_runs: Vec<_> = if dark {
                            runs.iter()
                                .map(|(r, h)| {
                                    let mut h = *h;
                                    if let Some(bg) = h.background_color {
                                        h.background_color = Some(theme::adapt_mdict_bg(bg, true));
                                    }
                                    if let Some(fg) = h.color {
                                        h.color = Some(theme::adapt_mdict_fg(fg, true));
                                    }
                                    (r.clone(), h)
                                })
                                .collect()
                        } else {
                            runs.clone()
                        };
                        let styled = StyledText::new(text.clone()).with_highlights(adapted_runs);
                        let mut line = div()
                            .text_size(px(font_px))
                            .line_height(px(font_px * 1.48))
                            .text_color(rgb(theme.ink))
                            .child(styled);
                        if let Some(bg) = style.background {
                            line = line
                                .px(px(8.))
                                .py(px(5.))
                                .rounded(px(6.))
                                .bg(theme::adapt_mdict_bg(bg, dark));
                        }
                        if style.indent > 0 {
                            line = line.ml(px(f32::from(style.indent) * 10.));
                        }
                        body = body.child(line);
                        rendered_lines += 1;
                    }
                    article::Block::Picture(..) | article::Block::Sound(_) => {}
                }
            }
            return body;
        }

        match entry.source {
            lexicon::Source::Ecdict => {
                for raw in entry.senses.iter().take(6) {
                    let parsed = content::parse_ecdict_sense(raw);
                    let mut row = div().flex().items_start().gap(px(6.));
                    let mut chips = div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .pt(px(1.5))
                        .flex_none();
                    let mut has_chip = false;
                    if let Some(pos) = parsed.pos {
                        chips = chips.child(mini_pill(
                            pos.clone(),
                            content::pos_style(&pos, colorful, dark),
                        ));
                        has_chip = true;
                    }
                    for dom in parsed.domains.iter().take(2) {
                        chips = chips.child(mini_pill(
                            dom.clone(),
                            content::domain_style(dom, colorful, dark),
                        ));
                        has_chip = true;
                    }
                    if has_chip {
                        row = row.child(chips);
                    }
                    row = row.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .line_height(px(18.5))
                            .text_color(rgb(theme.ink))
                            .child(parsed.text),
                    );
                    body = body.child(row);
                }
                if !entry.forms.is_empty() {
                    let mut form_row = div()
                        .mt(px(2.))
                        .pt(px(5.))
                        .border_t_1()
                        .border_color(rgb(theme.line_soft))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(5.));
                    for (label, form) in &entry.forms {
                        form_row = form_row.child(
                            div()
                                .px(px(6.))
                                .py(px(1.))
                                .rounded(px(5.))
                                .bg(rgb(theme.surface_muted))
                                .border_1()
                                .border_color(rgb(theme.line))
                                .text_size(px(11.))
                                .text_color(rgb(theme.ink_secondary))
                                .child(format!("{label}: {form}")),
                        );
                    }
                    body = body.child(form_row);
                }
            }
            lexicon::Source::Cedict => {
                let parsed = content::parse_cedict_senses(entry.senses.iter().map(String::as_str));
                for (ix, sense) in parsed.senses.iter().take(5).enumerate() {
                    let mut row = div().flex().items_start().gap(px(6.));
                    row = row.child(
                        div()
                            .w(px(14.))
                            .flex_none()
                            .pt(px(1.))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if colorful {
                                theme.brand_dot
                            } else {
                                theme.muted
                            }))
                            .child(format!("{}.", ix + 1)),
                    );
                    let mut content_col = div().flex_1().min_w_0().flex().flex_col().gap(px(2.));
                    if !sense.tags.is_empty() {
                        let mut tag_row = div().flex().flex_wrap().gap(px(4.));
                        for tag in &sense.tags {
                            tag_row = tag_row.child(mini_pill(
                                tag.clone(),
                                content::register_style(tag, colorful, dark),
                            ));
                        }
                        content_col = content_col.child(tag_row);
                    }
                    let gloss =
                        content::format_cedict_gloss(&sense.body, colorful, tone_colors, dark);
                    let text_el: AnyElement = if gloss.runs.is_empty() {
                        gloss.text.into_any_element()
                    } else {
                        StyledText::new(gloss.text)
                            .with_highlights(gloss.runs)
                            .into_any_element()
                    };
                    content_col = content_col.child(
                        div()
                            .text_size(px(12.5))
                            .line_height(px(18.5))
                            .text_color(rgb(theme.ink))
                            .child(text_el),
                    );
                    body = body.child(row.child(content_col));
                }
                if !parsed.classifiers.is_empty() {
                    let mut cl_row = div()
                        .mt(px(2.))
                        .pt(px(5.))
                        .border_t_1()
                        .border_color(rgb(theme.line_soft))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(5.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme.muted))
                                .child("CL:"),
                        );
                    for cl in parsed.classifiers.iter().take(4) {
                        let label = if cl.reading.is_empty() {
                            cl.simplified.clone()
                        } else {
                            format!("{} {}", cl.simplified, lexicon::pronunciation(&cl.reading))
                        };
                        cl_row = cl_row.child(
                            div()
                                .px(px(6.))
                                .py(px(1.))
                                .rounded(px(5.))
                                .bg(rgb(if colorful {
                                    theme.classifier_bg
                                } else {
                                    theme.surface_muted
                                }))
                                .border_1()
                                .border_color(rgb(if colorful {
                                    theme.classifier_border
                                } else {
                                    theme.line
                                }))
                                .text_size(px(11.))
                                .text_color(rgb(if colorful {
                                    theme.sage_fg
                                } else {
                                    theme.ink_secondary
                                }))
                                .child(label),
                        );
                    }
                    body = body.child(cl_row);
                }
            }
            lexicon::Source::Imported(_) => {
                for raw in entry.senses.iter().take(6) {
                    body = body.child(
                        div()
                            .text_size(px(12.5))
                            .line_height(px(18.5))
                            .text_color(rgb(theme.ink))
                            .child(raw.clone()),
                    );
                }
            }
        }
        body
    }
}

impl Render for HoverCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::resolve(self.prefs.theme, window.appearance());
        window.set_appearance_override(Some(theme.window_appearance()));
        let Some(entry) = self.entries.get(self.selected).cloned() else {
            return div().size_full().bg(rgb(theme.paper)).into_any_element();
        };
        let colorful = self.prefs.colorful_content;
        let dark = theme.dark;
        let show_trad = entry.source == lexicon::Source::Cedict
            && !entry.traditional.is_empty()
            && entry.traditional != entry.headword;
        let src_style = content::source_style(&entry.source, colorful, dark);
        let multiple = self.entries.len() > 1;
        let saved = entry.saved;
        let speaking = self.speaking;

        let reading_el: Option<AnyElement> = if entry.reading.is_empty() {
            None
        } else if entry.source == lexicon::Source::Cedict {
            Some(self.render_pinyin(&entry.reading, dark).into_any_element())
        } else {
            Some(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(theme.muted))
                    .child(format!("/{}/", entry.reading.trim_matches('/')))
                    .into_any_element(),
            )
        };

        let header = div()
            .flex_none()
            .bg(rgb(theme.chrome))
            .border_b_1()
            .border_color(rgb(theme.line))
            .px(px(12.))
            .py(px(8.))
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_baseline()
                            .gap(px(7.))
                            .child(
                                div()
                                    .flex_none()
                                    .self_center()
                                    .child(img(POPUP_LOGO.clone()).size(px(16.))),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(18.))
                                    .line_height(px(22.))
                                    .font_weight(FontWeight::BOLD)
                                    .when(entry.headword.is_ascii(), |el| {
                                        el.font_family(heading_font())
                                    })
                                    .text_color(rgb(theme.ink_heading))
                                    .child(entry.headword.clone()),
                            )
                            .when(show_trad, |row| {
                                row.child(
                                    div()
                                        .flex_none()
                                        .text_size(px(13.))
                                        .text_color(rgb(theme.muted))
                                        .child(format!("({})", entry.traditional)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .child(mini_pill(entry.source.title().to_owned(), src_style))
                            .child(
                                div()
                                    .id("hover-close")
                                    .role(Role::Button)
                                    .cursor_pointer()
                                    .size(px(20.))
                                    .rounded(px(5.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .hover(move |s| s.bg(rgba(theme.window_btn_hover_rgba)))
                                    .child(popup_icon!("window-close", 9.5, theme.muted))
                                    .on_click(|_, window, cx| {
                                        super::clear_popup_state(cx);
                                        window.remove_window();
                                    }),
                            ),
                    ),
            )
            .when_some(reading_el, |hdr, reading| {
                hdr.child(div().pl(px(23.)).child(reading))
            });

        let source_bar = if multiple {
            let mut row = div()
                .flex_none()
                .px(px(12.))
                .py(px(5.))
                .bg(rgb(theme.panel))
                .border_b_1()
                .border_color(rgb(theme.line_soft))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(5.));
            for (ix, item) in self.entries.iter().take(4).enumerate() {
                let active = ix == self.selected;
                let title = item.source.title().to_owned();
                row = row.child(
                    div()
                        .id(("hover-src", ix))
                        .cursor_pointer()
                        .px(px(7.))
                        .py(px(1.5))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(rgb(if active {
                            theme.sage_border
                        } else {
                            theme.line
                        }))
                        .bg(rgb(if active { theme.sage_bg } else { theme.card }))
                        .text_size(px(10.5))
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(rgb(if active { theme.sage_fg } else { theme.muted }))
                        .on_click(cx.listener(move |card, _, _, cx| {
                            card.selected = ix;
                            card.rich = None;
                            card.scroll.set_offset(Point::default());
                            cx.notify();
                        }))
                        .child(title),
                );
            }
            Some(row)
        } else {
            None
        };

        let body = self.render_body(theme, cx);

        let pronounce_btn = mini_button(
            "hover-pronounce",
            if speaking {
                theme.sage_active_bg
            } else {
                theme.sage_bg
            },
            theme.sage_border,
            theme.sage_fg,
            theme.sage_hover_bg,
            theme.sage_hover_border,
        )
        .child(popup_icon!("volume-2", 12., theme.sage_fg))
        .child(if speaking { "Playing…" } else { "Pronounce" })
        .on_click(cx.listener(|card, _, _, cx| card.pronounce(cx)));

        let save_btn = if saved {
            mini_button(
                "hover-save",
                theme.terracotta_bg,
                theme.terracotta_border,
                theme.terracotta_fg,
                theme.terracotta_hover_bg,
                theme.terracotta_hover_border,
            )
            .child(popup_icon!("bookmark-filled", 11.5, theme.terracotta_fg))
            .child("Saved")
        } else {
            mini_button(
                "hover-save",
                theme.btn_bg,
                theme.btn_border,
                theme.btn_fg,
                theme.btn_hover_bg,
                theme.btn_hover_border,
            )
            .child(popup_icon!("bookmark", 11.5, theme.muted))
            .child("Save")
        }
        .on_click(cx.listener(|card, _, _, cx| card.toggle_save(cx)));

        let open_btn = mini_button(
            "hover-open-main",
            theme.primary_bg,
            theme.primary_border,
            theme.primary_fg,
            theme.primary_hover_bg,
            theme.primary_hover_border,
        )
        .child("Open in Leafdict")
        .on_click(cx.listener(|card, _, window, cx| card.open_in_main(window, cx)));

        let footer = div()
            .flex_none()
            .bg(rgb(theme.panel))
            .border_t_1()
            .border_color(rgb(theme.line_soft))
            .px(px(11.))
            .py(px(6.5))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(pronounce_btn)
                    .child(save_btn),
            )
            .child(open_btn);

        div()
            .size_full()
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "escape" {
                    super::clear_popup_state(cx);
                    window.remove_window();
                }
            })
            .when(cfg!(target_os = "linux"), |root| {
                root.font_family("DejaVu Sans")
            })
            .rounded(px(11.))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(theme.hover_popup_border))
            .bg(rgb(theme.paper))
            .text_color(rgb(theme.ink))
            .flex()
            .flex_col()
            .child(header)
            .when_some(source_bar, |card, bar| card.child(bar))
            .child(body)
            .child(footer)
            .into_any_element()
    }
}
