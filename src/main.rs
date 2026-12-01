#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

macro_rules! secondary {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}

mod article;
mod catalog;
mod desktop;
mod import;
mod lexicon;
mod library;
mod mdict;
mod query_field;
mod quick_lookup;
mod speech;
use gpui::{prelude::*, *};
use lexicon::Lexicon;
use library::Library;
use query_field::{QueryChanged, QueryField};
use std::{collections::HashMap, path::PathBuf};

actions!(
    leafdict,
    [
        Find,
        Next,
        Previous,
        Open,
        CancelNote,
        GradeAgain,
        GradeRemembered,
        LookupClipboard,
        ShowDictionary,
        ShowWordBook,
        ShowFlashcards,
        ShowHistory,
        ShowDictionaries,
        ShowSettings,
        QuitLeafdict
    ]
);
const INK: u32 = 0x242424;
const MUTED: u32 = 0x626262;
const LINE: u32 = 0xd3d3d3;

fn grouped(value: usize) -> String {
    let digits = value.to_string();
    let mut text = String::new();
    for (index, digit) in digits.char_indices() {
        if index != 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Search,
    Saved,
    History,
    Review,
    Dictionaries,
    Settings,
}

struct Desk {
    title_drag_origin: Option<Point<Pixels>>,
    sidebar_width: Option<Pixels>,
    resizing: bool,
    lex: Lexicon,
    ids: HashMap<SharedString, usize>,
    field: Entity<QueryField>,
    catalog: catalog::Catalog,
    note_editor: Option<(usize, Entity<QueryField>)>,
    focus: FocusHandle,
    page: Page,
    last_lookup: Option<SharedString>,
    hits: Vec<usize>,
    suggestions: Vec<SharedString>,
    correction_preview: bool,
    cursor: usize,
    library: Library,
    path: Option<PathBuf>,
    warning: Option<String>,
    revealed: bool,
    due_only: bool,
    due_refresh: Option<Task<()>>,
    speaking: bool,
    rich: Option<(SharedString, std::rc::Rc<article::Article>)>,
    notice: Option<String>,
    search_problem: Option<&'static str>,
    copied_entry: Option<(usize, Task<()>)>,
    list_scroll: ScrollHandle,
    article_scroll: ScrollHandle,
    expanded: [bool; 3],
}

impl Desk {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_activation(window, |_, _, cx| cx.notify())
            .detach();
        cx.background_executor()
            .spawn(async {
                lexicon::prepare_english();
            })
            .detach();
        let mut lex = Lexicon::bundled();
        let catalog = catalog::Catalog::load(&mut lex);
        let ids = lex
            .0
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.key.clone(), index))
            .collect();
        let field = cx.new(|cx| QueryField::new("English, 汉字, or pinyin…", cx));
        window.focus(&field.read(cx).focus_handle(cx), cx);
        cx.subscribe(&field, |desk: &mut Self, _, _: &QueryChanged, cx| {
            desk.navigate(Page::Search, cx);
        })
        .detach();
        let mut path = dirs::data_local_dir().map(|dir| dir.join("Leafdict").join("library.json"));
        let (library, warning) = match path.as_ref().map(|file| Library::load(file)) {
            Some(Ok(library)) => (library, None),
            result => {
                path = None;
                (
                    Library::default(),
                    Some(format!(
                        "Session only • {}",
                        result
                            .and_then(|result| result.err())
                            .map(|err| err.to_string())
                            .unwrap_or_else(|| "No data directory".into())
                    )),
                )
            }
        };
        let mut desk = Self {
            title_drag_origin: None,
            sidebar_width: None,
            resizing: false,
            lex,
            ids,
            field,
            catalog,
            note_editor: None,
            focus: cx.focus_handle(),
            page: Page::Search,
            last_lookup: None,
            hits: vec![],
            suggestions: vec![],
            correction_preview: false,
            cursor: 0,
            library,
            path,
            warning,
            revealed: false,
            due_only: true,
            due_refresh: None,
            speaking: false,
            rich: None,
            notice: None,
            search_problem: None,
            copied_entry: None,
            list_scroll: ScrollHandle::new(),
            article_scroll: ScrollHandle::new(),
            expanded: [true; 3],
        };
        desk.navigate(Page::Search, cx);
        desk
    }

    fn navigate(&mut self, page: Page, cx: &mut Context<Self>) {
        self.due_refresh = None;
        self.notice = None;
        self.search_problem = None;
        self.copied_entry = None;
        self.finish_note(cx);
        self.page = page;
        self.suggestions.clear();
        self.correction_preview = false;
        let now = library::now();
        self.hits = match page {
            Page::Dictionaries | Page::Settings => Vec::new(),
            Page::Search => {
                let query = self.field.read(cx).query();
                if query.trim().is_empty() {
                    ["茶", "學習", "字典", "旅行", "月亮", "森林", "朋友"]
                        .iter()
                        .filter_map(|word| {
                            self.lex
                                .0
                                .iter()
                                .position(|entry| entry.traditional == *word)
                        })
                        .collect()
                } else {
                    let (hits, corrections) = self.lex.lookup(&query);
                    self.correction_preview = corrections.preview;
                    self.suggestions = corrections.words;
                    hits
                }
            }
            Page::Review => self
                .library
                .review_order()
                .into_iter()
                .filter(|key| !self.due_only || self.library.due(key) <= now)
                .filter_map(|key| self.ids.get(key).copied())
                .collect(),
            Page::History | Page::Saved => {
                let words = if page == Page::History {
                    &self.library.recent
                } else {
                    &self.library.saved
                };
                words
                    .iter()
                    .filter_map(|key| self.ids.get(key.as_str()).copied())
                    .collect()
            }
        };
        self.list_scroll.scroll_to_item(0);
        self.article_scroll.set_offset(Point::default());
        self.expanded = [true; 3];
        self.cursor = 0;
        self.revealed = false;
        if page == Page::Review
            && self.due_only
            && self.hits.is_empty()
            && let Some(due) = self.next_due()
        {
            let wait = std::time::Duration::from_secs(due.saturating_sub(now).max(1));
            self.due_refresh = Some(cx.spawn(async move |desk, cx| {
                cx.background_executor().timer(wait).await;
                let _ = desk.update(cx, |desk, cx| desk.navigate(Page::Review, cx));
            }));
        }
        cx.notify();
    }

    fn next_due(&self) -> Option<u64> {
        self.library
            .saved
            .iter()
            .filter(|key| self.ids.contains_key(key.as_str()))
            .map(|key| self.library.due(key))
            .min()
    }

    fn persist(&mut self) {
        if let Some(path) = &self.path {
            self.warning = self
                .library
                .write(path)
                .err()
                .map(|err| format!("Not saved • {err}"));
        }
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.search_problem = None;
        self.copied_entry = None;
        self.notice = None;
        self.finish_note(cx);
        if let Some(&id) = self.hits.get(index) {
            self.cursor = index;
            self.article_scroll.set_offset(Point::default());
            self.expanded = [true; 3];
            self.list_scroll.scroll_to_item(index);
            self.revealed = false;
            if self.page == Page::Search {
                self.library.visit(&self.lex.0[id].key);
                self.persist();
            }
            cx.notify();
        }
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        if let Some(&id) = self.hits.get(self.cursor) {
            self.library.toggle(&self.lex.0[id].key);
            self.persist();
            if self.page == Page::Saved {
                let cursor = self.cursor;
                self.navigate(Page::Saved, cx);
                self.cursor = cursor.min(self.hits.len().saturating_sub(1));
                self.list_scroll.scroll_to_item(self.cursor);
            }
            cx.notify();
        }
    }

    fn advance_card(&mut self, cx: &mut Context<Self>) {
        if self.hits.is_empty() {
            return;
        }
        if self.revealed {
            if !self.due_only {
                self.select((self.cursor + 1) % self.hits.len(), cx);
            }
        } else {
            self.revealed = true;
            cx.notify();
        }
    }

    fn grade(&mut self, remembered: bool, cx: &mut Context<Self>) {
        if self.page != Page::Review || !self.due_only || !self.revealed {
            return;
        }
        if let Some(&id) = self.hits.get(self.cursor) {
            self.library
                .grade(&self.lex.0[id].key, remembered, library::now());
            self.persist();
            self.navigate(Page::Review, cx);
        }
    }

    fn pronounce(&mut self, recording: Option<String>, cx: &mut Context<Self>) {
        if self.speaking {
            return;
        }
        let Some(&id) = self.hits.get(self.cursor) else {
            return;
        };
        let word = self.lex.0[id].headword.clone();
        let book = self.mdict_path(self.lex.0[id].source.title());
        let recordings = cx.global::<speech::RecordingPlayer>().clone();
        self.speaking = true;
        self.notice = None;
        cx.notify();
        cx.spawn(async move |desk, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    match recording {
                        Some(key) => book
                            .ok_or_else(|| "No dictionary directory".to_string())
                            .and_then(|path| {
                                mdict::recording(&path, &key).map_err(|err| err.to_string())
                            })
                            .and_then(|data| recordings.play(data)),
                        None => speech::speak(&word).map_err(|err| err.to_string()),
                    }
                })
                .await;
            let _ = desk.update(cx, |desk, cx| {
                desk.speaking = false;
                desk.notice = result.err().map(|err| format!("Pronunciation: {err}"));
                cx.notify();
            });
        })
        .detach();
    }

    fn edit_note(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let editor = cx.new(|cx| {
            QueryField::with_text(
                "A reminder or example of your own…",
                self.library.note(&self.lex.0[id].key),
                cx,
            )
        });
        window.focus(&editor.read(cx).focus_handle(cx), cx);
        self.note_editor = Some((id, editor));
        cx.notify();
    }

    fn finish_note(&mut self, cx: &mut Context<Self>) {
        if let Some((id, editor)) = self.note_editor.take() {
            let key = &self.lex.0[id].key;
            let text = editor.read(cx).query();
            if self.library.note(key) != text.trim() {
                self.library.set_note(key, &text);
                self.persist();
            }
            cx.notify();
        }
    }
}

