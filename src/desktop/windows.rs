use super::*;
use gpui::{TrayEvent, TrayIconData, TrayIconOptions, TrayMenuItem};

pub(super) struct Tray;

fn menu(login: bool, hover: bool) -> Vec<TrayMenuItem> {
    vec![
        TrayMenuItem::action("open", "Open Leafdict"),
        TrayMenuItem::check("hover", HOVER, hover),
        TrayMenuItem::check("login", LOGIN, login),
        TrayMenuItem::separator(),
        TrayMenuItem::action("quit", "Quit Leafdict"),
    ]
}

impl Tray {
    pub(super) fn install(
        login: bool,
        hover: bool,
        send: Sender,
        cx: &App,
    ) -> anyhow::Result<Self> {
        let image = icon()?;
        let icon = TrayIconData::from_rgba(image.width(), image.height(), image.into_raw())?;
        cx.set_tray_icon(TrayIconOptions::new(APP, icon).menu(menu(login, hover)))?;
        cx.on_tray_event(move |event, _| {
            let command = match event {
                TrayEvent::LeftClick | TrayEvent::DoubleClick => Command::Open,
                TrayEvent::MenuItem(id) => match id.as_ref() {
                    "open" => Command::Open,
                    "hover" => Command::ToggleHover,
                    "login" => Command::Toggle,
                    "quit" => Command::Quit,
                    _ => return,
                },
                _ => return,
            };
            let _ = send.unbounded_send(command);
        });
        Ok(Self)
    }

    pub(super) fn sync(&self, login: bool, hover: bool, cx: &App) -> anyhow::Result<()> {
        cx.update_tray_menu(menu(login, hover))
    }
}
