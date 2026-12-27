mod extract;
mod popup;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as platform;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as platform;

pub use extract::PlatformStatus;

use crate::{
    catalog, desktop,
    lexicon::Lexicon,
    library::{HoverTrigger, Library, ReadingPrefs},
    mdict, quick_lookup,
};
use extract::{
    ProbeOutcome, TextSample, compute_popup_origin, extract_lookup, is_point_in_grace_zone,
};
use futures::{StreamExt, channel::mpsc};
use gpui::{
    App, AppContext as _, Bounds, DisplayId, Global, Pixels, Point, Size,
    WindowBackgroundAppearance, WindowBounds, WindowCornerPreference, WindowDecorations,
    WindowHandle, WindowKind, WindowOptions, point, px, size,
};
use popup::{HoverCard, PopupEntry};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const POPUP_WIDTH: f32 = 360.0;
const AUTO_DWELL: Duration = Duration::from_millis(380);
const MODIFIER_SETTLE: Duration = Duration::from_millis(110);
const DISMISS_DEBOUNCE: Duration = Duration::from_millis(180);

#[derive(Clone)]
struct WorkerShared {
    enabled: bool,
    trigger: HoverTrigger,
    /// Popup bounds in raw backend coordinate space (physical px on X11/Windows, logical pt on macOS).
    popup_rect: Option<(f32, f32, f32, f32)>,
    anchor: Option<(f32, f32)>,
}

enum WorkerEvent {
    Sample {
        sample: TextSample,
        x: i32,
        y: i32,
        physical_screen_width: Option<f32>,
    },
    Dismiss,
}

struct HoverRuntime {
    shared: Arc<Mutex<WorkerShared>>,
    prefs: ReadingPrefs,
    status: PlatformStatus,
    popup: Option<WindowHandle<HoverCard>>,
    active_word: Option<String>,
    /// Lazy lexicon used only when the main Leafdict window is closed (background tray mode).
    background_lex: Option<(Lexicon, Option<PathBuf>)>,
}

impl Global for HoverRuntime {}

fn library_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|dir| dir.join("Leafdict").join("library.json"))
}

pub fn load_startup_prefs() -> ReadingPrefs {
    library_path()
        .and_then(|path| Library::load(&path).ok())
        .map(|lib| lib.prefs)
        .unwrap_or_default()
}

pub fn install(prefs: ReadingPrefs, cx: &mut App) {
    let status = platform::initial_status();
    let shared = Arc::new(Mutex::new(WorkerShared {
        enabled: prefs.hover_lookup && status.supported,
        trigger: prefs.hover_trigger,
        popup_rect: None,
        anchor: None,
    }));

    let (tx, mut rx) = mpsc::unbounded();
    if status.supported {
        let worker_shared = shared.clone();
        std::thread::Builder::new()
            .name("leafdict-hover".into())
            .spawn(move || run_worker(worker_shared, tx))
            .ok();
    }

    cx.set_global(HoverRuntime {
        shared,
        prefs,
        status,
        popup: None,
        active_word: None,
        background_lex: None,
    });

    cx.spawn(async move |cx| {
        while let Some(event) = rx.next().await {
            cx.update(|cx| match event {
                WorkerEvent::Sample {
                    sample,
                    x,
                    y,
                    physical_screen_width,
                } => handle_sample(sample, x, y, physical_screen_width, cx),
                WorkerEvent::Dismiss => dismiss(cx),
            });
        }
    })
    .detach();
}

pub fn status(cx: &App) -> PlatformStatus {
    cx.global::<HoverRuntime>().status.clone()
}

pub fn enabled(cx: &App) -> bool {
    cx.global::<HoverRuntime>().prefs.hover_lookup
}

pub fn refresh_status(cx: &mut App) {
    let next = platform::initial_status();
    let runtime = cx.global_mut::<HoverRuntime>();
    runtime.status = next;
    if let Ok(mut shared) = runtime.shared.lock() {
        shared.enabled = runtime.prefs.hover_lookup && runtime.status.supported;
    }
    cx.refresh_windows();
}

pub fn request_permission(cx: &mut App) {
    let _ = platform::request_permission();
    refresh_status(cx);
}