mod desk_ui;

fn main() {
    use futures::StreamExt;
    use quick_lookup::Request;
    let args: Vec<_> = std::env::args().skip(1).collect();
    if matches!(args.as_slice(),[flag] if flag=="--help" || flag=="-h") {
        println!("{}", quick_lookup::USAGE);
        return;
    }
    let request = Request::parse(&args).unwrap_or_else(|err| {
        eprintln!("{err}");
        std::process::exit(2)
    });
    let payload = serde_json::to_string(&request).expect("serialize lookup request");
    let SingleInstanceOutcome::Primary {
        guard: _guard,
        mut messages,
    } = SingleInstance::acquire("leafdict", &payload).unwrap_or_else(|err| {
        eprintln!("Cannot open the Leafdict desktop session: {err}");
        std::process::exit(1)
    })
    else {
        return;
    };
    let app = gpui_platform::application();
    app.on_reopen(|cx| show_request(Request::Show, cx));
    app.run(move |cx| {
        cx.set_global(speech::RecordingPlayer::default());
        query_field::bind_keys(cx);
        cx.bind_keys([
            KeyBinding::new(secondary!("1"), ShowDictionary, Some("Leafdict")),
            KeyBinding::new(secondary!("2"), ShowWordBook, Some("Leafdict")),
            KeyBinding::new(secondary!("3"), ShowFlashcards, Some("Leafdict")),
            KeyBinding::new(secondary!("4"), ShowHistory, Some("Leafdict")),
            KeyBinding::new(secondary!("5"), ShowDictionaries, Some("Leafdict")),
            KeyBinding::new(secondary!(","), ShowSettings, Some("Leafdict")),
            KeyBinding::new("space", Open, Some("DesktopSettings")),
            KeyBinding::new(secondary!("q"), QuitLeafdict, Some("Leafdict")),
            KeyBinding::new(secondary!("k"), Find, Some("Leafdict")),
            KeyBinding::new(secondary!("shift-l"), LookupClipboard, Some("Leafdict")),
            KeyBinding::new("up", Previous, Some("ResultList && !NoteEditor")),
            KeyBinding::new("down", Next, Some("ResultList && !NoteEditor")),
            KeyBinding::new("1", GradeAgain, Some("GradeCard && !QueryField")),
            KeyBinding::new("2", GradeRemembered, Some("GradeCard && !QueryField")),
            KeyBinding::new("enter", Open, Some("Leafdict")),
            KeyBinding::new("escape", CancelNote, Some("NoteEditor")),
        ]);
        cx.set_menus([
            Menu::new("Leafdict").items([
                MenuItem::action("Settings…", ShowSettings),
                MenuItem::separator(),
                MenuItem::action("Quit Leafdict", QuitLeafdict),
            ]),
            Menu::new("Edit").items([
                MenuItem::os_action("Cut", query_field::Cut, OsAction::Cut),
                MenuItem::os_action("Copy", query_field::Copy, OsAction::Copy),
                MenuItem::os_action("Paste", query_field::Paste, OsAction::Paste),
                MenuItem::separator(),
                MenuItem::os_action("Select All", query_field::SelectAll, OsAction::SelectAll),
            ]),
            Menu::new("Lookup").items([
                MenuItem::action("Find Word…", Find),
                MenuItem::action("Look Up Copied Text", LookupClipboard),
            ]),
            Menu::new("View").items([
                MenuItem::action("Dictionary", ShowDictionary),
                MenuItem::action("Word Book", ShowWordBook),
                MenuItem::action("Flashcards", ShowFlashcards),
                MenuItem::action("History", ShowHistory),
                MenuItem::action("Dictionaries", ShowDictionaries),
            ]),
        ]);
        desktop::install(cx);
        if request != Request::Background || !desktop::available(cx) {
            show_request(
                if request == Request::Background {
                    Request::Show
                } else {
                    request
                },
                cx,
            );
        }
        cx.on_action(|_: &QuitLeafdict, cx| quit_app(cx));
        cx.on_action(|_: &ShowSettings, cx| {
            show_request(Request::Show, cx);
            if let Some(handle) = desk_window(cx) {
                let _ = handle.update(cx, |desk, window, cx| {
                    desk.show_page(Page::Settings, window, cx)
                });
            }
        });
        cx.spawn(async move |cx| {
            while let Some(payload) = messages.next().await {
                if let Ok(request) = serde_json::from_str(&payload)
                    && request != Request::Background
                {
                    cx.update(|cx| show_request(request, cx));
                }
            }
        })
        .detach();
    });
}

