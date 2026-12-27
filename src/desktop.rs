use futures::{StreamExt, channel::mpsc};
use gpui::{App, AutostartOptions, Global, QuitMode};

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

const LOGIN: &str = "Launch at login";
const HOVER: &str = "Hover-to-lookup";
const APP: &str = "Leafdict";

#[derive(Clone, Copy)]
enum Command {
    Open,
    Toggle,
    ToggleHover,
    Quit,
    #[cfg(target_os = "linux")]
    Host(bool),
}

type Sender = mpsc::UnboundedSender<Command>;

pub struct Desktop {
    tray: Option<platform::Tray>,
    online: bool,
    pub login: bool,
    pub hover: bool,
    pub error: Option<String>,
}
impl Global for Desktop {}

pub fn available(cx: &App) -> bool {
    cx.global::<Desktop>().online
}

fn registration() -> AutostartOptions {
    AutostartOptions::new(APP).args(["--background"])
}

pub fn install(hover: bool, cx: &mut App) {
    let (send, mut events) = mpsc::unbounded();
    let state = cx.is_launch_at_login(APP);
    let login = state.as_ref().copied().unwrap_or(false);
    let tray = platform::Tray::install(login, hover, send, cx)
        .map_err(|err| eprintln!("Tray unavailable: {err}"))
        .ok();
    let online = tray.is_some();
    cx.set_global(Desktop {
        tray,
        online,
        login,
        hover,
        error: state.err().map(|err| err.to_string()),
    });
    set_close_behavior(online, cx);
    cx.spawn(async move |cx| {
        while let Some(command) = events.next().await {
            cx.update(|cx| match command {
                Command::Open => super::show_request(super::quick_lookup::Request::Show, cx),
                Command::Quit => super::quit_app(cx),
                Command::ToggleHover => {
                    super::hover::toggle_enabled(cx);
                }
                Command::Toggle => {
                    if !toggle(cx) {
                        super::show_request(super::quick_lookup::Request::Show, cx);
                        if let Some(handle) = super::desk_window(cx) {
                            let _ = handle.update(cx, |desk, window, cx| {
                                desk.show_page(super::Page::Settings, window, cx)
                            });
                        }
                    }
                }
                #[cfg(target_os = "linux")]
                Command::Host(online) => {
                    cx.global_mut::<Desktop>().online = online;
                    set_close_behavior(online, cx);
                    cx.refresh_windows();
                    if !online && super::desk_window(cx).is_none() {
                        cx.spawn(async |cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_secs(5))
                                .await;
                            cx.update(|cx| {
                                if !available(cx) && super::desk_window(cx).is_none() {
                                    super::show_request(super::quick_lookup::Request::Show, cx);
                                }
                            });
                        })
                        .detach();
                    }
                }
            });
        }
    })
    .detach();
}

fn set_close_behavior(online: bool, cx: &mut App) {
    cx.set_quit_mode(if online {
        QuitMode::Explicit
    } else {
        QuitMode::LastWindowClosed
    });
}

pub fn toggle(cx: &mut App) -> bool {
    let change = cx
        .is_launch_at_login(APP)
        .and_then(|enabled| cx.set_launch_at_login(registration(), !enabled));
    let state = cx.is_launch_at_login(APP);
    let mut error = change.err().map(|err| err.to_string());
    if let Ok(enabled) = state {
        let hover = cx.global::<Desktop>().hover;
        cx.global_mut::<Desktop>().login = enabled;
        if let Some(tray) = &cx.global::<Desktop>().tray
            && let Err(err) = tray.sync(enabled, hover, cx)
        {
            error.get_or_insert_with(|| err.to_string());
        }
    } else {
        error = error.or_else(|| state.err().map(|err| err.to_string()));
    }
    let ok = error.is_none();
    cx.global_mut::<Desktop>().error = error;
    cx.refresh_windows();
    ok
}

pub fn sync_hover(enabled: bool, cx: &mut App) {
    if !cx.has_global::<Desktop>() {
        return;
    }
    let login = cx.global::<Desktop>().login;
    cx.global_mut::<Desktop>().hover = enabled;
    if let Some(tray) = &cx.global::<Desktop>().tray {
        let _ = tray.sync(login, enabled, cx);
    }
}

#[cfg(not(target_os = "macos"))]
fn icon() -> anyhow::Result<image::RgbaImage> {
    Ok(image::load_from_memory(include_bytes!("../assets/brand/toolbar.png"))?.into_rgba8())
}
