use gpui_kit::{
    App, Context, Div, Hsla, ParentElement, Styled, Window,
    assets::IconName as Glyph,
    component::{
        ActiveTheme, Icon, Selectable, Sizable, StyledExt, Theme, ThemeMode, TitleBar,
        button::{Button, ButtonVariants},
        h_flex,
    },
    div, px, rgb,
};
use oxpin_config::Appearance;

pub fn apply(appearance: Appearance, cx: &mut App) {
    match appearance {
        Appearance::System => Theme::sync_system_appearance(None, cx),
        Appearance::Light => Theme::change(ThemeMode::Light, None, cx),
        Appearance::Dark => Theme::change(ThemeMode::Dark, None, cx),
    }
    Theme::update(cx, |t| {
        let dark = t.is_dark();
        t.font_family = if cfg!(target_os = "macos") {
            "PingFang SC"
        } else if cfg!(target_os = "linux") {
            "Noto Sans CJK SC"
        } else {
            "Microsoft YaHei UI"
        }
        .into();
        t.font_size = px(14.);
        t.radius = px(7.);
        t.radius_lg = px(11.);
        let tone = |light, night| Hsla::from(rgb(if dark { night } else { light }));
        t.background = tone(0xffffff, 0x20242c);
        t.foreground = tone(0x182335, 0xf2f5fa);
        t.muted_foreground = tone(0x56657a, 0xaab8ca);
        t.muted = tone(0xeff3f8, 0x151920);
        t.border = tone(0xdde4ed, 0x363e4b);
        t.input = tone(0xcfd8e4, 0x495464);
        t.sidebar = tone(0xf6f8fb, 0x191d24);
        t.sidebar_border = t.border;
        t.sidebar_foreground = t.foreground;
        t.title_bar = t.background;
        t.title_bar_border = t.border;
        t.popover = t.background;
        t.popover_foreground = t.foreground;
        t.sidebar_accent = tone(0xffead6, 0x50331d);
        t.sidebar_accent_foreground = tone(0x923c02, 0xffbf80);
        t.accent = tone(0xe9eff6, 0x323b48);
        t.accent_foreground = t.foreground;
        t.secondary = t.muted;
        t.secondary_foreground = t.foreground;
        t.secondary_hover = t.accent;
        t.secondary_active = t.sidebar_accent;
        t.button = t.background;
        t.button_foreground = t.foreground;
        t.button_hover = t.accent;
        t.button_active = t.sidebar_accent;
        t.primary = tone(0xff922e, 0xffa34a);
        t.primary_hover = tone(0xffa74d, 0xffb569);
        t.primary_active = tone(0xf68118, 0xfa8d29);
        t.primary_foreground = rgb(0x301a06).into();
        t.button_primary = t.primary;
        t.button_primary_foreground = t.primary_foreground;
        t.button_primary_active = t.primary_active;
        t.button_primary_hover = t.primary_hover;
        t.ring = t.primary;
        t.sidebar_primary = t.primary;
        t.sidebar_primary_foreground = t.primary_foreground;
    });
}

/// Reuse the same compact mark in native title bars and floating panels.
pub fn mark(icon: Glyph, cx: &App) -> Div {
    h_flex()
        .flex_none()
        .justify_center()
        .size(px(21.))
        .rounded(px(6.))
        .bg(cx.theme().primary)
        .child(
            Icon::new(icon)
                .size(px(15.))
                .text_color(cx.theme().primary_foreground),
        )
}

pub fn title(label: &'static str, cx: &App) -> TitleBar {
    TitleBar::new().child(
        h_flex()
            .gap_2()
            .child(mark(Glyph::ScanLine, cx))
            .child(div().font_semibold().child("OxPin"))
            .child(div().h(px(13.)).w(px(1.)).bg(cx.theme().border))
            .child(div().text_color(cx.theme().muted_foreground).child(label)),
    )
}

pub fn heading(label: impl Into<gpui_kit::SharedString>) -> Div {
    div()
        .font_semibold()
        .text_size(px(16.))
        .truncate()
        .child(label.into())
}

pub fn badge(label: impl Into<gpui_kit::SharedString>, cx: &App) -> Div {
    div()
        .flex_none()
        .rounded_md()
        .px_2()
        .py_0p5()
        .text_xs()
        .bg(cx.theme().sidebar_accent)
        .text_color(cx.theme().sidebar_accent_foreground)
        .child(label.into())
}

pub fn choice(button: Button, active: bool, cx: &App) -> Button {
    let button = button.selected(active).aria_selected(active);
    if active {
        button
            .ghost()
            .border_1()
            .border_color(cx.theme().primary)
            .bg(cx.theme().sidebar_accent)
            .text_color(cx.theme().sidebar_accent_foreground)
    } else {
        button.outline()
    }
}

/// Show the actual preview scale. The middle control restores fit-to-window.
pub fn zoom<V: 'static>(
    scale: f32,
    action: fn(&mut V, &'static str, &mut Window, &mut Context<V>),
    cx: &Context<V>,
) -> Div {
    let b = |id: &'static str| {
        Button::new(id)
            .small()
            .ghost()
            .h(px(26.))
            .on_click(cx.listener(move |v, _, w, cx| action(v, id, w, cx)))
    };
    h_flex()
        .flex_none()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .p(px(2.))
        .child(
            b("minus")
                .w(px(27.))
                .icon(Icon::new(Glyph::Minus))
                .tooltip("缩小  −"),
        )
        .child(
            b("fit")
                .min_w(px(56.))
                .label(format!("{:.0}%", (scale * 100.).max(1.)))
                .tooltip("适合窗口  0"),
        )
        .child(
            b("plus")
                .w(px(27.))
                .icon(Icon::new(Glyph::Plus))
                .tooltip("放大  +"),
        )
}

/// 选区使用与背景主题无关的高对比色。
pub fn snap() -> Hsla {
    rgb(0x2795ff).into()
}
