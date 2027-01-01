use super::*;
use geometry::EDGES;
use gpui_kit::component::{
    ActiveTheme, Sizable,
    button::{Button, ButtonVariants},
    h_flex,
    input::Textarea,
    v_flex,
};

// Keep the lens near the pointer, but leave the snapped control and its
// outline visible when there is a short move into free space on this display.
fn lens_position(view: SelRect, [x, y]: [f32; 2], hit: Option<SelRect>) -> [f32; 2] {
    const W: f32 = 142.;
    const H: f32 = 174.;
    let anchor = |v: f32, lo: f32, hi: f32, extent: f32| {
        let pos = if v + extent + 24. > hi {
            v - extent - 18.
        } else {
            v + 18.
        };
        pos.clamp(lo + 4., (hi - extent - 4.).max(lo + 4.))
    };
    let left = anchor(x, view.x0, view.x1, W);
    let top = anchor(y, view.y0, view.y1, H);
    let mut pos = [left, top];
    if let Some(r) = hit.filter(|r| r.contains(x, y))
        && left < r.x1 + 14.
        && left + W > r.x0 - 14.
        && top < r.y1 + 14.
        && top + H > r.y0 - 14.
    {
        let mut best = 96.;
        for [u, v] in [
            [r.x1 + 14., top],
            [r.x0 - W - 14., top],
            [left, r.y1 + 14.],
            [left, r.y0 - H - 14.],
        ] {
            let distance = (left - u).abs() + (top - v).abs();
            if distance < best
                && u >= view.x0 + 4.
                && u + W <= view.x1 - 4.
                && v >= view.y0 + 4.
                && v + H <= view.y1 - 4.
            {
                best = distance;
                pos = [u, v];
            }
        }
    }
    pos
}

