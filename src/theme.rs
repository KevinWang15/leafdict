use crate::library::ThemeMode;
use gpui::{App, Hsla, WindowAppearance, hsla, rgb};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub dark: bool,
    // Core solid surfaces
    pub chrome: u32,
    pub paper: u32,
    pub card: u32,
    pub panel: u32,
    pub track: u32,
    pub track_active: u32,
    pub track_active_border: u32,
    pub surface_muted: u32,
    pub row_hover: u32,

    // Borders & hairlines
    pub line: u32,
    pub line_soft: u32,
    pub line_strong: u32,
    pub divider_hover: u32,

    // Typography
    pub ink: u32,
    pub ink_heading: u32,
    pub ink_secondary: u32,
    pub muted: u32,
    pub dim: u32,
    pub inactive_title: u32,

    // Brand & sidebar rail
    pub brand_dot: u32,
    pub rail_active: u32,
    pub rail_hover: u32,
    pub rail_icon: u32,
    pub rail_icon_active: u32,
    pub rail_badge_bg: u32,
    pub rail_badge_active_bg: u32,
    pub rail_badge_fg: u32,
    pub match_selected_bg: u32,
    pub match_selected_border: u32,
    pub jump_border: u32,

    // Search input
    pub search_bg: u32,
    pub search_border: u32,
    pub search_focus_border: u32,
    pub keycap_bg: u32,
    pub keycap_border: u32,
    pub clear_hover: u32,

    // Controls & buttons
    pub btn_bg: u32,
    pub btn_border: u32,
    pub btn_fg: u32,
    pub btn_hover_bg: u32,
    pub btn_hover_border: u32,
    pub btn_active_bg: u32,

    pub primary_bg: u32,
    pub primary_border: u32,
    pub primary_fg: u32,
    pub primary_hover_bg: u32,
    pub primary_hover_border: u32,
    pub primary_active_bg: u32,

    pub sage_bg: u32,
    pub sage_border: u32,
    pub sage_fg: u32,
    pub sage_hover_bg: u32,
    pub sage_hover_border: u32,
    pub sage_active_bg: u32,

    pub terracotta_bg: u32,
    pub terracotta_border: u32,
    pub terracotta_fg: u32,
    pub terracotta_hover_bg: u32,
    pub terracotta_hover_border: u32,
    pub terracotta_active_bg: u32,

    pub danger_bg: u32,
    pub danger_border: u32,
    pub danger_fg: u32,
    pub danger_hover_bg: u32,
    pub danger_hover_border: u32,
    pub danger_active_bg: u32,

    pub remembered_bg: u32,
    pub remembered_border: u32,
    pub remembered_fg: u32,
    pub remembered_hover_bg: u32,
    pub remembered_hover_border: u32,

    // Reading details
    pub note_bg: u32,
    pub note_border: u32,
    pub note_accent: u32,
    pub note_label: u32,

    pub example_bg: u32,
    pub example_border: u32,
    pub example_bar: u32,
    pub example_translation: u32,

    pub classifier_bg: u32,
    pub classifier_border: u32,
    pub classifier_hover_bg: u32,
    pub classifier_hover_border: u32,

    pub link_fg: u32,
    pub form_hover_bg: u32,
    pub form_hover_border: u32,

    pub star_active: u32,
    pub star_hover: u32,
    pub star_empty: u32,

    pub switch_on: u32,
    pub switch_on_mono: u32,
    pub switch_off: u32,
    pub switch_knob: u32,

    pub scrollbar: u32,
    pub window_btn_fg: u32,
    pub window_btn_hover_rgba: u32,
    pub window_btn_active_rgba: u32,
    pub window_close_hover: u32,

    pub banner_bg: u32,
    pub banner_border: u32,
    pub banner_fg: u32,

    pub suggestion_bg: u32,
    pub suggestion_border: u32,
    pub suggestion_chip_bg: u32,
    pub suggestion_chip_border: u32,
    pub suggestion_chip_fg: u32,
    pub suggestion_chip_hover: u32,

    pub section_dots: [u32; 3],
    pub hover_popup_border: u32,
}