fn desk_window(cx: &App) -> Option<WindowHandle<Desk>> {
    cx.windows()
        .iter()
        .find_map(|window| window.downcast::<Desk>())
}

fn quit_app(cx: &mut App) {
    if let Some(handle) = desk_window(cx) {
        let _ = handle.update(cx, |desk, _, cx| desk.finish_note(cx));
    }
    cx.quit();
}

fn show_request(request: quick_lookup::Request, cx: &mut App) {
    let handle = desk_window(cx).unwrap_or_else(|| {
        let options = WindowOptions {
            app_id: Some("org.leafdict".into()),
            icon: Some(std::sync::Arc::new(
                image::load_from_memory(include_bytes!("../assets/brand/leafdict.png"))
                    .expect("bundled application icon")
                    .into_rgba8(),
            )),
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(920.), px(650.)),
                cx,
            ))),
            window_min_size: Some(size(px(640.), px(450.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Leafdict".into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(14.), px(15.))),
            }),
            window_background: if std::env::var_os("LEAFDICT_OPAQUE").is_none()
                && (cfg!(any(target_os = "macos", windows)) || cx.compositor_name() == "Wayland")
            {
                WindowBackgroundAppearance::Blurred
            } else {
                WindowBackgroundAppearance::Opaque
            },
            window_decorations: Some(WindowDecorations::Client),
            window_corner_preference: WindowCornerPreference::Round,
            backdrop_blur_radius: Some(px(22.)),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let desk = cx.new(|cx| Desk::new(window, cx));
            let weak = desk.downgrade();
            window.on_window_should_close(cx, move |_, cx| {
                let _ = weak.update(cx, |desk, cx| desk.finish_note(cx));
                true
            });
            desk
        })
        .expect("open Leafdict window")
    });
    handle
        .update(cx, |desk, window, cx| {
            desk.open_request(request, window, cx)
        })
        .expect("activate Leafdict");
}