impl OverlayWindow {
    fn viewport(&self, at: [i32; 2], s: f32) -> SelRect {
        let screen = self.edit.desktop;
        let display = self
            .edit
            .displays
            .iter()
            .find(|m| m.contains(screen.global(at)))
            .or_else(|| self.edit.displays.first());
        if let Some(m) = display {
            let [x, y] = screen.local([m.x, m.y]);
            SnapRect {
                x,
                y,
                w: m.w,
                h: m.h,
            }
            .rect(s)
        } else {
            SelRect::from_two((0., 0.), (self.size.0 as f32 / s, self.size.1 as f32 / s))
        }
    }
    pub(super) fn selection_viewport(&self, r: SelRect, s: f32) -> SelRect {
        let corner = [(r.x1 * s - 1.) as i32, (r.y1 * s - 1.) as i32];
        let p = self
            .edit
            .release
            .filter(|&p| r.contains(p[0] as f32 / s, p[1] as f32 / s))
            .unwrap_or(corner);
        self.viewport(p, s)
    }
    fn resize_edge(&self, at: Option<[i32; 2]>, s: f32) -> Option<[i32; 2]> {
        if self.edit.pin_editor || self.edit.picking || self.active.is_some() {
            return None;
        }
        self.selected_rect(s)?.edge(at?, (6. * s) as i32)
    }
    pub(super) fn update_cursor(&mut self, p: [i32; 2], s: f32, cx: &mut Context<Self>) {
        if self.selection.is_some()
            && self.edit.drag.is_none()
            && self.resize_edge(self.edit.cursor, s) != self.resize_edge(Some(p), s)
        {
            cx.notify()
        }
        self.edit.cursor = Some(p);
    }
    pub(super) fn canvas_cursor(&self, s: f32) -> CursorStyle {
        use geometry::Drag;
        let edge = match &self.edit.drag {
            Some(Drag::Frame { edge, .. }) => *edge,
            Some(Drag::Item { .. }) => return CursorStyle::ClosedHand,
            None if self.edit.space && self.selection.is_some() && !self.edit.pin_editor => {
                return CursorStyle::OpenHand;
            }
            None => match self.resize_edge(self.edit.cursor, s) {
                Some(edge) => edge,
                None => return CursorStyle::Crosshair,
            },
        };
        match edge {
            [0, 0] => CursorStyle::ClosedHand,
            [0, _] => CursorStyle::ResizeUpDown,
            [_, 0] => CursorStyle::ResizeLeftRight,
            [x, y] if x == y => CursorStyle::ResizeUpLeftDownRight,
            _ => CursorStyle::ResizeUpRightDownLeft,
        }
    }
    pub(super) fn size_key(&mut self, key: &Keystroke, w: &mut Window, cx: &mut Context<Self>) {
        match key.key.as_str() {
            "escape" => self.edit.precise = false,
            "enter" => {
                if let Some([width, height]) = dimensions(&self.edit.dimensions, self.size)
                    && let Some(r) = self.selected_rect(self.frame_scale(w))
                {
                    self.change_selection(
                        SnapRect {
                            w: width,
                            h: height,
                            ..r
                        }
                        .fit(self.size),
                        self.frame_scale(w),
                        true,
                        cx,
                    );
                    self.edit.precise = false;
                }
            }
            "backspace" => {
                self.edit.dimensions.pop();
            }
            "x" | "space" | "tab" | "*" if !self.edit.dimensions.contains('×') => {
                self.edit.dimensions.push('×')
            }
            d if d.len() == 1
                && d.as_bytes()[0].is_ascii_digit()
                && self.edit.dimensions.len() < 12 =>
            {
                self.edit.dimensions.push_str(d)
            }
            _ => {}
        }
        cx.notify();
    }
    pub(super) fn pixel(&self, x: i32, y: i32, s: f32) -> Option<u32> {
        if x < 0 || y < 0 || x >= self.size.0 as i32 || y >= self.size.1 as i32 {
            return None;
        }
        if let Some(r) = self.selected_rect(s)
            && r.contains([x, y])
        {
            let local = [(x - r.x) as f32, (y - r.y) as f32];
            if self
                .strokes
                .iter()
                .any(|a| a.item.tool == Tool::Redact && a.item.hit(local, 0.))
            {
                return Some(0x161b23);
            }
        }
        let i = (y as usize * self.size.0 as usize + x as usize) * 4;
        let data = self.image.as_bytes(0)?;
        Some(u32::from_be_bytes([0, data[i + 2], data[i + 1], data[i]]))
    }
    pub(super) fn copy_color(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let p = self
            .edit
            .cursor
            .unwrap_or_else(|| editor::physical(w.mouse_position(), self.frame_scale(w)));
        if let Some(color) = self.pixel(p[0], p[1], self.frame_scale(w)) {
            cx.write_to_clipboard(ClipboardItem::new_string(format!("#{color:06X}")));
            if self.selection.is_none() {
                w.remove_window()
            } else {
                self.edit.picking = false;
                cx.notify()
            }
        }
    }
    fn magnifier(&self, at: [i32; 2], s: f32, cx: &Context<Self>) -> impl IntoElement {
        let view = self.viewport(at, s);
        let [x, y] = at;
        let hit = if self.origin.is_none() && self.selection.is_none() {
            self.picker.current().map(|r| r.rect(s))
        } else {
            None
        };
        let [left, top] = lens_position(view, [x as f32 / s, y as f32 / s], hit);
        let color = self.pixel(x, y, s).unwrap_or_default();
        let [a, b] = self.edit.desktop.global(at);
        let mut pixels = [0u32; 121];
        for (i, c) in pixels.iter_mut().enumerate() {
            *c = self
                .pixel(x + (i % 11) as i32 - 5, y + (i / 11) as i32 - 5, s)
                .unwrap_or(0x1a2230)
        }
        v_flex()
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(142.))
            .bg(rgba(0x121924f5))
            .rounded_lg()
            .p_1()
            .shadow_lg()
            .child(
                gpui_kit::canvas(
                    |_, _, _| (),
                    move |b, _, w, _| {
                        for (i, color) in pixels.into_iter().enumerate() {
                            let origin = b.origin
                                + point(px((i % 11) as f32 * 12.), px((i / 11) as f32 * 12.));
                            let area = Bounds::new(origin, size(px(12.), px(12.)));
                            w.paint_quad(fill(area, rgb(color)));
                            if i == 60 {
                                w.paint_quad(quad(
                                    area,
                                    px(0.),
                                    transparent_black(),
                                    px(2.),
                                    rgb(0x29a0ff),
                                    BorderStyle::Solid,
                                ));
                            }
                        }
                    },
                )
                .w(px(132.))
                .h(px(132.)),
            )
            .child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .mt_1()
                    .px_1()
                    .text_size(px(11.))
                    .text_color(white())
                    .child(format!("#{color:06X}"))
                    .child(div().text_color(rgb(0xb8c7dd)).child("C 复制")),
            )
            .child(
                div()
                    .w_full()
                    .text_center()
                    .text_color(rgb(0xb8c7dd))
                    .text_size(px(10.))
                    .child(format!("{a}, {b}")),
            )
            .border_1()
            .border_color(cx.theme().border)
    }
    // Keep labels visible while dragging or waiting for the exact GDI raster.
    // Paint underneath the canvas so solid redactions always win.
    pub(super) fn label_preview(&self, surface: Div, r: SelRect, s: f32) -> Div {
        if self.edit.bitmap.is_some() || self.strokes.is_empty() {
            return surface;
        }
        let mut labels = div()
            .absolute()
            .left(px(r.x0))
            .top(px(r.y0))
            .w(px(r.width()))
            .h(px(r.height()))
            .overflow_hidden();
        let mut any = false;
        for a in self
            .strokes
            .iter()
            .map(|a| &a.item)
            .filter(|a| matches!(a.tool, Tool::Text | Tool::Number))
        {
            let Some(&[x, y]) = a.points.first() else {
                continue;
            };
            any = true;
            let [red, green, blue, alpha] = a.style.color;
            let color = rgba(u32::from_be_bytes([red, green, blue, alpha]));
            let size = a.font_size() as f32 / s;
            let label = div().absolute().whitespace_nowrap().child(a.label.clone());
            labels = labels.child(if a.tool == Tool::Number {
                let radius = size * 0.85;
                let dark = red as u32 * 299 + green as u32 * 587 + blue as u32 * 114 > 158000;
                label
                    .left(px(x / s - radius))
                    .top(px(y / s - radius))
                    .size(px(radius * 2.))
                    .bg(color)
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(if dark { rgb(0x191f2b) } else { rgb(0xffffff) })
                    .text_size(px(size * 0.8))
            } else {
                label
                    .left(px(x / s))
                    .top(px(y / s))
                    .text_size(px(size))
                    .line_height(px(size * 1.2))
                    .text_color(color)
            });
        }
        if any { surface.child(labels) } else { surface }
    }
    pub(super) fn widgets(&self, mut root: Div, w: &Window, cx: &Context<Self>) -> Div {
        let s = self.frame_scale(w);
        if self.ocr.is_some() || self.active.is_some() {
            return root;
        }
        if let Some(at) = self.edit.cursor
            && (self.magnifier && self.selection.is_none() || self.edit.picking)
        {
            root = root.child(self.magnifier(at, s, cx))
        }
        let Some(r) = self.selected_rect(s) else {
            return root;
        };
        let rect = r.rect(s);
        if let Some(draft) = &self.edit.draft {
            let at = [r.x + draft.at[0] as i32, r.y + draft.at[1] as i32];
            let v = self.viewport(at, s);
            let x = (at[0] as f32 / s).clamp(v.x0 + 6., (v.x1 - 334.).max(v.x0 + 6.));
            let y = (at[1] as f32 / s).clamp(v.y0 + 6., (v.y1 - 156.).max(v.y0 + 6.));
            return root.child(
                v_flex()
                    .id("text-draft")
                    .occlude()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(328.))
                    .bg(cx.theme().background)
                    .rounded_lg()
                    .border_1()
                    .border_color(cx.theme().border)
                    .p_2()
                    .gap_2()
                    .shadow_md()
                    .child(
                        Textarea::new(&draft.input)
                            .h(px(76.))
                            .aria_label("标注文字"),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Enter 换行 · Esc 取消"),
                            )
                            .child(
                                Button::new("commit")
                                    .small()
                                    .primary()
                                    .label("完成  Ctrl+Enter")
                                    .on_click(cx.listener(|ov, _, w, cx| ov.commit_text(w, cx))),
                            ),
                    ),
            );
        }
        if !self.edit.pin_editor {
            for edge in EDGES {
                let [x, y] = r.handle(edge);
                // Handles live outside the exported rectangle, including at fractional scale.
                let x = x as f32 / s + edge[0] as f32 * 4.;
                let y = y as f32 / s + edge[1] as f32 * 4.;
                root = root.child(
                    div()
                        .absolute()
                        .left(px(x - 3.5))
                        .top(px(y - 3.5))
                        .size(px(7.))
                        .bg(white())
                        .border_1()
                        .border_color(theme::snap())
                        .rounded_sm(),
                );
            }
            let label = if self.edit.precise {
                if self.edit.dimensions.is_empty() {
                    "输入 1920 × 1080  ↵".to_owned()
                } else {
                    format!("{}  ↵", self.edit.dimensions)
                }
            } else {
                format!("{} × {}", r.w, r.h)
            };
            let width = if self.edit.precise { 156. } else { 108. };
            let v = self.viewport([r.x + r.w - 1, r.y], s);
            root = root.child(
                div()
                    .id("dimensions")
                    .occlude()
                    .cursor_pointer()
                    .absolute()
                    .left(px(
                        (rect.x1 - width).clamp(v.x0 + 3., (v.x1 - width - 4.).max(v.x0 + 3.))
                    ))
                    .top(px((rect.y0 - 35.).max(v.y0 + 5.)))
                    .w(px(width))
                    .rounded_md()
                    .py_1()
                    .text_center()
                    .text_size(px(12.))
                    .text_color(white())
                    .bg(if self.edit.precise {
                        rgba(0x136bedff)
                    } else {
                        rgba(0x151d28ea)
                    })
                    .child(label)
                    .on_click(cx.listener(|ov, _, w, cx| {
                        ov.edit.precise = true;
                        ov.edit.dimensions.clear();
                        w.focus(&ov.focus, cx);
                        cx.notify()
                    })),
            );
        }
        if let Some(i) = self.edit.selected
            && let Some(stroke) = self.strokes.get(i)
        {
            let (min, max) = stroke.item.bounds();
            root = root.child(
                div()
                    .absolute()
                    .left(px(rect.x0 + min[0] / s - 4.))
                    .top(px(rect.y0 + min[1] / s - 4.))
                    .w(px((max[0] - min[0]) / s + 8.))
                    .h(px((max[1] - min[1]) / s + 8.))
                    .border_1()
                    .border_color(theme::snap())
                    .rounded_sm(),
            );
            if stroke.item.points.len() == 2 {
                for p in &stroke.item.points {
                    root = root.child(
                        div()
                            .absolute()
                            .left(px(rect.x0 + p[0] / s - 4.))
                            .top(px(rect.y0 + p[1] / s - 4.))
                            .size(px(8.))
                            .bg(white())
                            .rounded_full()
                            .border_1()
                            .border_color(theme::snap()),
                    );
                }
            }
        }
        root
    }
}
fn dimensions(text: &str, size: (u32, u32)) -> Option<[i32; 2]> {
    let (w, h) = text.split_once('×')?;
    let (w, h) = (w.parse::<i32>().ok()?, h.parse::<i32>().ok()?);
    (w >= 2 && h >= 2 && w <= size.0 as i32 && h <= size.1 as i32).then_some([w, h])
}
#[cfg(test)]
#[::core::prelude::v1::test]
fn dimensions_reject_out_of_frame_values() {
    assert_eq!(dimensions("1920×1080", (1920, 1080)), Some([1920, 1080]));
    for bad in ["2×", "×2", "1921×1080", "4×0", "0×99999999999"] {
        assert!(dimensions(bad, (1920, 1080)).is_none())
    }
}

#[cfg(test)]
mod tests {
    use super::{SelRect, lens_position};
    #[test]
    fn lens_avoids_hovered_buttons_and_stays_on_the_pointer_display() {
        let viewport = SelRect::from_two((0., 0.), (1024., 768.));
        let button = SelRect::from_two((63., 256.), (263., 346.));
        let [x, y] = lens_position(viewport, [213., 301.], Some(button));
        assert!(x >= button.x1 + 14. || y >= button.y1 + 14.);
        let left = SelRect::from_two((-1024., 0.), (0., 768.));
        let button = SelRect::from_two((-206., 666.), (-6., 756.));
        let [x, y] = lens_position(left, [-153., 715.], Some(button));
        assert!(x >= -1020. && x + 142. <= -4. && y >= 4. && y + 174. <= 764.);
        assert!(x + 142. <= button.x0 - 14. || y + 174. <= button.y0 - 14.);
        assert_eq!(
            lens_position(viewport, [440., 360.], Some(viewport)),
            [458., 378.]
        );
    }
}
