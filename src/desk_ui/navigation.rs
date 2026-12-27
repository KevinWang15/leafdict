use super::*;
use crate::theme::Theme;
use std::sync::{Arc, LazyLock};

pub(super) static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Svg,
        include_bytes!("../../assets/brand/leaf.svg").to_vec(),
    ))
});

pub(super) const SPLIT_HANDLE_SIZE: Pixels = px(5.);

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

    fn result_steps(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let mut arrows = div().flex().items_center().gap(px(1.));
        for (forward, id) in [(false, "previous"), (true, "next")] {
            let enabled = if forward {
                self.cursor + 1 < self.hits.len()
            } else {
                self.cursor > 0
            };
            let color = if enabled {
                theme.ink_secondary
            } else {
                theme.dim
            };
            arrows = arrows.child(
                div()
                    .id(id)
                    .rounded(px(4.))
                    .w(px(22.))
                    .h(px(22.))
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
                        b.cursor_pointer()
                            .hover(move |s| s.bg(rgb(theme.rail_active)))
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
                        icon!("chevron-down", 13., color)
                    } else {
                        icon!("chevron-up", 13., color)
                    }),
            );
        }
        arrows
    }

    pub(super) fn command_bar(&self, window: &Window, theme: Theme, cx: &mut Context<Self>) -> Div {
        let focused = self.field.read(cx).focus_handle(cx).is_focused(window);
        let query_empty = self.field.read(cx).query().is_empty();
        let can_clear = self.page == Page::Search && !query_empty;
        let can_back = !self.nav_back.is_empty();
        let can_forward = !self.nav_forward.is_empty();
        let shortcut_k = if cfg!(target_os = "macos") {
            "⌘K"
        } else {
            "Ctrl K"
        };
        let nav_btn = |id: &'static str, enabled: bool, forward: bool, cx: &mut Context<Self>| {
            let color = if enabled {
                theme.ink_secondary
            } else {
                theme.dim
            };
            let hover_bg = theme.window_btn_hover_rgba;
            let active_bg = theme.window_btn_active_rgba;
            div()
                .id(id)
                .size(px(26.))
                .flex_none()
                .rounded(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .help(
                    if forward { "Forward" } else { "Back" },
                    if enabled {
                        if forward {
                            "Return to the next looked-up word."
                        } else {
                            "Return to the previously viewed word."
                        }
                    } else if forward {
                        "No forward entry in this session."
                    } else {
                        "No earlier entry in this session."
                    },
                    Some(if cfg!(target_os = "macos") {
                        if forward { "⌘]" } else { "⌘[" }
                    } else if forward {
                        "Ctrl ]"
                    } else {
                        "Ctrl ["
                    }),
                )
                .when(enabled, |btn| {
                    btn.cursor_pointer()
                        .hover(move |s| s.bg(rgba(hover_bg)))
                        .active(move |s| s.bg(rgba(active_bg)))
                        .on_click(cx.listener(move |desk, _, window, cx| {
                            if forward {
                                desk.go_forward(window, cx);
                            } else {
                                desk.go_back(window, cx);
                            }
                        }))
                })
                .child(if forward {
                    icon!("chevron-right", 14., color)
                } else {
                    icon!("chevron-left", 14., color)
                })
        };

        let search = div()
            .id("dictionary-search")
            .h(px(30.))
            .w(px(390.))
            .min_w(px(190.))
            .flex_initial()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(10.))
            .when(can_clear, |field| field.pr(px(4.)))
            .border_1()
            .rounded(px(8.))
            .border_color(rgb(if focused {
                theme.search_focus_border
            } else {
                theme.search_border
            }))
            .bg(rgb(theme.search_bg))
            .text_color(rgb(theme.ink))
            .when(focused && !theme.dark, |field| field.shadow_xs())
            .child(icon!(
                "search",
                14.,
                if focused {
                    theme.ink_secondary
                } else {
                    theme.muted
                }
            ))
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
                            .text_size(px(13.))
                            .text_color(rgb(theme.muted))
                            .child("Search English, 汉字, or pinyin…"),
                    )
                    .on_click(cx.listener(|desk, _, window, cx| desk.focus_search(window, cx)))
            })
            .when(
                !can_clear && (self.page != Page::Search || !focused),
                |field| {
                    field.child(
                        div()
                            .flex_none()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(rgb(theme.keycap_bg))
                            .border_1()
                            .border_color(rgb(theme.keycap_border))
                            .text_size(px(10.5))
                            .text_color(rgb(theme.muted))
                            .child(shortcut_k),
                    )
                },
            )
            .when(can_clear, |b| {
                b.child(
                    div()
                        .id("clear-search")
                        .help("Clear search", "Clear the search field.", None)
                        .size(px(21.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .cursor_pointer()
                        .hover(move |s| s.bg(rgb(theme.clear_hover)))
                        .child(icon!("window-close", 11., theme.muted))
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
            .pl(px(12.))
            .pr_2()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(nav_btn("nav-back", can_back, false, cx))
                    .child(nav_btn("nav-forward", can_forward, true, cx)),
            )
            .child(search)
            .child(chrome::drag_area(window, cx).flex_1().min_w(px(8.)))
    }

    pub(super) fn sidebar_width(&self, window: &Window, cx: &App) -> Pixels {
        let total = f32::from(window.viewport_size().width);
        let handle = f32::from(SPLIT_HANDLE_SIZE);
        let ratio = self.split.read(cx).ratio();
        let first = ratio * (total - handle).max(0.0);
        px((first + (handle + 1.0) * 0.5).round())
    }

    pub(super) fn sidebar(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let saved_count = self.saved_count();
        let due_count = self.due_count();
        let mut rail = div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(chrome::Material::Sidebar.fill(theme))
            .text_color(rgb(theme.ink));

        let mut nav = div().flex_none().flex().flex_col().gap(px(2.)).p(px(8.));
        for (page, id, title) in [
            (Page::Search, "lookup", "Dictionary"),
            (Page::Saved, "words", "Word book"),
            (Page::Review, "review", "Flashcards"),
            (Page::History, "past", "History"),
            (Page::Dictionaries, "books", "Dictionaries"),
        ] {
            let active = self.page == page;
            let tint = if active {
                theme.rail_icon_active
            } else {
                theme.rail_icon
            };
            let glyph = match page {
                Page::Search => icon!("book-a", 15., tint),
                Page::Saved => icon!("notebook-pen", 15., tint),
                Page::Review => icon!("layers", 15., tint),
                Page::History => icon!("clock", 15., tint),
                Page::Dictionaries => icon!("book-open", 15., tint),
                Page::Settings => unreachable!(),
            };
            let badge: Option<String> = match page {
                Page::Saved if saved_count > 0 => Some(saved_count.to_string()),
                Page::Review if due_count > 0 => Some(due_count.to_string()),
                _ => None,
            };
            nav = nav.child(
                div()
                    .id(id)
                    .px(px(10.))
                    .h(px(32.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .when(active, |row| {
                        row.bg(rgb(theme.rail_active))
                            .font_weight(FontWeight::MEDIUM)
                    })
                    .when(!active, |row| {
                        row.hover(move |s| s.bg(rgb(theme.rail_hover)))
                    })
                    .child(glyph)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .child(title),
                    )
                    .when_some(badge, |row, count| {
                        row.child(
                            div()
                                .flex_none()
                                .min_w(px(20.))
                                .px(px(6.))
                                .h(px(19.))
                                .rounded_full()
                                .bg(rgb(if active {
                                    theme.rail_badge_active_bg
                                } else {
                                    theme.rail_badge_bg
                                }))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme.rail_badge_fg))
                                .child(count),
                        )
                    })
                    .on_click(
                        cx.listener(move |desk, _, window, cx| desk.show_page(page, window, cx)),
                    ),
            );
        }
        rail = rail.child(nav);

        let show_index = match self.page {
            Page::Search => !self.field.read(cx).query().trim().is_empty(),
            Page::Saved | Page::History => !self.hits.is_empty(),
            Page::Review | Page::Dictionaries | Page::Settings => false,
        };
        if show_index {
            rail = rail.child(self.index(theme, cx));
        } else {
            rail = rail.child(div().flex_1());
        }

        rail.child(
            div()
                .border_t_1()
                .border_color(rgb(theme.line))
                .p(px(8.))
                .child(
                    div()
                        .id("settings")
                        .role(Role::Button)
                        .aria_label("Settings")
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(9.))
                        .px(px(10.))
                        .h(px(32.))
                        .rounded(px(8.))
                        .when(self.page == Page::Settings, |row| {
                            row.bg(rgb(theme.rail_active))
                                .font_weight(FontWeight::MEDIUM)
                        })
                        .when(self.page != Page::Settings, |row| {
                            row.hover(move |s| s.bg(rgb(theme.rail_hover)))
                        })
                        .child(icon!(
                            "settings",
                            15.,
                            if self.page == Page::Settings {
                                theme.rail_icon_active
                            } else {
                                theme.rail_icon
                            }
                        ))
                        .child(div().text_size(px(13.)).child("Settings"))
                        .on_click(cx.listener(|desk, _, window, cx| {
                            desk.show_page(Page::Settings, window, cx)
                        })),
                ),
        )
    }

    fn index(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let title = match self.page {
            Page::History => "Recent lookups",
            Page::Saved => "Saved words",
            _ if self.hits.len() == 64 => "Top matches",
            _ => "Matches",
        };
        let previews = self.page == Page::Search
            && self.hits.len() > 1
            && !self.field.read(cx).query().trim().is_empty();
        let colorful = self.library.prefs.colorful_content;
        let mut list = div()
            .id("matches")
            .track_scroll(&self.list_scroll)
            .overflow_y_scroll()
            .scrollbar_color(rgb(theme.scrollbar))
            .flex_1()
            .min_h_0()
            .pb_2();

        for (position, &id) in self.hits.iter().enumerate() {
            let entry = &self.lex.0[id];
            let selected = self.cursor == position;
            let saved = self
                .library
                .saved
                .iter()
                .any(|key| key.as_str() == entry.key.as_str());
            let rating = self.library.rating(&entry.key);
            let imported_tag: Option<&'static str> = match &entry.source {
                lexicon::Source::Imported(name) => {
                    if mdict::is_book(name) {
                        Some("MDict")
                    } else if name.to_ascii_lowercase().ends_with(".ifo") {
                        Some("StarDict")
                    } else {
                        Some("TSV")
                    }
                }
                _ => None,
            };
            let mut group = div().mb(px(2.)).child(
                div()
                    .id(("match", position))
                    .mx(px(8.))
                    .rounded(px(8.))
                    .h(px(if previews { 48. } else { 32. }))
                    .px(px(10.))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .when(selected, |row| {
                        row.bg(rgb(theme.match_selected_bg))
                            .border_1()
                            .border_color(rgb(theme.match_selected_border))
                            .when(!theme.dark, |r| r.shadow_xs())
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!selected, |row| {
                        row.hover(move |s| s.bg(rgb(theme.rail_hover)))
                    })
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .items_center()
                            .child(
                                div()
                                    .truncate()
                                    .min_w_0()
                                    .text_size(px(13.))
                                    .text_color(rgb(if selected {
                                        theme.ink_heading
                                    } else {
                                        theme.ink
                                    }))
                                    .child(entry.headword.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(11.))
                                    .truncate()
                                    .min_w_0()
                                    .font_weight(FontWeight::NORMAL)
                                    .text_color(rgb(if selected { theme.muted } else { theme.dim }))
                                    .child(entry.pronunciation()),
                            )
                            .when_some(imported_tag, |row, tag| {
                                let (tag_bg, tag_fg) = if colorful {
                                    if theme.dark {
                                        (0x362b23, 0xdca783)
                                    } else {
                                        (0xf2e9df, 0x8b6249)
                                    }
                                } else {
                                    (theme.rail_badge_bg, theme.muted)
                                };
                                row.child(
                                    div()
                                        .flex_none()
                                        .px(px(5.5))
                                        .py(px(1.))
                                        .rounded(px(4.))
                                        .bg(rgb(tag_bg))
                                        .text_size(px(10.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(tag_fg))
                                        .child(tag),
                                )
                            })
                            .when(self.page == Page::Saved && rating > 0, |row| {
                                row.child(
                                    div()
                                        .flex_none()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(if colorful {
                                            theme.star_active
                                        } else {
                                            theme.muted
                                        }))
                                        .child(format!("★{rating}")),
                                )
                            })
                            .when(self.page != Page::Saved && saved, |row| {
                                row.child(div().flex_none().size(px(6.)).rounded_full().bg(rgb(
                                    if colorful {
                                        theme.star_active
                                    } else {
                                        theme.dim
                                    },
                                )))
                            }),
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
                                .text_color(rgb(theme.muted))
                                .child(gloss.chars().take(100).collect::<String>()),
                        )
                    })
                    .on_click(cx.listener(move |desk, _, _, cx| desk.select(position, cx))),
            );
            if selected && (self.page != Page::Review || self.revealed) {
                let has_forms = !content::ordered_forms(entry, "").is_empty();
                let has_examples = !content::examples(entry).is_empty();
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
                            .ml(px(18.))
                            .mr(px(8.))
                            .h(px(22.))
                            .pl(px(10.))
                            .pr_2()
                            .rounded_r(px(4.))
                            .border_l_1()
                            .border_color(rgb(theme.jump_border))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_size(px(11.))
                            .text_color(rgb(theme.muted))
                            .hover(move |s| s.bg(rgb(theme.rail_hover)).text_color(rgb(theme.ink)))
                            .child(icon!("chevron-right", 9., theme.dim))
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
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .border_t_1()
            .border_color(rgb(theme.line))
            .child(
                div()
                    .px(px(14.))
                    .h(px(33.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.5))
                    .text_color(rgb(theme.muted))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_color(rgb(theme.ink_secondary))
                                    .child(self.hits.len().to_string()),
                            )
                            .when(self.hits.len() > 1, |row| {
                                row.child(self.result_steps(theme, cx))
                            }),
                    ),
            )
            .child(list)
            .when(self.page == Page::Saved && !self.hits.is_empty(), |rail| {
                rail.child(
                    div()
                        .px(px(10.))
                        .py(px(6.))
                        .border_t_1()
                        .border_color(rgb(theme.line))
                        .child(
                            div()
                                .id("export-words")
                                .px(px(8.))
                                .h(px(26.))
                                .rounded(px(6.))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(11.5))
                                .text_color(rgb(theme.muted))
                                .hover(move |s| {
                                    s.bg(rgb(theme.rail_hover)).text_color(rgb(theme.ink))
                                })
                                .child(icon!("copy", 12., theme.rail_icon))
                                .child("Copy word book as TSV")
                                .on_click(cx.listener(|desk, _, _, cx| {
                                    desk.copy_word_book(cx);
                                })),
                        ),
                )
            })
    }
}
