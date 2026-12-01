use super::*;
use crate::{desk_ui::button, lexicon::Source};
use std::collections::BTreeMap;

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
        let mut table = div().border_1().border_color(rgb(LINE)).child(
            div()
                .h(px(25.))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .bg(rgb(0xf1f1f1))
                .border_b_1()
                .border_color(rgb(LINE))
                .text_size(px(11.))
                .text_color(rgb(MUTED))
                .child(div().flex_1().child("Dictionary"))
                .child(div().w(px(61.)).child("Format"))
                .child(div().w(px(65.)).text_right().child("Entries"))
                .child(div().w(px(71.))),
        );
        for (index, (name, count)) in self.catalog.counts.iter().enumerate() {
            let bundled = matches!(name.as_str(), "CC-CEDICT" | "ECDICT");
            let kind = if bundled {
                "Built-in"
            } else if mdict::is_book(name) {
                "MDict"
            } else if name.to_ascii_lowercase().ends_with(".ifo") {
                "StarDict"
            } else {
                "TSV"
            };
            let owned = name.clone();
            table = table.child(
                div()
                    .px_2()
                    .h(px(31.))
                    .flex()
                    .gap_2()
                    .items_center()
                    .bg(rgb(if index % 2 == 0 { 0xffffff } else { 0xf7f7f7 }))
                    .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                    .child(div().w(px(61.)).text_color(rgb(MUTED)).child(kind))
                    .child(div().w(px(65.)).text_right().child(grouped(*count)))
                    .child(
                        div()
                            .w(px(71.))
                            .flex()
                            .justify_end()
                            .when(!bundled, |cell| {
                                cell.child(
                                    div()
                                        .id(("remove-book", index))
                                        .text_size(px(12.))
                                        .text_color(rgb(0x875340))
                                        .hover(|s| s.underline())
                                        .child(
                                            if self.catalog.pending_remove.as_ref() == Some(name) {
                                                "Confirm"
                                            } else {
                                                "Remove…"
                                            },
                                        )
                                        .on_click(cx.listener(move |desk, _, _, cx| {
                                            desk.remove_book(&owned, cx)
                                        })),
                                )
                            }),
                    ),
            );
        }
        div()
            .id("books-pane")
            .overflow_y_scroll()
            .scrollbar_color(rgb(MUTED))
            .flex_1()
            .p_4()
            .child(
                div()
                    .text_size(px(19.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Dictionaries"),
            )
            .child(
                div()
                    .mt_1()
                    .mb_3()
                    .text_sm()
                    .text_color(rgb(MUTED))
                    .child(format!(
                        "{total} dictionaries  ·  {} entries",
                        grouped(self.lex.0.len())
                    )),
            )
            .child(table)
            .child(
                div()
                    .mt_5()
                    .pb_1()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Add a dictionary"),
            )
            .child(div().mt_2().text_sm().text_color(rgb(MUTED)).child(
                "Browse for an MDX, StarDict (.ifo), or TSV file. MDX books open in place: keep the original file and its MDD companions together.",
            ))
            .child(
                div()
                    .mt_2()
                    .flex()
                    .items_center()
                    .child(
                        button("browse-book")
                            .aria_label("Browse for a dictionary")
                            .child("Browse…")
                            .when(self.catalog.importing || self.catalog.choosing, |button| button.opacity(0.5))
                            .when(!self.catalog.importing && !self.catalog.choosing, |button| button.on_click(cx.listener(|desk, _, _, cx| desk.browse_book(cx)))),
                    ),
            )
            .when(!self.catalog.message.is_empty(), |pane| {
                pane.child(div().mt_2().text_sm().child(self.catalog.message.clone()))
            })
    }
}