pub fn sync_prefs(prefs: &ReadingPrefs, cx: &mut App) {
    let (supported, should_dismiss) = {
        let runtime = cx.global_mut::<HoverRuntime>();
        let was_enabled = runtime.prefs.hover_lookup;
        runtime.prefs = prefs.clone();
        let supported = runtime.status.supported;
        if let Ok(mut shared) = runtime.shared.lock() {
            shared.enabled = prefs.hover_lookup && supported;
            shared.trigger = prefs.hover_trigger;
        }
        (supported, was_enabled && !prefs.hover_lookup)
    };
    let _ = supported;
    if should_dismiss {
        dismiss(cx);
    }
    desktop::sync_hover(prefs.hover_lookup, cx);
}

pub fn invalidate_dictionary_cache(cx: &mut App) {
    if cx.has_global::<HoverRuntime>() {
        cx.global_mut::<HoverRuntime>().background_lex = None;
    }
}

pub fn on_main_window_opened(cx: &mut App) {
    // Release the background lexicon copy while the main window holds the live Lexicon.
    if cx.has_global::<HoverRuntime>() {
        cx.global_mut::<HoverRuntime>().background_lex = None;
    }
}

pub(super) fn clear_popup_state(cx: &mut App) {
    if !cx.has_global::<HoverRuntime>() {
        return;
    }
    let runtime = cx.global_mut::<HoverRuntime>();
    runtime.active_word = None;
    runtime.popup = None;
    if let Ok(mut shared) = runtime.shared.lock() {
        shared.popup_rect = None;
        shared.anchor = None;
    }
}

pub fn dismiss(cx: &mut App) {
    if !cx.has_global::<HoverRuntime>() {
        return;
    }
    let handle = {
        let runtime = cx.global_mut::<HoverRuntime>();
        runtime.active_word = None;
        if let Ok(mut shared) = runtime.shared.lock() {
            shared.popup_rect = None;
            shared.anchor = None;
        }
        runtime.popup.take()
    };
    if let Some(handle) = handle {
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        });
    }
}

pub fn toggle_enabled(cx: &mut App) -> bool {
    let next = !enabled(cx);
    if let Some(handle) = crate::desk_window(cx) {
        let _ = handle.update(cx, |desk, _, cx| {
            desk.library.prefs.hover_lookup = next;
            desk.persist();
            sync_prefs(&desk.library.prefs, cx);
            cx.notify();
        });
    } else {
        let mut prefs = cx.global::<HoverRuntime>().prefs.clone();
        prefs.hover_lookup = next;
        if let Some(path) = library_path()
            && let Ok(mut library) = Library::load(&path)
        {
            library.prefs.hover_lookup = next;
            let _ = library.write(&path);
        }
        sync_prefs(&prefs, cx);
    }
    next
}

pub(super) fn toggle_saved_word(key: &str, cx: &mut App) -> bool {
    if let Some(handle) = crate::desk_window(cx) {
        let mut saved = false;
        let _ = handle.update(cx, |desk, _, cx| {
            desk.library.toggle(key);
            desk.persist();
            saved = desk.library.saved.iter().any(|w| w == key);
            if desk.page == crate::Page::Saved {
                desk.navigate(crate::Page::Saved, cx);
            } else {
                cx.notify();
            }
        });
        saved
    } else if let Some(path) = library_path()
        && let Ok(mut library) = Library::load(&path)
    {
        library.toggle(key);
        let saved = library.saved.iter().any(|w| w == key);
        let _ = library.write(&path);
        saved
    } else {
        false
    }
}

pub(super) fn open_in_main_window(term: &str, cx: &mut App) {
    dismiss(cx);
    crate::show_request(quick_lookup::Request::Lookup(term.to_owned()), cx);
}