impl Theme {
    pub const LIGHT: Self = Self {
        dark: false,
        chrome: 0xf3f0ea,
        paper: 0xfaf9f5,
        card: 0xfcfbf8,
        panel: 0xf4f1ea,
        track: 0xebe7dd,
        track_active: 0xfcfbf8,
        track_active_border: 0xe3dfd6,
        surface_muted: 0xefece4,
        row_hover: 0xf6f4ee,

        line: 0xe3dfd6,
        line_soft: 0xe6e2d8,
        line_strong: 0xd8d4ca,
        divider_hover: 0xc6c1b5,

        ink: 0x1f2421,
        ink_heading: 0x1a1e1c,
        ink_secondary: 0x3f433e,
        muted: 0x6f6d66,
        dim: 0x8d8b83,
        inactive_title: 0x6e6c66,

        brand_dot: 0x526e55,
        rail_active: 0xe8e4d8,
        rail_hover: 0xebe7dd,
        rail_icon: 0x56554f,
        rail_icon_active: 0x2c332d,
        rail_badge_bg: 0xe5e1d6,
        rail_badge_active_bg: 0xdad5c7,
        rail_badge_fg: 0x5b5a54,
        match_selected_bg: 0xfcfbf7,
        match_selected_border: 0xe3dfd6,
        jump_border: 0xd8d3c8,

        search_bg: 0xffffff,
        search_border: 0xd4cfc5,
        search_focus_border: 0x8d8a82,
        keycap_bg: 0xf3f0ea,
        keycap_border: 0xe2ded4,
        clear_hover: 0xefece4,

        btn_bg: 0xfcfbf7,
        btn_border: 0xdad6cc,
        btn_fg: 0x2c302c,
        btn_hover_bg: 0xf2efe7,
        btn_hover_border: 0xc7c2b6,
        btn_active_bg: 0xe8e4d9,

        primary_bg: 0x323d35,
        primary_border: 0x29332b,
        primary_fg: 0xfaf9f5,
        primary_hover_bg: 0x252f27,
        primary_hover_border: 0x1e2720,
        primary_active_bg: 0x1a221c,

        sage_bg: 0xe3ece2,
        sage_border: 0xcad9c9,
        sage_fg: 0x3b5640,
        sage_hover_bg: 0xd8e5d7,
        sage_hover_border: 0xb8ccb7,
        sage_active_bg: 0xcedecf,

        terracotta_bg: 0xf5e5d9,
        terracotta_border: 0xe3c8b4,
        terracotta_fg: 0x9b5535,
        terracotta_hover_bg: 0xedd8c8,
        terracotta_hover_border: 0xd7b79f,
        terracotta_active_bg: 0xe6cbb7,

        danger_bg: 0xf7e7e0,
        danger_border: 0xe3c3b6,
        danger_fg: 0x9c4938,
        danger_hover_bg: 0xf1d9cf,
        danger_hover_border: 0xd8b0a0,
        danger_active_bg: 0xe8cabd,

        remembered_bg: 0x49694e,
        remembered_border: 0x3d5942,
        remembered_fg: 0xfaf9f5,
        remembered_hover_bg: 0x3d5942,
        remembered_hover_border: 0x324a36,

        note_bg: 0xfaf1e8,
        note_border: 0xe7d4c3,
        note_accent: 0xb56c49,
        note_label: 0x965132,

        example_bg: 0xf1f4f2,
        example_border: 0xe1e7e3,
        example_bar: 0x7a9386,
        example_translation: 0x575853,

        classifier_bg: 0xf3f7f2,
        classifier_border: 0xd0dccf,
        classifier_hover_bg: 0xe6efe5,
        classifier_hover_border: 0xaec4ad,

        link_fg: 0x3b5d82,
        form_hover_bg: 0xedf2f6,
        form_hover_border: 0xb5c9dc,

        star_active: 0xc98838,
        star_hover: 0xb57224,
        star_empty: 0xb8b4aa,

        switch_on: 0x526f56,
        switch_on_mono: 0x4b4e4a,
        switch_off: 0xd1ccc0,
        switch_knob: 0xfcfbf8,

        scrollbar: 0xbcb7ac,
        window_btn_fg: 0x52514c,
        window_btn_hover_rgba: 0x0000_0010,
        window_btn_active_rgba: 0x0000_001a,
        window_close_hover: 0xb84a48,

        banner_bg: 0xfaf1e8,
        banner_border: 0xe7d4c3,
        banner_fg: 0x8a4b2b,

        suggestion_bg: 0xf1f5f1,
        suggestion_border: 0xd8e2d7,
        suggestion_chip_bg: 0xfcfbf8,
        suggestion_chip_border: 0xc5d5c4,
        suggestion_chip_fg: 0x3b5941,
        suggestion_chip_hover: 0xe6efe5,

        section_dots: [0x4f6d56, 0x4a6584, 0x9c6644],
        hover_popup_border: 0xd3cec3,
    };

