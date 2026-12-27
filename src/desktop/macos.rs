use super::*;
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

pub(super) struct Tray {
    _icon: TrayIcon,
    login: CheckMenuItem,
    hover: CheckMenuItem,
}

impl Tray {
    pub(super) fn install(login: bool, hover: bool, send: Sender, _: &App) -> anyhow::Result<Self> {
        let menu = Menu::new();
        let open = MenuItem::with_id("leaf-open", "Open Leafdict", true, None);
        let hover_item = CheckMenuItem::with_id("leaf-hover", HOVER, true, hover, None);
        let login_item = CheckMenuItem::with_id("leaf-login", LOGIN, true, login, None);
        let quit = MenuItem::with_id("leaf-quit", "Quit Leafdict", true, None);
        menu.append_items(&[
            &open,
            &hover_item,
            &login_item,
            &PredefinedMenuItem::separator(),
            &quit,
        ])?;
        let image = image::load_from_memory(include_bytes!("../../assets/brand/menu-book.png"))?
            .into_rgba8();
        let (width, height) = image.dimensions();
        let icon = Icon::from_rgba(image.into_raw(), width, height)?;
        let icon = TrayIconBuilder::new()
            .with_tooltip(APP)
            .with_menu(Box::new(menu))
            .with_icon_templated(icon)
            .with_autosave_name("org.leafdict.menu")
            .build()?;
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let command = match event.id.0.as_str() {
                "leaf-open" => Command::Open,
                "leaf-hover" => Command::ToggleHover,
                "leaf-login" => Command::Toggle,
                "leaf-quit" => Command::Quit,
                _ => return,
            };
            let _ = send.unbounded_send(command);
        }));
        Ok(Self {
            _icon: icon,
            login: login_item,
            hover: hover_item,
        })
    }

    pub(super) fn sync(&self, enabled: bool, hover: bool, _: &App) -> anyhow::Result<()> {
        self.login.set_checked(enabled);
        self.hover.set_checked(hover);
        Ok(())
    }
}
