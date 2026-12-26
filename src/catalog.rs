use super::*;
use crate::{
    content::PillStyle,
    desk_ui::{badge_pill, primary_button},
    lexicon::Source,
};
use std::collections::BTreeMap;

fn heading_font() -> &'static str {
    if cfg!(target_os = "linux") {
        "DejaVu Serif"
    } else {
        "Georgia"
    }
}

pub(super) struct Catalog {
    directory: Option<PathBuf>,
    counts: BTreeMap<String, usize>,
    message: String,
    importing: bool,
    choosing: bool,
    pending_remove: Option<String>,
}

impl Catalog {
    pub fn load(lex: &mut Lexicon) -> Self {
        let directory = dirs::data_local_dir().map(|dir| dir.join("Leafdict").join("dictionaries"));
        let mut message = String::new();
        if let Some(dir) = &directory {
            let (books, errors) = import::load(dir);
            lex.0.extend(books);
            lex.invalidate_spelling();
            if !errors.is_empty() {
                message = format!(
                    "Some dictionaries could not be loaded: {}",
                    errors.join("; ")
                );
            }
        }
        let mut catalog = Self {
            directory,
            counts: BTreeMap::new(),
            message,
            importing: false,
            choosing: false,
            pending_remove: None,
        };
        catalog.recount(lex);
        catalog
    }

    fn recount(&mut self, lex: &Lexicon) {
        self.counts.clear();
        for entry in &lex.0 {
            *self.counts.entry(entry.source.title().into()).or_default() += 1;
        }
    }
}

