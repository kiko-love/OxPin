use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, px, rgb};
use oxpin_config::Appearance;

pub fn apply(appearance: Appearance, cx: &mut App) {
    match appearance {
        Appearance::System => Theme::sync_system_appearance(None, cx),
        Appearance::Light => Theme::change(ThemeMode::Light, None, cx),
        Appearance::Dark => Theme::change(ThemeMode::Dark, None, cx),
    }
    Theme::update(cx, |t| {
        let dark = t.is_dark();
        t.font_family = "Microsoft YaHei UI".into();
        t.font_size = px(14.);
        t.radius = px(7.);
        t.radius_lg = px(10.);
        t.background = rgb(if dark { 0x18191b } else { 0xfafafa }).into();
        t.sidebar = rgb(if dark { 0x202124 } else { 0xf2f3f5 }).into();
        t.title_bar = t.sidebar;
        t.primary = rgb(0xff7a00).into();
        t.primary_hover = rgb(0xff912b).into();
        t.primary_active = rgb(0xf26b00).into();
        t.primary_foreground = rgb(0x261505).into();
        t.button_primary = t.primary;
        t.button_primary_foreground = t.primary_foreground;
        t.button_primary_active = t.primary_active;
        t.button_primary_hover = t.primary_hover;
        t.ring = t.primary;
        t.sidebar_primary = t.primary;
        t.sidebar_primary_foreground = t.primary_foreground;
        t.sidebar_accent = rgb(if dark { 0x482e1c } else { 0xffe7d2 }).into();
        t.sidebar_accent_foreground = rgb(if dark { 0xffb36c } else { 0x953f04 }).into();
    });
}

/// 选区使用与背景主题无关的高对比色。
pub fn snap() -> Hsla {
    rgb(0x2795ff).into()
}
