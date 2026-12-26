use super::*;

#[derive(Clone)]
struct ControlHint {
    label: &'static str,
    detail: &'static str,
    shortcut: Option<&'static str>,
}

impl Render for ControlHint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(264.))
            .flex()
            .flex_col()
            .gap(px(5.))
            .px_3()
            .py(px(9.))
            .rounded(px(8.))
            .bg(rgb(0x282d29))
            .border_1()
            .border_color(rgba(0xffffff1a))
            .shadow_md()
            .text_size(px(12.))
            .text_color(rgb(0xfaf9f5))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(self.label))
                    .when_some(self.shortcut, |row, shortcut| {
                        row.child(
                            div()
                                .px(px(5.))
                                .py(px(1.))
                                .rounded(px(4.))
                                .bg(rgba(0xffffff18))
                                .text_size(px(10.5))
                                .text_color(rgb(0xe7e4dc))
                                .child(shortcut),
                        )
                    }),
            )
            .child(
                div()
                    .w(px(240.))
                    .flex_none()
                    .line_height(px(16.5))
                    .text_color(rgb(0xd4d1c8))
                    .child(self.detail),
            )
    }
}

pub(super) trait ControlHelp {
    fn help(
        self,
        label: &'static str,
        detail: &'static str,
        shortcut: Option<&'static str>,
    ) -> Self;
}

impl ControlHelp for Stateful<Div> {
    fn help(
        self,
        label: &'static str,
        detail: &'static str,
        shortcut: Option<&'static str>,
    ) -> Self {
        let hint = ControlHint {
            label,
            detail,
            shortcut,
        };
        self.role(Role::Button)
            .aria_label(label)
            .aria_description(detail)
            .when_some(shortcut, |button, shortcut| {
                button.aria_keyshortcuts(shortcut)
            })
            .tooltip(move |_, cx| cx.new(|_| hint.clone()).into())
    }
}
