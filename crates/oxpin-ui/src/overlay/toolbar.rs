//! 工具栏保留独立状态，拖动选区和绘制时不重新构造颜色选择器。
use super::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    assets::IconName as Glyph,
    component::{
        ActiveTheme, Disableable, Icon, Selectable, Sizable,
        button::{Button, ButtonVariants},
        color_picker::{ColorPicker, ColorPickerState},
        h_flex,
        popover::Popover,
        slider::{Slider, SliderState},
        v_flex,
    },
};
pub(super) const WIDTH: f32 = 834.;
const COMPACT: f32 = 730.;
pub(super) const HEIGHT: f32 = 48.;
const MAIN: [(Tool, Glyph, &str); 10] = [
    (Tool::Select, Glyph::MousePointer2, "选择、移动和编辑  V"),
    (Tool::Rectangle, Glyph::Square, "矩形"),
    (Tool::Ellipse, Glyph::Circle, "椭圆"),
    (Tool::Arrow, Glyph::ArrowUpRight, "箭头  A"),
    (Tool::Pen, Glyph::Pencil, "画笔  B"),
    (Tool::Highlighter, Glyph::Highlighter, "荧光笔"),
    (Tool::Text, Glyph::Type, "文字  T"),
    (Tool::Number, Glyph::Hash, "自动序号  N"),
    (Tool::Mosaic, Glyph::Grid2x2, "马赛克  M"),
    (
        Tool::Redact,
        Glyph::Shield,
        "纯色遮盖 · 同步遮盖 OCR 和取色",
    ),
];
const MORE: [(Tool, Glyph, &str); 9] = [
    (Tool::Select, Glyph::MousePointer2, "选择  V"),
    (Tool::Line, Glyph::Minus, "直线"),
    (Tool::Dash, Glyph::SquareDashed, "虚线"),
    (Tool::Blur, Glyph::Droplets, "模糊"),
    (Tool::Zoom, Glyph::ZoomIn, "局部放大 2×"),
    (Tool::Spotlight, Glyph::Focus, "聚光灯"),
    (Tool::Ruler, Glyph::Ruler, "距离标尺"),
    (Tool::Eraser, Glyph::Eraser, "删除标注"),
    (Tool::Redact, Glyph::Shield, "纯色遮盖"),
];
const COLORS: [u32; 7] = [
    0xff4d4f, 0xff8a00, 0xfadb14, 0x1677ff, 0x52c41a, 0xffffff, 0x171717,
];

pub(super) struct Tools {
    owner: WeakEntity<OverlayWindow>,
    pub tool: Tool,
    more: bool,
    pub selected: bool,
    pub can_redo: bool,
    color: Entity<ColorPickerState>,
    width: Entity<SliderState>,
    pub can_undo: bool,
    pub adjusting: bool,
}

impl Tools {
    pub fn new(
        owner: WeakEntity<OverlayWindow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let color = cx.new(|cx| ColorPickerState::new(window, cx).default_value(rgb(COLORS[0])));
        let width = cx.new(|_| {
            SliderState::new()
                .min(1.)
                .max(24.)
                .step(1.)
                .default_value(4.)
        });
        cx.observe(&width, |_, _, cx| cx.notify()).detach();
        Self {
            owner,
            tool: Tool::Select,
            more: false,
            selected: false,
            can_redo: false,
            color,
            width,
            can_undo: false,
            adjusting: false,
        }
    }

    pub fn brush(&self, cx: &App) -> (Tool, Style) {
        let c = self
            .color
            .read(cx)
            .value()
            .unwrap_or_else(|| rgb(COLORS[0]).into())
            .to_rgb();
        let color = [c.r, c.g, c.b, c.a].map(|value| (value * 255.).round() as u8);
        (
            self.tool,
            Style {
                color,
                width: self.width.read(cx).value().start(),
            },
        )
    }

    pub fn show_main_tools(&mut self) {
        self.more = false;
    }

    pub fn editing_style(&self, cx: &App) -> bool {
        self.adjusting || self.color.read(cx).is_open()
    }

