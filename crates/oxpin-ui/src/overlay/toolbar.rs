//! 工具栏保留独立状态，拖动选区和绘制时不重新构造颜色选择器。
use super::*;
use gpui_kit::{
    assets::IconName as Glyph,
    component::{
        ActiveTheme, Disableable, Icon, Selectable, Sizable,
        button::{Button, ButtonVariants},
        color_picker::{ColorPicker, ColorPickerState},
        h_flex,
        popover::Popover,
        slider::{Slider, SliderState},
        toolbar::Toolbar,
        v_flex,
    },
};
pub(super) const WIDTH: f32 = 548.;
pub(super) const HEIGHT: f32 = 48.;
const TOOLS: [(Tool, Glyph, &str); 5] = [
    (Tool::Rectangle, Glyph::Square, "矩形"),
    (Tool::Ellipse, Glyph::Circle, "椭圆"),
    (Tool::Arrow, Glyph::ArrowUpRight, "箭头"),
    (Tool::Pen, Glyph::Pencil, "画笔"),
    (Tool::Highlighter, Glyph::Highlighter, "荧光笔"),
];
const COLORS: [u32; 7] = [
    0xff4d4f, 0xff8a00, 0xfadb14, 0x1677ff, 0x52c41a, 0xffffff, 0x171717,
];

pub(super) struct Tools {
    owner: WeakEntity<OverlayWindow>,
    tool: Tool,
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
            tool: Tool::Rectangle,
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let divider = || div().h(px(19.)).w(px(1.)).bg(cx.theme().border);
        let mut bar = Toolbar::new("markup")
            .small()
            .w_full()
            .gap_1()
            .justify_between();
        for (tool, icon, name) in TOOLS {
            bar = bar.child(
                Button::new(name)
                    .icon(Icon::new(icon).text_color(if self.tool == tool {
                        cx.theme().primary
                    } else {
                        cx.theme().foreground
                    }))
                    .tooltip(name)
                    .selected(self.tool == tool)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.tool = tool;
                        let _ = this.owner.update(cx, |ov, cx| window.focus(&ov.focus, cx));
                        cx.notify();
                    })),
            );
        }
        let picker = ColorPicker::new(&self.color)
            .small()
            .accessibility_label("标注颜色")
            .featured_colors(COLORS.map(|v| rgb(v).into()).to_vec());
        let owner = self.owner.clone();
        let command =
            move |id: &'static str, icon: Glyph, tip: &'static str, action: FinishAction| {
                let owner = owner.clone();
                Button::new(id)
                    .small()
                    .icon(Icon::new(icon))
                    .tooltip(tip)
                    .on_click(move |_, w, cx| {
                        let _ = owner.update(cx, |view, _| view.finish(action, w));
                    })
            };
        let owner = self.owner.clone();
        let reader = self.owner.clone();
        bar = bar
            .content(divider())
            .content(picker)
            .content(self.width_button(cx))
            .content(divider())
            .child(
                Button::new("undo")
                    .tooltip("撤销  Ctrl+Z")
                    .icon(Icon::new(Glyph::Undo2))
                    .disabled(!self.can_undo)
                    .on_click(move |_, _, cx| {
                        let _ = owner.update(cx, |view, cx| view.undo(cx));
                    }),
            )
            .content(
                Button::new("extract-text")
                    .small()
                    .icon(Icon::new(Glyph::ScanText))
                    .label("提取文字")
                    .tooltip("提取文字  E   ·   直接复制  Ctrl+Shift+C")
                    .on_click(move |_, w, cx| {
                        let _ = reader.update(cx, |view, cx| view.read_text(false, w, cx));
                    }),
            )
            .child(command(
                "copy",
                Glyph::Copy,
                "复制  Ctrl+C",
                FinishAction::Copy,
            ))
            .content(
                command("save", Glyph::Download, "保存  Enter", FinishAction::Save)
                    .primary()
                    .label("保存"),
            )
            .child(
                Button::new("cancel")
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
            .border_color(cx.theme().border)
            .rounded_lg()
            .child(bar)
    }
}

pub(super) fn position(sel: SelRect, w: f32, h: f32) -> (f32, f32) {
    let x = (sel.x1 - WIDTH).clamp(5., (w - WIDTH - 5.).max(5.));
    let y = if sel.y1 + HEIGHT + 12. <= h {
        sel.y1 + 8.
    } else if sel.y0 >= HEIGHT + 12. {
        sel.y0 - HEIGHT - 8.
    } else {
        (h - HEIGHT - 10.).max(4.)
    };
    (x, y)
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
            let (x, y) = position(sel, 1920., 1080.);
            assert!(x >= 0. && y >= 0. && x + WIDTH <= 1920. && y + HEIGHT <= 1080.);
        }
    }
}