fn lookup_entries_for_sample(
    sample: &TextSample,
    cx: &mut App,
) -> Option<(String, Vec<PopupEntry>)> {
    if let Some(handle) = crate::desk_window(cx) {
        let mut out = None;
        let _ = handle.read_with(cx, |desk, _| {
            let Some((word, ids)) = extract_lookup(sample, &desk.lex) else {
                return;
            };
            let mut entries = Vec::new();
            for id in ids.into_iter().take(6) {
                let entry = &desk.lex.0[id];
                let saved = desk.library.saved.iter().any(|w| w == entry.key.as_str());
                let mdict_path = mdict::is_book(entry.source.title())
                    .then(|| desk.mdict_path(entry.source.title()))
                    .flatten();
                entries.push(PopupEntry::from_lex_entry(entry, saved, mdict_path));
            }
            if !entries.is_empty() {
                out = Some((word, entries));
            }
        });
        return out;
    }

    // Background tray mode (main window is closed): lazily initialize Lexicon + Catalog once.
    let saved_words: Vec<String> = library_path()
        .and_then(|path| Library::load(&path).ok())
        .map(|lib| lib.saved)
        .unwrap_or_default();

    let runtime = cx.global_mut::<HoverRuntime>();
    let (lex, dict_dir) = runtime.background_lex.get_or_insert_with(|| {
        let mut lex = Lexicon::bundled();
        let _ = catalog::Catalog::load(&mut lex);
        let dir = dirs::data_local_dir().map(|d| d.join("Leafdict").join("dictionaries"));
        (lex, dir)
    });

    let (word, ids) = extract_lookup(sample, lex)?;
    let mut entries = Vec::new();
    for id in ids.into_iter().take(6) {
        let entry = &lex.0[id];
        let saved = saved_words.iter().any(|w| w == entry.key.as_str());
        let mdict_path = mdict::is_book(entry.source.title())
            .then(|| {
                dict_dir
                    .as_ref()
                    .map(|dir| dir.join(format!("{}.sqlite", entry.source.title())))
            })
            .flatten();
        entries.push(PopupEntry::from_lex_entry(entry, saved, mdict_path));
    }
    if entries.is_empty() {
        None
    } else {
        Some((word, entries))
    }
}

struct PopupPlacement {
    display_id: DisplayId,
    display_index: usize,
    origin_local: Point<Pixels>,
    size_logical: Size<Pixels>,
    raw_rect: (f32, f32, f32, f32),
}

fn resolve_placement(
    raw_x: i32,
    raw_y: i32,
    popup_height: f32,
    physical_screen_width: Option<f32>,
    cx: &App,
) -> Option<PopupPlacement> {
    let displays = cx.displays();
    if displays.is_empty() {
        return None;
    }
    let pt = point(px(raw_x as f32), px(raw_y as f32));

    let (display_index, display) = if cfg!(target_os = "linux") {
        (0, displays[0].clone())
    } else {
        displays
            .iter()
            .enumerate()
            .find(|(_, d)| d.desktop_bounds().contains(&pt))
            .map(|(ix, d)| (ix, d.clone()))
            .unwrap_or_else(|| (0, displays[0].clone()))
    };

    // Map raw backend coordinates into display-local logical pixels and back to raw screen coords.
    let (scale, cursor_local, raw_origin_base) = if cfg!(windows) {
        let s = display.scale_factor().max(0.5);
        let desk = display.desktop_bounds();
        let local = (
            (raw_x as f32 - desk.origin.x.as_f32()) / s,
            (raw_y as f32 - desk.origin.y.as_f32()) / s,
        );
        (s, local, (desk.origin.x.as_f32(), desk.origin.y.as_f32()))
    } else if cfg!(target_os = "macos") {
        let desk = display.desktop_bounds();
        let local = (
            raw_x as f32 - desk.origin.x.as_f32(),
            raw_y as f32 - desk.origin.y.as_f32(),
        );
        (1.0, local, (desk.origin.x.as_f32(), desk.origin.y.as_f32()))
    } else {
        // Linux X11: GPUI divides physical screen pixels by its detected scale_factor.
        let logical_w = display.bounds().size.width.as_f32().max(1.0);
        let s = physical_screen_width
            .map(|phys_w| (phys_w / logical_w).clamp(0.5, 4.0))
            .unwrap_or(1.0);
        let local = (raw_x as f32 / s, raw_y as f32 / s);
        (s, local, (0.0, 0.0))
    };

    let vis = display.visible_bounds();
    let work_area = (
        vis.origin.x.as_f32(),
        vis.origin.y.as_f32(),
        vis.size.width.as_f32(),
        vis.size.height.as_f32(),
    );
    let (ox, oy) = compute_popup_origin(cursor_local, (POPUP_WIDTH, popup_height), work_area);

    let raw_rect = (
        raw_origin_base.0 + ox * scale,
        raw_origin_base.1 + oy * scale,
        POPUP_WIDTH * scale,
        popup_height * scale,
    );

    Some(PopupPlacement {
        display_id: display.id(),
        display_index,
        origin_local: point(px(ox), px(oy)),
        size_logical: size(px(POPUP_WIDTH), px(popup_height)),
        raw_rect,
    })
}