    fn width_button(&self, cx: &Context<Self>) -> impl IntoElement {
        let width = self.width.clone();
        let label = format!("{} px", width.read(cx).value().start());
        Popover::new("stroke-width")
            .trigger(
                Button::new("width")
                    .small()
                    .ghost()
                    .icon(Icon::new(Glyph::SlidersHorizontal))
                    .label(label)
                    .tooltip("线宽"),
            )
            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                this.adjusting = *open;
                cx.notify();
            }))
            .content(move |_, _, cx| {
                let value = width.read(cx).value().start();
                v_flex()
                    .w(px(208.))
                    .gap_3()
                    .p_2()
                    .child(
                        h_flex()
                            .justify_between()
                            .child("线宽")
                            .child(format!("{value} px")),
                    )
                    .child(Slider::new(&width).accessibility_label("线宽"))
                    .child(h_flex().gap_2().children([2, 4, 8, 12].map(|n| {
                        let width = width.clone();
                        Button::new(("preset", n as usize))
                            .flex_1()
                            .small()
                            .label(n.to_string())
                            .selected(value == n as f32)
                            .on_click(move |_, w, cx| {
                                width.update(cx, |state, cx| state.set_value(n as f32, w, cx))
                            })
                    })))
            })
    }
}

impl Render for Tools {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wide = self.owner.upgrade().is_some_and(|view| {
            let view = view.read(cx);
            view.selection.is_some_and(|r| {
                view.selection_viewport(r, view.frame_scale(window)).width() >= WIDTH + 12.
            })
        });
        let action = |id: &'static str, icon, caption: &'static str| {
            Button::new(id)
                .with_size(px(28.))
                .icon(Icon::new(icon).size(px(16.)))
                .when(wide, |b| b.small().h(px(30.)).px_2().label(caption))
        };
        let border = cx.theme().border;
        let divider = || div().flex_none().h(px(18.)).w(px(1.)).mx(px(2.)).bg(border);
        let mut bar = h_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap(px(2.))
            .flex_wrap();
        let tools = if self.more {
            MORE.as_slice()
        } else {
            MAIN.as_slice()
        };
        for &(tool, icon, name) in tools {
            bar = bar.child(
                Button::new(name)
                    .ghost()
                    .with_size(px(26.))
                    .icon(Icon::new(icon).text_color(if tool == self.tool {
                        cx.theme().sidebar_accent_foreground
                    } else {
                        cx.theme().foreground
                    }))
                    .tooltip(name)
                    .selected(tool == self.tool)
                    .aria_selected(tool == self.tool)
                    .accessibility_label(name)
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.tool = tool;
                        let _ = this.owner.update(cx, |ov, cx| {
                            ov.edit.selected = None;
                            ov.edit.picking = false;
                            w.focus(&ov.focus, cx);
                            cx.notify()
                        });
                        this.selected = false;
                        cx.notify()
                    })),
            );
        }
        bar = bar
            .child(
                Button::new("more")
                    .ghost()
                    .with_size(px(28.))
                    .icon(Icon::new(if self.more {
                        Glyph::ArrowLeft
                    } else {
                        Glyph::Ellipsis
                    }))
                    .tooltip(if self.more {
                        "常用工具"
                    } else {
                        "更多工具 · 直线、模糊、放大、标尺"
                    })
                    .selected(self.more)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.more = !this.more;
                        cx.notify()
                    })),
            )
            .child(divider())
            .child(
                ColorPicker::new(&self.color)
                    .small()
                    .accessibility_label("标注颜色")
                    .featured_colors(COLORS.map(|v| rgb(v).into()).to_vec()),
            )
            .child(self.width_button(cx));
        if self.selected {
            bar = bar.child(
                Button::new("apply")
                    .with_size(px(28.))
                    .ghost()
                    .icon(Icon::new(Glyph::Check))
                    .tooltip("应用颜色及线宽到所选标注")
                    .on_click(cx.listener(|this, _, w, cx| {
                        let style = this.brush(cx).1;
                        let owner = this.owner.clone();
                        let Some(v) = owner.upgrade() else {
                            return;
                        };
                        let scale = v.read(cx).frame_scale(w);
                        cx.defer(move |cx| {
                            let _ = owner.update(cx, |ov, cx| ov.apply_style(style, scale, cx));
                        });
                    })),
            );
        } else {
            let owner = self.owner.clone();
            bar = bar.child(
                Button::new("sample")
                    .with_size(px(28.))
                    .ghost()
                    .icon(Icon::new(Glyph::Pipette))
                    .tooltip("屏幕取色  I · 点击复制 HEX")
                    .on_click(move |_, _, cx| {
                        let _ = owner.update(cx, |ov, cx| {
                            ov.edit.picking = true;
                            cx.notify()
                        });
                    }),
            );
        }
        bar = bar.child(divider());
        for (id, icon, tip, enabled, redo) in [
            ("undo", Glyph::Undo2, "撤销  Ctrl+Z", self.can_undo, false),
            ("redo", Glyph::Redo2, "重做  Ctrl+Y", self.can_redo, true),
        ] {
            let owner = self.owner.clone();
            bar = bar.child(
                Button::new(id)
                    .with_size(px(28.))
                    .ghost()
                    .icon(Icon::new(icon))
                    .tooltip(tip)
                    .disabled(!enabled)
                    .on_click(move |_, w, cx| {
                        let _ = owner.update(cx, |ov, cx| ov.history(redo, ov.frame_scale(w), cx));
                    }),
            );
        }
        let reader = self.owner.clone();
        bar = bar.child(divider()).child(
            action("extract-text", Glyph::ScanText, "识字")
                .ghost()
                .tooltip("提取文字  E · 直接复制 Ctrl+Shift+C")
                .on_click(move |_, w, cx| {
                    let _ = reader.update(cx, |ov, cx| ov.read_text(false, w, cx));
                }),
        );
        let translator = self.owner.clone();
        bar = bar.child(
            action("quick-translate", Glyph::Languages, "翻译")
                .ghost()
                .tooltip("原位翻译  F")
                .on_click(move |_, w, cx| {
                    let _ = translator.update(cx, |ov, _| ov.translate(w));
                }),
        );
        let owner = self.owner.clone();
        bar = bar.child(
            Popover::new("capture-output")
                .trigger(
                    action("output-menu", Glyph::Sparkles, "工具")
                        .ghost()
                        .tooltip("智能动作、长截图与导出"),
                )
                .content(move |_, _, cx| {
                    let mut menu = v_flex().w(px(214.)).gap_1().p_1();
                    for (id, icon, label, key) in [
                        ("ai", Glyph::Sparkles, "智能动作与问答", "Y"),
                        ("words", Glyph::ScanText, "定位文字", "L"),
                        ("table", Glyph::Grid2x2, "识别表格", "G"),
                        ("code", Glyph::QrCode, "识别二维码或条码", "Q"),
                        ("mask", Glyph::Shield, "隐私遮盖", "D"),
                        ("vertical", Glyph::ArrowDown, "纵向长截图", "J"),
                        ("horizontal", Glyph::ArrowRight, "横向长截图", "Shift+J"),
                        ("preview", Glyph::FileImage, "导出预览", "O"),
                    ] {
                        let owner = owner.clone();
                        if id == "vertical" {
                            menu = menu.child(div().h(px(1.)).my_1().bg(cx.theme().border));
                        }
                        menu = menu.child(
                            Button::new(id)
                                .w_full()
                                .ghost()
                                .child(
                                    h_flex()
                                        .w_full()
                                        .gap_2()
                                        .child(
                                            Icon::new(icon).text_color(cx.theme().muted_foreground),
                                        )
                                        .child(div().flex_1().child(label))
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(key),
                                        ),
                                )
                                .on_click(move |_, w, cx| {
                                    let _ = owner.update(cx, |ov, cx| match id {
                                        "ai" => {
                                            ov.finish(FinishAction::Inspect(crate::Page::Chat), w)
                                        }
                                        "code" => ov.read_code(w, cx),
                                        "words" => {
                                            ov.finish(FinishAction::Inspect(crate::Page::Text), w)
                                        }
                                        "table" => {
                                            ov.finish(FinishAction::Inspect(crate::Page::Table), w)
                                        }
                                        "mask" => ov
                                            .finish(FinishAction::Inspect(crate::Page::Privacy), w),
                                        "preview" => ov.finish(FinishAction::Preview, w),
                                        _ => ov.long(id == "horizontal", w, cx),
                                    });
                                }),
                        );
                    }
                    menu
                }),
        );
        bar = bar.child(divider());
        for (id, icon, tip, action) in [
            ("pin", Glyph::Pin, "贴图  F3 / P", FinishAction::Pin),
            ("copy", Glyph::Copy, "复制  Ctrl+C", FinishAction::Copy),
            ("save", Glyph::Download, "保存  Enter", FinishAction::Save),
        ] {
            let owner = self.owner.clone();
            let btn = Button::new(id)
                .with_size(px(28.))
                .icon(Icon::new(icon))
                .tooltip(tip)
                .on_click(move |_, w, cx| {
                    let _ = owner.update(cx, |ov, _| ov.finish(action, w));
                });
            bar = bar.child(if action == FinishAction::Copy {
                btn.primary()
                    .when(wide, |b| b.small().h(px(30.)).label("复制"))
            } else {
                btn.ghost()
            });
        }
        bar = bar.child(
            Button::new("cancel")
                .with_size(px(28.))
                .ghost()
                .icon(Icon::new(Glyph::X))
                .tooltip("取消  Esc")
                .on_click(|_, w, _| w.remove_window()),
        );
        h_flex()
            .id("tool-surface")
            .occlude()
            .size_full()
            .px_2()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .border_1()
            .border_color(border)
            .rounded_xl()
            .shadow_sm()
            .child(bar)
    }
}
pub(super) fn position(r: SelRect, v: SelRect, release: Option<[f32; 2]>) -> (f32, f32, f32, f32) {
    let available = (v.width() - 12.).max(160.);
    let width = if available >= WIDTH { WIDTH } else { COMPACT };
    let tw = width.min(available);
    let th = HEIGHT * (width / tw).ceil();
    let x = (r.x1 - tw).clamp(v.x0 + 6., (v.x1 - tw - 6.).max(v.x0 + 6.));
    let y = if r.y1 + th + 16. <= v.y1 {
        r.y1 + 10.
    } else if r.y0 >= v.y0 + th + 16. {
        r.y0 - th - 10.
    } else if release
        .is_some_and(|[px, py]| (x - 8. ..=x + tw + 8.).contains(&px) && py >= v.y1 - th - 18.)
    {
        v.y0 + 10.
    } else {
        v.y1 - th - 10.
    };
    (
        x,
        y.clamp(v.y0 + 4., (v.y1 - th - 4.).max(v.y0 + 4.)),
        tw,
        th,
    )
}