impl Desk {
    pub fn copy_word_book(&self, cx: &mut Context<Self>) {
        let rows = self
            .hits
            .iter()
            .map(|&id| import::ExportRow::from(&self.lex.0[id]))
            .collect::<Vec<_>>();
        let dir = self.catalog.directory.clone();
        cx.spawn(async move |desk, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { import::export(&rows, dir.as_deref()) })
                .await;
            let _ = desk.update(cx, |desk, cx| {
                desk.notice = Some(match result {
                    Ok(text) => {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                        "Word book copied as TSV".into()
                    }
                    Err(err) => format!("Could not copy word book: {err}"),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub fn mdict_path(&self, name: &str) -> Option<PathBuf> {
        self.catalog
            .directory
            .as_ref()
            .map(|dir| dir.join(format!("{name}.sqlite")))
    }

    fn replace_book(&mut self, name: &str, entries: Vec<lexicon::Entry>, cx: &mut Context<Self>) {
        self.finish_note(cx);
        self.rich = None;
        self.lex.0.retain(
            |entry| !matches!(&entry.source,Source::Imported(title) if title.as_str()==name),
        );
        self.lex.0.extend(entries);
        self.lex.invalidate_spelling();
        self.ids = self
            .lex
            .0
            .iter()
            .enumerate()
            .map(|(id, entry)| (entry.key.clone(), id))
            .collect();
        self.catalog.recount(&self.lex);
        self.catalog.pending_remove = None;
        self.navigate(self.page, cx);
    }

    fn import_book(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.catalog.importing {
            return;
        }
        let Some(directory) = self.catalog.directory.clone() else {
            self.catalog.message = "No local data directory available".into();
            cx.notify();
            return;
        };
        self.catalog.importing = true;
        let filename = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.catalog.message = if mdict::is_book(&filename) {
            format!("Indexing names in {filename}…")
        } else {
            format!("Adding {filename}…")
        };
        cx.notify();
        cx.spawn(async move |desk, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { import::install(&path, &directory) })
                .await;
            let _ = desk.update(cx, |desk, cx| {
                desk.catalog.importing = false;
                match result {
                    Ok((name, entries)) => {
                        desk.catalog.message = format!(
                            "Added {name} · {} headwords. Search them in Dictionary.",
                            grouped(entries.len())
                        );
                        desk.replace_book(&name, entries, cx);
                    }
                    Err(err) => desk.catalog.message = format!("Couldn’t open {filename}: {err}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn browse_book(&mut self, cx: &mut Context<Self>) {
        if self.catalog.importing || self.catalog.choosing {
            return;
        }
        self.catalog.choosing = true;
        cx.notify();
        let dialog = cx.prompt_for_open_paths(OpenPromptOptions {
            prompt: Some("Open dictionary".into()),
            filters: vec![FileFilter::new("Dictionary", ["mdx", "tsv", "ifo"])],
            ..Default::default()
        });
        cx.spawn(async move |desk, cx| {
            let result = dialog.await;
            let _ = desk.update(cx, |desk, cx| {
                desk.catalog.choosing = false;
                cx.notify();
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            desk.import_book(path, cx);
                        }
                    }
                    Ok(Ok(None)) => (),
                    Ok(Err(err)) => {
                        desk.catalog.message = format!("Couldn’t open the file picker: {err}")
                    }
                    Err(_) => {
                        desk.catalog.message = "File picker unavailable. Try Browse again.".into()
                    }
                }
            });
        })
        .detach();
    }

    fn remove_book(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.catalog.importing {
            return;
        }
        if self.catalog.pending_remove.as_deref() != Some(name) {
            self.catalog.pending_remove = Some(name.into());
            cx.notify();
            return;
        }
        if let Some(dir) = &self.catalog.directory {
            let ext = if mdict::is_book(name) {
                "sqlite"
            } else {
                "json"
            };
            match std::fs::remove_file(dir.join(format!("{name}.{ext}"))) {
                Ok(()) => {
                    self.catalog.message =
                        format!("Removed {name}. Original file and study notes were kept.");
                    self.replace_book(name, vec![], cx);
                }
                Err(err) => self.catalog.message = format!("Could not remove {name}: {err}"),
            }
        }
        cx.notify();
    }

    pub fn catalog_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.catalog.counts.len();
        let colorful = self.library.prefs.colorful_content;
        let mut table = div()
            .rounded(px(10.))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(LINE))
            .bg(rgb(0xfcfbf8))
            .child(
                div()
                    .h(px(34.))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .bg(rgb(0xf4f1ea))
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(MUTED))
                    .child(div().flex_1().child("Dictionary"))
                    .child(div().w(px(80.)).child("Format"))
                    .child(div().w(px(76.)).text_right().child("Entries"))
                    .child(div().w(px(112.))),
            );
        let mut rows: Vec<(&String, &usize)> = self.catalog.counts.iter().collect();
        rows.sort_by_key(|(name, _)| {
            (
                !matches!(name.as_str(), "ECDICT" | "CC-CEDICT"),
                name.as_str(),
            )
        });
        for (index, (name, count)) in rows.into_iter().enumerate() {
            let bundled = matches!(name.as_str(), "CC-CEDICT" | "ECDICT");
            let (kind, pill_style) = if bundled {
                (
                    "Built-in",
                    if colorful {
                        if name == "CC-CEDICT" {
                            PillStyle::new(0xe4ede4, 0xc9dbc9, 0x3b5941)
                        } else {
                            PillStyle::new(0xe8ecf3, 0xd5dde8, 0x435269)
                        }
                    } else {
                        PillStyle::MONO
                    },
                )
            } else if mdict::is_book(name) {
                (
                    "MDict",
                    if colorful {
                        PillStyle::new(0xebe6ef, 0xdcd4e3, 0x5c5166)
                    } else {
                        PillStyle::MONO
                    },
                )
            } else if name.to_ascii_lowercase().ends_with(".ifo") {
                (
                    "StarDict",
                    if colorful {
                        PillStyle::new(0xf4e8dd, 0xe4d0be, 0x8a5433)
                    } else {
                        PillStyle::MONO
                    },
                )
            } else {
                (
                    "TSV",
                    if colorful {
                        PillStyle::new(0xe5eef0, 0xcfdde0, 0x3b5f66)
                    } else {
                        PillStyle::MONO
                    },
                )
            };
            let owned = name.clone();
            let confirming = self.catalog.pending_remove.as_ref() == Some(name);
            let is_last = index + 1 == total;
            table = table.child(
                div()
                    .px(px(14.))
                    .h(px(44.))
                    .flex()
                    .gap(px(12.))
                    .items_center()
                    .when(!is_last, |row| row.border_b_1().border_color(rgb(0xedeae2)))
                    .hover(|row| row.bg(rgb(0xf6f4ee)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(INK))
                            .child(name.clone()),
                    )
                    .child(
                        div()
                            .w(px(80.))
                            .flex()
                            .items_center()
                            .child(badge_pill(kind, pill_style)),
                    )
                    .child(
                        div()
                            .w(px(76.))
                            .text_right()
                            .text_size(px(13.))
                            .text_color(rgb(0x55544e))
                            .child(grouped(*count)),
                    )
                    .child(
                        div()
                            .w(px(112.))
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(6.))
                            .when(!bundled && confirming, |cell| {
                                cell.child(
                                    div()
                                        .id(("cancel-remove", index))
                                        .cursor_pointer()
                                        .text_size(px(12.))
                                        .text_color(rgb(MUTED))
                                        .hover(|s| s.text_color(rgb(INK)))
                                        .child("Cancel")
                                        .on_click(cx.listener(|desk, _, _, cx| {
                                            desk.catalog.pending_remove = None;
                                            cx.notify();
                                        })),
                                )
                            })
                            .when(!bundled, |cell| {
                                cell.child(
                                    div()
                                        .id(("remove-book", index))
                                        .cursor_pointer()
                                        .px(px(8.))
                                        .py(px(3.))
                                        .rounded(px(6.))
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .when(confirming, |btn| {
                                            btn.bg(rgb(0xa3483b)).text_color(rgb(0xfaf9f5))
                                        })
                                        .when(!confirming, |btn| {
                                            btn.text_color(rgb(0x9b4b38))
                                                .hover(|s| s.bg(rgb(0xf6e8e1)))
                                        })
                                        .child(if confirming { "Confirm" } else { "Remove" })
                                        .on_click(cx.listener(move |desk, _, _, cx| {
                                            desk.remove_book(&owned, cx)
                                        })),
                                )
                            }),
                    ),
            );
        }

        let is_error = self.catalog.message.starts_with("Couldn")
            || self.catalog.message.starts_with("Could not")
            || self.catalog.message.starts_with("Some dictionaries")
            || self.catalog.message.starts_with("No local")
            || self.catalog.message.starts_with("File picker");
        let is_added = self.catalog.message.starts_with("Added ");

        div()
            .id("books-pane")
            .overflow_y_scroll()
            .scrollbar_color(rgb(0xbcb7ac))
            .bg(rgb(PAPER))
            .flex_1()
            .px(px(30.))
            .py(px(24.))
            .child(
                div()
                    .max_w(px(680.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .text_size(px(22.))
                                    .font_family(heading_font())
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(INK))
                                    .child("Dictionaries"),
                            )
                            .child(badge_pill(
                                format!("{total} books · {} entries", grouped(self.lex.0.len())),
                                PillStyle::MONO,
                            )),
                    )
                    .child(
                        div()
                            .mt(px(4.))
                            .mb(px(16.))
                            .text_size(px(13.))
                            .text_color(rgb(MUTED))
                            .child("All bundled and linked dictionaries are searchable offline."),
                    )
                    .child(table)
                    .child(
                        div()
                            .mt(px(20.))
                            .p(px(18.))
                            .rounded(px(10.))
                            .border_1()
                            .border_color(rgb(LINE))
                            .bg(rgb(0xf4f1ea))
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_size(px(14.))
                                            .text_color(rgb(INK))
                                            .child("Add a dictionary"),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(5.))
                                            .child(badge_pill(
                                                "MDX + MDD",
                                                if colorful {
                                                    PillStyle::new(0xebe6ef, 0xdcd4e3, 0x5c5166)
                                                } else {
                                                    PillStyle::MONO
                                                },
                                            ))
                                            .child(badge_pill(
                                                "StarDict .ifo",
                                                if colorful {
                                                    PillStyle::new(0xf4e8dd, 0xe4d0be, 0x8a5433)
                                                } else {
                                                    PillStyle::MONO
                                                },
                                            ))
                                            .child(badge_pill(
                                                "TSV",
                                                if colorful {
                                                    PillStyle::new(0xe5eef0, 0xcfdde0, 0x3b5f66)
                                                } else {
                                                    PillStyle::MONO
                                                },
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .line_height(px(19.))
                                    .text_color(rgb(MUTED))
                                    .child("Browse for an MDX, StarDict (.ifo), or TSV file. MDX books stay linked in place with their companion MDD images, recordings, and CSS stylesheets."),
                            )
                            .child(
                                div()
                                    .pt(px(2.))
                                    .flex()
                                    .items_center()
                                    .child(
                                        primary_button("browse-book")
                                            .aria_label("Browse for a dictionary")
                                            .child("Browse…")
                                            .when(
                                                self.catalog.importing || self.catalog.choosing,
                                                |button| button.opacity(0.5),
                                            )
                                            .when(
                                                !self.catalog.importing && !self.catalog.choosing,
                                                |button| {
                                                    button.on_click(cx.listener(|desk, _, _, cx| {
                                                        desk.browse_book(cx)
                                                    }))
                                                },
                                            ),
                                    ),
                            )
                            .when(!self.catalog.message.is_empty(), |card| {
                                let (bg, border, fg) = if is_error {
                                    (0xf7e7e0, 0xe3c3b6, 0x9c4938)
                                } else if is_added {
                                    (0xe4ede4, 0xc8dac8, 0x3b5c42)
                                } else {
                                    (0xefece4, 0xd8d4ca, 0x4b4a45)
                                };
                                card.child(
                                    div()
                                        .px(px(11.))
                                        .py(px(8.))
                                        .rounded(px(7.))
                                        .border_1()
                                        .border_color(rgb(border))
                                        .bg(rgb(bg))
                                        .text_size(px(12.5))
                                        .text_color(rgb(fg))
                                        .child(self.catalog.message.clone()),
                                )
                            }),
                    ),
            )
    }
}
