use super::*;
use ksni::{
    blocking::TrayMethods,
    menu::{CheckmarkItem, StandardItem},
};

struct Item {
    login: bool,
    hover: bool,
    pixels: image::RgbaImage,
    send: Sender,
}

impl ksni::Tray for Item {
    fn id(&self) -> String {
        "org.leafdict".into()
    }
    fn title(&self) -> String {
        APP.into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![ksni::Icon {
            width: self.pixels.width() as i32,
            height: self.pixels.height() as i32,
            data: self
                .pixels
                .pixels()
                .flat_map(|p| [p[3], p[0], p[1], p[2]])
                .collect(),
        }]
    }
    fn activate(&mut self, _: i32, _: i32) {
        let _ = self.send.unbounded_send(Command::Open);
    }
    fn watcher_online(&self) {
        let _ = self.send.unbounded_send(Command::Host(true));
    }
    fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
        let _ = self.send.unbounded_send(Command::Host(false));
        true
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        let item = |label: &str, command| {
            StandardItem {
                label: label.into(),
                activate: Box::new(move |tray: &mut Self| {
                    let _ = tray.send.unbounded_send(command);
                }),
                ..Default::default()
            }
            .into()
        };
        vec![
            item("Open Leafdict", Command::Open),
            CheckmarkItem {
                label: HOVER.into(),
                checked: self.hover,
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.send.unbounded_send(Command::ToggleHover);
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: LOGIN.into(),
                checked: self.login,
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.send.unbounded_send(Command::Toggle);
                }),
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            item("Quit Leafdict", Command::Quit),
        ]
    }
}

pub(super) struct Tray(ksni::blocking::Handle<Item>);

impl Tray {
    pub(super) fn install(login: bool, hover: bool, send: Sender, _: &App) -> anyhow::Result<Self> {
        Ok(Self(
            Item {
                login,
                hover,
                pixels: icon()?,
                send,
            }
            .assume_sni_available(true)
            .spawn()?,
        ))
    }
    pub(super) fn sync(&self, login: bool, hover: bool, _: &App) -> anyhow::Result<()> {
        self.0
            .update(|item| {
                item.login = login;
                item.hover = hover;
            })
            .ok_or_else(|| anyhow::anyhow!("Tray disconnected"))
    }
}