#[cfg(test)]
mod tests {
    use super::{HEIGHT, SelRect, WIDTH, position};
    #[test]
    fn toolbar_stays_visible_at_screen_edges() {
        for sel in [
            SelRect::from_two((0., 0.), (1920., 1080.)),
            SelRect::from_two((5., 1000.), (12., 1068.)),
            SelRect::from_two((1900., 0.), (1920., 15.)),
        ] {
            let (x, y, _, _) = position(sel, SelRect::from_two((0., 0.), (1920., 1080.)), None);
            assert!(x >= 0. && y >= 0. && x + WIDTH <= 1920. && y + HEIGHT <= 1080.);
        }
    }

    #[test]
    fn compact_layout_uses_one_row_on_an_800_pixel_display() {
        let v = SelRect::from_two((0., 0.), (800., 600.));
        let (_, _, w, h) = position(v, v, None);
        assert_eq!(w, super::COMPACT);
        assert_eq!(h, HEIGHT);
    }

    #[test]
    fn narrow_offset_display_wraps_and_avoids_release() {
        let v = SelRect::from_two((1920., 140.), (2500., 990.));
        let (x, y, w, h) = position(v, v, Some([2440., 970.]));
        assert!(x >= v.x0 && x + w <= v.x1 && y >= v.y0 && y + h < 970.);
        assert_eq!(h, HEIGHT * 2.);
    }
}