fn handle_sample(
    sample: TextSample,
    x: i32,
    y: i32,
    physical_screen_width: Option<f32>,
    cx: &mut App,
) {
    if !enabled(cx) {
        return;
    }
    let Some((word, entries)) = lookup_entries_for_sample(&sample, cx) else {
        // Only dismiss if an existing popup is open and the user wasn't hovering inside it.
        let outside_popup = cx
            .global::<HoverRuntime>()
            .shared
            .lock()
            .ok()
            .and_then(|s| s.popup_rect)
            .is_some_and(|(l, t, w, h)| {
                let fx = x as f32;
                let fy = y as f32;
                fx < l - 8.0 || fx > l + w + 8.0 || fy < t - 8.0 || fy > t + h + 8.0
            });
        if outside_popup {
            dismiss(cx);
        }
        return;
    };

    // If the exact same word is already displayed near this anchor, keep it steady.
    {
        let runtime = cx.global::<HoverRuntime>();
        if runtime.popup.is_some()
            && runtime
                .active_word
                .as_deref()
                .is_some_and(|w| w.eq_ignore_ascii_case(&word))
            && let Ok(shared) = runtime.shared.lock()
            && let Some((ax, ay)) = shared.anchor
            && (ax - x as f32).hypot(ay - y as f32) < 40.0
        {
            return;
        }
    }

    let popup_height = entries[0].estimated_height(entries.len() > 1);
    let Some(placement) = resolve_placement(x, y, popup_height, physical_screen_width, cx) else {
        return;
    };

    // Close any prior popup before opening at the new coordinates so sizing/DPI stay crisp.
    dismiss(cx);

    let prefs = cx.global::<HoverRuntime>().prefs.clone();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            placement.origin_local,
            placement.size_logical,
        ))),
        titlebar: None,
        focus: false,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        display_id: Some(placement.display_id),
        window_background: if std::env::var_os("LEAFDICT_OPAQUE").is_none()
            && (cfg!(any(target_os = "macos", windows)) || cx.compositor_name() == "Wayland")
        {
            WindowBackgroundAppearance::Transparent
        } else {
            WindowBackgroundAppearance::Opaque
        },
        window_decorations: Some(WindowDecorations::Client),
        always_on_top: true,
        skip_taskbar: true,
        non_activating: true,
        window_corner_preference: WindowCornerPreference::Round,
        ..Default::default()
    };

    let card_word = word.clone();
    let Ok(handle) = cx.open_window(options, |window, cx| {
        if let Some(display) = cx.displays().get(placement.display_index).cloned() {
            let bounds = Bounds::new(placement.origin_local, placement.size_logical);
            if !window.set_bounds_on_display(display.as_ref(), bounds, false) {
                let _ = window.move_on_display(display.as_ref(), placement.origin_local);
            }
        }
        cx.new(|_| HoverCard::new(card_word, entries, prefs))
    }) else {
        return;
    };

    let runtime = cx.global_mut::<HoverRuntime>();
    runtime.popup = Some(handle);
    runtime.active_word = Some(word);
    if let Ok(mut shared) = runtime.shared.lock() {
        shared.popup_rect = Some(placement.raw_rect);
        shared.anchor = Some((x as f32, y as f32));
    }
}

fn trigger_satisfied(trigger: HoverTrigger, ptr: extract::PointerState) -> bool {
    match trigger {
        HoverTrigger::Auto => true,
        HoverTrigger::Ctrl => ptr.ctrl && !ptr.alt,
        HoverTrigger::Alt => ptr.alt && !ptr.ctrl,
        HoverTrigger::Shift => ptr.shift && !ptr.ctrl && !ptr.alt,
    }
}