    /// Night Botanical — warm obsidian paper & dark slate-stone chrome with muted sage and terracotta.
    pub const DARK: Self = Self {
        dark: true,
        chrome: 0x191b19,
        paper: 0x20221f,
        card: 0x272a26,
        panel: 0x242723,
        track: 0x1a1c19,
        track_active: 0x323631,
        track_active_border: 0x434942,
        surface_muted: 0x2b2e2a,
        row_hover: 0x2a2d29,

        line: 0x323631,
        line_soft: 0x2c302b,
        line_strong: 0x3f443e,
        divider_hover: 0x525a52,

        ink: 0xeae7df,
        ink_heading: 0xf2efe7,
        ink_secondary: 0xc7c4bb,
        muted: 0x96948a,
        dim: 0x73726a,
        inactive_title: 0x908e85,

        brand_dot: 0x7ca680,
        rail_active: 0x292d28,
        rail_hover: 0x222522,
        rail_icon: 0x9a988f,
        rail_icon_active: 0xe4e2da,
        rail_badge_bg: 0x2c302b,
        rail_badge_active_bg: 0x373c36,
        rail_badge_fg: 0xbcbab0,
        match_selected_bg: 0x292d28,
        match_selected_border: 0x3c433b,
        jump_border: 0x3b403a,

        search_bg: 0x242723,
        search_border: 0x373b36,
        search_focus_border: 0x6c8c6f,
        keycap_bg: 0x2d302c,
        keycap_border: 0x3e423c,
        clear_hover: 0x323631,

        btn_bg: 0x292c28,
        btn_border: 0x3b403a,
        btn_fg: 0xe4e1d9,
        btn_hover_bg: 0x313530,
        btn_hover_border: 0x4b5249,
        btn_active_bg: 0x383d37,

        primary_bg: 0x4d7052,
        primary_border: 0x5c8261,
        primary_fg: 0xf5f4ee,
        primary_hover_bg: 0x597f5e,
        primary_hover_border: 0x6b9470,
        primary_active_bg: 0x436348,

        sage_bg: 0x243427,
        sage_border: 0x374f3b,
        sage_fg: 0x9fd0a5,
        sage_hover_bg: 0x2c3f2f,
        sage_hover_border: 0x446249,
        sage_active_bg: 0x213024,

        terracotta_bg: 0x382820,
        terracotta_border: 0x553b2f,
        terracotta_fg: 0xe6a580,
        terracotta_hover_bg: 0x433026,
        terracotta_hover_border: 0x684839,
        terracotta_active_bg: 0x32231c,

        danger_bg: 0x3b2523,
        danger_border: 0x593734,
        danger_fg: 0xe8978b,
        danger_hover_bg: 0x472d2a,
        danger_hover_border: 0x6b433f,
        danger_active_bg: 0x34201e,

        remembered_bg: 0x4a6e4f,
        remembered_border: 0x5a815f,
        remembered_fg: 0xf5f4ee,
        remembered_hover_bg: 0x567e5b,
        remembered_hover_border: 0x68936d,

        note_bg: 0x2e251e,
        note_border: 0x49392d,
        note_accent: 0xcf8760,
        note_label: 0xe5a782,

        example_bg: 0x232925,
        example_border: 0x333c36,
        example_bar: 0x678a74,
        example_translation: 0xa9a89f,

        classifier_bg: 0x242e26,
        classifier_border: 0x364739,
        classifier_hover_bg: 0x2b392e,
        classifier_hover_border: 0x48614c,

        link_fg: 0x89b4e0,
        form_hover_bg: 0x27303a,
        form_hover_border: 0x3f5266,

        star_active: 0xe0a552,
        star_hover: 0xf0ba68,
        star_empty: 0x52554e,

        switch_on: 0x58825e,
        switch_on_mono: 0x6c706a,
        switch_off: 0x3d413c,
        switch_knob: 0xf0eee6,

        scrollbar: 0x4c504a,
        window_btn_fg: 0xb2b0a8,
        window_btn_hover_rgba: 0xffff_ff14,
        window_btn_active_rgba: 0xffff_ff22,
        window_close_hover: 0xc44d4b,

        banner_bg: 0x32261f,
        banner_border: 0x523b2e,
        banner_fg: 0xe5a480,

        suggestion_bg: 0x232c25,
        suggestion_border: 0x344438,
        suggestion_chip_bg: 0x2a362c,
        suggestion_chip_border: 0x3f5443,
        suggestion_chip_fg: 0x9fd0a5,
        suggestion_chip_hover: 0x324235,

        section_dots: [0x74a37b, 0x7ba4cf, 0xcf8e64],
        hover_popup_border: 0x3e443d,
    };

