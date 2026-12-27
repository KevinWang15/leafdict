use super::*;
use crate::theme::Theme;

#[derive(Clone, Copy)]
pub(super) enum Material {
    Toolbar,
    Sidebar,
}

impl Material {
    pub(super) fn fill(self, theme: Theme) -> Rgba {
        let _ = self;
        rgb(theme.chrome)
    }
}

pub(super) fn drag_area(window: &Window, cx: &mut Context<Desk>) -> Div {
    div().h_full().when(!window.is_fullscreen(), |area| {
        area.window_control_area(WindowControlArea::Drag)
            .when(cfg!(target_os = "macos"), |area| {
                area.on_mouse_down(MouseButton::Left, |event, window, _| {
                    if event.click_count == 2 {
                        window.titlebar_double_click();
                    } else {
                        window.start_window_move();
                    }
                })
            })
            .when(cfg!(target_os = "linux"), |area| {
                area.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|desk, event: &MouseDownEvent, window, _| {
                        if event.click_count == 2 {
                            desk.title_drag_origin = None;
                            window.zoom_window();
                        } else {
                            desk.title_drag_origin = Some(event.position);
                        }
                    }),
                )
            })
            .when(
                cfg!(target_os = "linux") && window.window_controls().window_menu,
                |area| {
                    area.on_mouse_down(MouseButton::Right, |event, window, _| {
                        window.show_window_menu(event.position);
                    })
                },
            )
    })
}

impl Desk {
    pub(super) fn title_bar(
        &self,
        window: &Window,
        theme: Theme,
        cx: &mut Context<Self>,
        radius: Pixels,
    ) -> Div {
        let mac_lights = cfg!(target_os = "macos") && !window.is_fullscreen();
        let custom_controls = !window.is_fullscreen()
            && (cfg!(windows)
                || (cfg!(target_os = "linux")
                    && matches!(window.window_decorations(), Decorations::Client { .. })));
        let brand_width = self.sidebar_width(window, cx);
        let brand = drag_area(window, cx)
            .w(brand_width)
            .flex_none()
            .rounded_tl(radius)
            .border_r_1()
            .border_color(rgb(theme.line))
            .flex()
            .items_center()
            .gap(px(9.))
            .pl(px(if mac_lights { 79. } else { 13. }))
            .when(!mac_lights || brand_width >= px(195.), |brand| {
                brand.child(img(navigation::LOGO.clone()).size(px(25.)))
            })
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(5.))
                    .child(
                        div()
                            .font_weight(FontWeight::LIGHT)
                            .text_size(px(15.5))
                            .line_height(px(20.))
                            .child("Leafdict"),
                    )
                    .child(
                        div()
                            .mt(px(-1.))
                            .size(px(6.))
                            .rounded_full()
                            .bg(rgb(theme.brand_dot)),
                    ),
            );
        let mut bar = div()
            .h(px(46.))
            .flex_none()
            .flex()
            .items_center()
            .bg(Material::Toolbar.fill(theme))
            .rounded_tl(radius)
            .rounded_tr(radius)
            .border_b_1()
            .border_color(rgb(theme.line))
            .text_color(rgb(if window.is_window_active() {
                theme.ink
            } else {
                theme.inactive_title
            }))
            .child(brand)
            .child(self.command_bar(window, theme, cx));
        if custom_controls {
            let caps = window.window_controls();
            let maximized = window.is_maximized();
            bar = bar.child(div().w(px(1.)).h(px(18.)).bg(rgb(theme.line_strong)));
            for (area, label, bytes) in [
                (
                    WindowControlArea::Min,
                    "Minimize",
                    include_bytes!("../../assets/icons/window-min.svg").as_slice(),
                ),
                (
                    WindowControlArea::Max,
                    if maximized { "Restore" } else { "Maximize" },
                    if maximized {
                        include_bytes!("../../assets/icons/window-restore.svg").as_slice()
                    } else {
                        include_bytes!("../../assets/icons/window-max.svg").as_slice()
                    },
                ),
                (
                    WindowControlArea::Close,
                    "Close",
                    include_bytes!("../../assets/icons/window-close.svg").as_slice(),
                ),
            ] {
                if (area == WindowControlArea::Min && !caps.minimize)
                    || (area == WindowControlArea::Max && !caps.maximize)
                {
                    continue;
                }
                let close_hover = theme.window_close_hover;
                let btn_hover = theme.window_btn_hover_rgba;
                bar = bar.child(
                    div()
                        .id(label)
                        .group(label)
                        .role(Role::Button)
                        .aria_label(label)
                        .h_full()
                        .when(area == WindowControlArea::Close, |control| {
                            control.rounded_tr(radius)
                        })
                        .w(px(if cfg!(windows) { 44. } else { 36. }))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .window_control_area(area)
                        .hover(move |style| {
                            if area == WindowControlArea::Close {
                                style.bg(rgb(close_hover))
                            } else {
                                style.bg(rgba(btn_hover))
                            }
                        })
                        .child(
                            svg()
                                .static_data(label, bytes)
                                .size(px(11.5))
                                .text_color(rgb(theme.window_btn_fg))
                                .when(area == WindowControlArea::Close, |icon| {
                                    icon.group_hover(label, |style| style.text_color(rgb(0xffffff)))
                                }),
                        )
                        .when(!cfg!(windows), |control| {
                            control.on_click(cx.listener(move |desk, _, window, cx| match area {
                                WindowControlArea::Close => {
                                    desk.finish_note(cx);
                                    if !desktop::available(cx) {
                                        hover::dismiss(cx);
                                    }
                                    window.remove_window();
                                }
                                WindowControlArea::Min => window.minimize_window(),
                                WindowControlArea::Max => window.zoom_window(),
                                WindowControlArea::Drag => unreachable!(),
                            }))
                        }),
                );
            }
        }
        bar
    }
}