fn run_worker(shared: Arc<Mutex<WorkerShared>>, tx: mpsc::UnboundedSender<WorkerEvent>) {
    let mut backend = platform::Backend::new();
    if !backend.supported() {
        return;
    }

    let mut settled_pos: Option<(i32, i32)> = None;
    let mut settled_since = Instant::now();
    let mut last_probed: Option<(i32, i32)> = None;
    let mut outside_since: Option<Instant> = None;

    loop {
        let cfg = match shared.lock() {
            Ok(guard) => guard.clone(),
            Err(_) => return,
        };
        if !cfg.enabled {
            settled_pos = None;
            last_probed = None;
            outside_since = None;
            std::thread::sleep(Duration::from_millis(220));
            continue;
        }

        let sleep_ms = if cfg.popup_rect.is_some() { 45 } else { 55 };
        let Some(ptr) = backend.poll_pointer() else {
            std::thread::sleep(Duration::from_millis(180));
            continue;
        };

        let pt_f = (ptr.x as f32, ptr.y as f32);
        let inside_popup = cfg.popup_rect.is_some_and(|(l, t, w, h)| {
            pt_f.0 >= l - 6.0 && pt_f.0 <= l + w + 6.0 && pt_f.1 >= t - 6.0 && pt_f.1 <= t + h + 6.0
        });

        // Clicking outside dismisses an open popup immediately; dragging suppresses hover.
        if ptr.button_down {
            settled_pos = None;
            if cfg.popup_rect.is_some() && !inside_popup {
                let _ = tx.unbounded_send(WorkerEvent::Dismiss);
                last_probed = None;
                outside_since = None;
            }
            std::thread::sleep(Duration::from_millis(sleep_ms));
            continue;
        }

        // If popup is open, keep it alive while the pointer stays inside the card or bridge corridor.
        if let (Some(rect), Some(anchor)) = (cfg.popup_rect, cfg.anchor) {
            if inside_popup {
                outside_since = None;
                settled_pos = None;
                std::thread::sleep(Duration::from_millis(sleep_ms));
                continue;
            }
            if is_point_in_grace_zone(pt_f, anchor, rect) {
                outside_since = None;
            } else {
                let started = *outside_since.get_or_insert_with(Instant::now);
                if started.elapsed() >= DISMISS_DEBOUNCE {
                    let _ = tx.unbounded_send(WorkerEvent::Dismiss);
                    outside_since = None;
                    last_probed = None;
                }
            }
        } else {
            outside_since = None;
        }

        if !trigger_satisfied(cfg.trigger, ptr) {
            settled_pos = None;
            last_probed = None;
            std::thread::sleep(Duration::from_millis(sleep_ms));
            continue;
        }

        let now = Instant::now();
        match settled_pos {
            Some((sx, sy)) if (sx - ptr.x).abs() <= 4 && (sy - ptr.y).abs() <= 4 => {}
            _ => {
                settled_pos = Some((ptr.x, ptr.y));
                settled_since = now;
            }
        }

        let required_dwell = if cfg.trigger == HoverTrigger::Auto {
            AUTO_DWELL
        } else {
            MODIFIER_SETTLE
        };

        let already_probed =
            last_probed.is_some_and(|(lx, ly)| (lx - ptr.x).abs() <= 5 && (ly - ptr.y).abs() <= 5);

        if !already_probed && settled_since.elapsed() >= required_dwell {
            last_probed = Some((ptr.x, ptr.y));
            match backend.probe(ptr.x, ptr.y) {
                ProbeOutcome::OwnWindow => {}
                ProbeOutcome::Text(sample) => {
                    let _ = tx.unbounded_send(WorkerEvent::Sample {
                        sample,
                        x: ptr.x,
                        y: ptr.y,
                        physical_screen_width: backend.physical_screen_width(),
                    });
                }
                ProbeOutcome::Empty => {
                    if cfg.popup_rect.is_some() && !inside_popup {
                        let _ = tx.unbounded_send(WorkerEvent::Dismiss);
                    }
                }
            }
        }

        std::thread::sleep(Duration::from_millis(sleep_ms));
    }
}