    pub fn resolve(mode: ThemeMode, appearance: WindowAppearance) -> Self {
        let dark = match mode {
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
            ThemeMode::System => {
                if let Ok(val) = std::env::var("LEAFDICT_THEME") {
                    if val.eq_ignore_ascii_case("dark") {
                        return Self::DARK;
                    }
                    if val.eq_ignore_ascii_case("light") {
                        return Self::LIGHT;
                    }
                }
                matches!(
                    appearance,
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                )
            }
        };
        if dark { Self::DARK } else { Self::LIGHT }
    }

    pub fn window_appearance(self) -> WindowAppearance {
        if self.dark {
            WindowAppearance::Dark
        } else {
            WindowAppearance::Light
        }
    }

    /// Syncs `gpui::components::Theme` tokens with Leafdict's active palette so built-in
    /// GPUI components (`SplitPane`, etc.) blend seamlessly in Light and Dark mode.
    pub fn sync_gpui(self, cx: &mut App) {
        let mut gpui_theme = if self.dark {
            gpui::components::Theme::dark()
        } else {
            gpui::components::Theme::light()
        };
        gpui_theme.background = rgb(self.paper).into();
        gpui_theme.sidebar_bg = rgb(self.chrome).into();
        gpui_theme.sidebar_border = rgb(self.line).into();
        gpui_theme.surface = rgb(self.card).into();
        gpui_theme.surface_muted = rgb(self.surface_muted).into();
        gpui_theme.surface_hover = rgb(self.row_hover).into();
        gpui_theme.foreground = rgb(self.ink).into();
        gpui_theme.muted_foreground = rgb(self.muted).into();
        gpui_theme.border = rgb(self.line).into();
        gpui_theme.primary = rgb(self.brand_dot).into();
        gpui_theme.ring = rgb(self.brand_dot).into();
        gpui::components::Theme::set_global(gpui_theme, cx);
    }
}

/// Adapts light-themed inline MDict CSS colors cleanly for Dark Mode while preserving hue identity.
pub fn adapt_mdict_fg(color: Hsla, dark: bool) -> Hsla {
    if !dark || color.a < 0.05 {
        return color;
    }
    if color.l < 0.48 {
        let l = (0.94 - color.l * 0.65).clamp(0.66, 0.90);
        let s = (color.s * 0.85).min(0.68);
        hsla(color.h, s, l, color.a)
    } else {
        color
    }
}

/// Adapts light-themed MDict callout/highlight backgrounds into subtle rich dark surfaces.
pub fn adapt_mdict_bg(color: Hsla, dark: bool) -> Hsla {
    if !dark || color.a < 0.05 {
        return color;
    }
    if color.l > 0.68 {
        let l = (0.17 + (1.0 - color.l) * 0.35).clamp(0.16, 0.28);
        let s = (color.s * 0.65).min(0.45);
        hsla(color.h, s, l, color.a)
    } else {
        color
    }
}

/// Adapts light MDict hairline borders for dark surfaces.
pub fn adapt_mdict_border(color: Hsla, dark: bool) -> Hsla {
    if !dark || color.a < 0.05 {
        return color;
    }
    if color.l > 0.62 {
        let l = (0.28 + (1.0 - color.l) * 0.25).clamp(0.24, 0.42);
        let s = (color.s * 0.6).min(0.40);
        hsla(color.h, s, l, color.a)
    } else {
        color
    }
}
