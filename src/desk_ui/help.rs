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
            .w(px(260.))
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .py_2()
            .rounded(px(6.))
            .bg(rgb(0x303030))
            .shadow_md()
            .text_size(px(12.))
            .text_color(rgb(0xffffff))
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
                                .text_size(px(11.))
                                .text_color(rgb(0xd7d7d7))
                                .child(shortcut),
                        )
                    }),
            )
            .child(
                div()
                    .w(px(236.))
                    .flex_none()
                    .text_color(rgb(0xe8e8e8))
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
