use super::*;
use crate::{desk_ui::button, lexicon::Source};
use std::collections::BTreeMap;

pub(super) struct Catalog {
    directory: Option<PathBuf>,
    location: Entity<QueryField>,
    counts: BTreeMap<String, usize>,
    message: String,
    importing: bool,
    pending_remove: Option<String>,
}

impl Catalog {
    pub fn load(lex: &mut Lexicon, cx: &mut Context<Desk>) -> Self {
        let directory = dirs::data_local_dir().map(|dir| dir.join("Leafdict").join("dictionaries"));
        let mut message = String::new();
        if let Some(dir) = &directory {
            let (books, errors) = import::load(dir);
            lex.0.extend(books);
            if !errors.is_empty() {
                message = format!(
                    "Some dictionaries could not be loaded: {}",
                    errors.join("; ")
                );
            }
        }
        let mut catalog = Self {
            directory,
            location: cx.new(|cx| QueryField::new("Path to an .mdx, .tsv or .ifo file…", cx)),
            counts: BTreeMap::new(),
            message,
            importing: false,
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

    pub fn import_typed_path(&mut self, cx: &mut Context<Self>) {
        let text = self.catalog.location.read(cx).query();
        self.import_book(PathBuf::from(text.trim()), cx);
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
        self.catalog.message = "Reading dictionary…".into();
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
                            "Installed {name} · {} headwords. Search them in Dictionary.",
                            entries.len()
                        );
                        desk.replace_book(&name, entries, cx);
                    }
                    Err(err) => desk.catalog.message = format!("Import failed: {err}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn browse_book(&mut self, cx: &mut Context<Self>) {
        if self.catalog.importing {
            return;
        }
        let dialog = cx.prompt_for_open_paths(OpenPromptOptions {
            prompt: Some("Import dictionary".into()),
            filters: vec![FileFilter::new("Dictionary", ["mdx", "tsv", "ifo"])],
            ..Default::default()
        });
        cx.spawn(async move |desk, cx| {
            let result = dialog.await;
            let _ = desk.update(cx, |desk, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        desk.import_book(path, cx);
                    }
                }
                Ok(Ok(None)) => (),
                _ => {
                    desk.catalog.message =
                        "File picker unavailable. Enter a file path below.".into();
                    cx.notify();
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
        let mut books = div()
            .rounded_md()
            .border_1()
            .border_color(rgb(LINE))
            .overflow_hidden();
        let total = self.catalog.counts.len();
        for (index, (name, count)) in self.catalog.counts.iter().enumerate() {
            let (code, color, kind) = match name.as_str() {
                "CC-CEDICT" => (
                    "中",
                    0x3c6476,
                    "Chinese–English  ·  Pinyin and traditional forms",
                ),
                "ECDICT" => (
                    "En",
                    0x49726a,
                    "English–Chinese  ·  Definitions and word forms",
                ),
                _ if mdict::is_book(name) => ("M", 0x796347, "MDict  ·  Imported dictionary"),
                _ if name.to_ascii_lowercase().ends_with(".ifo") => {
                    ("S", 0x635b7a, "StarDict  ·  Imported dictionary")
                }
                _ => ("T", 0x635b7a, "Glossary  ·  Imported dictionary"),
            };
            let bundled = matches!(name.as_str(), "CC-CEDICT" | "ECDICT");
            let owned = name.clone();
            books = books.child(
                div()
                    .px_3()
                    .py_2()
                    .flex()
                    .items_center()
                    .gap_3()
                    .bg(rgb(0xffffff))
                    .when(index + 1 < total, |row| {
                        row.border_b_1().border_color(rgb(LINE))
                    })
                    .child(
                        div()
                            .w(px(31.))
                            .h(px(36.))
                            .rounded(px(3.))
                            .border_l_2()
                            .border_color(rgba(0x00000044))
                            .bg(rgb(color))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(0xfffae6))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(code),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(rgb(MUTED))
                                    .child(kind),
                            ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(MUTED))
                            .child(format!("{} entries", grouped(*count))),
                    )
                    .when(!bundled, |row| {
                        row.child(
                            div()
                                .id(("remove-book", index))
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .cursor_pointer()
                                .text_size(px(12.))
                                .text_color(rgb(0x904533))
                                .hover(|s| s.bg(rgb(0xffefe9)))
                                .child(if self.catalog.pending_remove.as_ref() == Some(name) {
                                    "Confirm removal"
                                } else {
                                    "Remove"
                                })
                                .on_click(
                                    cx.listener(move |desk, _, _, cx| desk.remove_book(&owned, cx)),
                                ),
                        )
                    }),
            );
        }
        let importer=div().mt_4().p_4().rounded_md().bg(rgb(0xebf2ee)).border_1().border_color(rgb(0xd0dfd7))
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Import a dictionary"))
            .child(div().mt_1().text_sm().text_color(rgb(MUTED)).child("Choose MDict (.mdx), StarDict (.ifo), or a glossary (.tsv). Keep companion files beside the book when importing."))
            .child(div().mt_3().flex().gap_2().items_center()
                .child(div().h(px(32.)).min_w_0().flex_1().flex().items_center().px_2().bg(rgb(0xffffff)).border_1().border_color(rgb(0xb6c8c2)).rounded_md().child(self.catalog.location.clone()))
                .child(button("import-book").child(if self.catalog.importing {"Reading…"} else {"Import path"}).on_click(cx.listener(|desk,_,_,cx|desk.import_typed_path(cx))))
                .child(crate::desk_ui::primary_button("browse-book").child("Browse…").on_click(cx.listener(|desk,_,_,cx|desk.browse_book(cx)))))
            .when(!self.catalog.message.is_empty(),|panel|panel.child(div().mt_2().text_sm().child(self.catalog.message.clone())));
        div()
            .id("books-pane")
            .overflow_y_scroll()
            .flex_1()
            .bg(rgb(0xf9faf7))
            .child(
                div()
                    .w_full()
                    .p_5()
                    .max_w(px(1100.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(0x487067))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("LOCAL LIBRARY"),
                    )
                    .child(
                        div()
                            .mt_1()
                            .text_size(px(27.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Dictionary shelf"),
                    )
                    .child(
                        div()
                            .mb_4()
                            .mt_1()
                            .text_sm()
                            .text_color(rgb(MUTED))
                            .child(format!(
                                "{total} dictionaries  ·  {} entries, searchable offline",
                                grouped(self.lex.0.len())
                            )),
                    )
                    .child(books)
                    .child(importer),
            )
    }
}