pub(super) fn resize_handles(window: &Window) -> Vec<Div> {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return vec![];
    };
    if !cfg!(target_os = "linux") || window.is_fullscreen() || window.is_maximized() {
        return vec![];
    }
    use ResizeEdge::*;
    [
        Top,
        Bottom,
        Left,
        Right,
        TopLeft,
        TopRight,
        BottomLeft,
        BottomRight,
    ]
    .into_iter()
    .filter_map(|edge| {
        let top = matches!(edge, Top | TopLeft | TopRight);
        let bottom = matches!(edge, Bottom | BottomLeft | BottomRight);
        let left = matches!(edge, Left | TopLeft | BottomLeft);
        let right = matches!(edge, Right | TopRight | BottomRight);
        if (top && tiling.top)
            || (bottom && tiling.bottom)
            || (left && tiling.left)
            || (right && tiling.right)
        {
            return None;
        }
        let cursor = match edge {
            Left | Right => CursorStyle::ResizeLeftRight,
            Top | Bottom => CursorStyle::ResizeUpDown,
            TopLeft | BottomRight => CursorStyle::ResizeUpLeftDownRight,
            TopRight | BottomLeft => CursorStyle::ResizeUpRightDownLeft,
        };
        let corner = (top || bottom) && (left || right);
        Some(
            div()
                .absolute()
                .cursor(cursor)
                .when(top, |d| d.top_0())
                .when(bottom, |d| d.bottom_0())
                .when(left, |d| d.left_0())
                .when(right, |d| d.right_0())
                .map(|d| {
                    if corner {
                        d.size(px(7.))
                    } else if top || bottom {
                        d.w_full().h(px(4.))
                    } else {
                        d.h_full().w(px(4.))
                    }
                })
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    window.start_window_resize(edge);
                }),
        )
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::Material;
    use crate::theme::Theme;

    #[test]
    fn chrome_surfaces_are_solid_in_both_light_and_dark_themes() {
        for material in [Material::Toolbar, Material::Sidebar] {
            let light = material.fill(Theme::LIGHT);
            assert!(light.r >= light.g && light.g >= light.b);
            assert!(light.r > 0.9 && light.b > 0.85);
            assert_eq!(light.a, 1.);

            let dark = material.fill(Theme::DARK);
            assert!(dark.r < 0.16 && dark.g < 0.16 && dark.b < 0.16);
            assert_eq!(dark.a, 1.);
        }
    }
}
