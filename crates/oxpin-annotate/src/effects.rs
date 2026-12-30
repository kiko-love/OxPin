use super::{Annotation, Tool, lettering, normalize_rect};
use tiny_skia::{Paint, PathBuilder, PixmapMut, Stroke, StrokeDash, Transform};

impl Annotation {
    pub fn font_size(&self) -> i32 {
        (14. + self.style.width * 2.).round() as i32
    }
    pub fn bounds(&self) -> ([f32; 2], [f32; 2]) {
        let Some(&p) = self.points.first() else {
            return ([0.; 2], [0.; 2]);
        };
        let size = self.font_size() as f32;
        if self.tool == Tool::Number {
            let r = size * 0.85;
            return ([p[0] - r, p[1] - r], [p[0] + r, p[1] + r]);
        }
        if self.tool == Tool::Text {
            let x = self
                .label
                .lines()
                .map(|s| {
                    s.chars()
                        .map(|c| if c.is_ascii() { 0.6 } else { 1. })
                        .sum::<f32>()
                })
                .fold(1., f32::max);
            return (
                p,
                [
                    p[0] + size * x,
                    p[1] + size * 1.45 * self.label.lines().count().max(1) as f32,
                ],
            );
        }
        let (mut min, mut max) = (p, p);
        for &pt in &self.points {
            for i in 0..2 {
                min[i] = min[i].min(pt[i]);
                max[i] = max[i].max(pt[i]);
            }
        }
        (min, max)
    }
    pub fn hit(&self, p: [f32; 2], slop: f32) -> bool {
        let (a, b) = self.bounds();
        let r = slop
            + self.style.width
                * if self.tool == Tool::Highlighter {
                    1.5
                } else {
                    0.5
                };
        if (0..2).any(|i| p[i] < a[i] - r || p[i] > b[i] + r) {
            return false;
        }
        match self.tool {
            Tool::Rectangle => (0..2).any(|i| (a[i] - p[i]).abs() <= r || (b[i] - p[i]).abs() <= r),
            Tool::Ellipse => {
                let rx = ((b[0] - a[0]) / 2.).max(1.);
                let ry = ((b[1] - a[1]) / 2.).max(1.);
                (((p[0] - a[0]) / rx - 1.).hypot((p[1] - a[1]) / ry - 1.) - 1.).abs() * rx.min(ry)
                    <= r
            }
            Tool::Arrow | Tool::Pen | Tool::Highlighter | Tool::Line | Tool::Dash | Tool::Ruler => {
                self.points.windows(2).any(|s| {
                    let ([x, y], [u, v]) = (s[0], s[1]);
                    let (dx, dy) = (u - x, v - y);
                    let t = (((p[0] - x) * dx + (p[1] - y) * dy) / (dx * dx + dy * dy).max(0.001))
                        .clamp(0., 1.);
                    (x + t * dx - p[0]).hypot(y + t * dy - p[1]) <= r
                })
            }
            _ => true,
        }
    }
}

fn segment(dst: &mut [u8], w: u32, h: u32, a: &Annotation) {
    let (Some(&p), Some(&q)) = (a.points.first(), a.points.get(1)) else {
        return;
    };
    let Some(mut canvas) = PixmapMut::from_bytes(dst, w, h) else {
        return;
    };
    let mut path = PathBuilder::new();
    path.move_to(p[0], p[1]);
    path.line_to(q[0], q[1]);
    let mut paint = Paint::default();
    let [r, g, b, alpha] = a.style.color;
    paint.set_color_rgba8(r, g, b, alpha);
    let sw = a.style.width.max(1.);
    let mut stroke = Stroke {
        width: sw,
        ..Default::default()
    };
    if a.tool == Tool::Dash {
        stroke.dash = StrokeDash::new(vec![sw * 3., sw * 2.], 0.);
    } else {
        let dx = q[0] - p[0];
        let dy = q[1] - p[1];
        let length = dx.hypot(dy).max(1.);
        for [x, y] in [p, q] {
            let (u, v) = (dy * 7. / length, dx * 7. / length);
            path.move_to(x - u, y + v);
            path.line_to(x + u, y - v);
        }
    }
    if let Some(path) = path.finish() {
        canvas.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
    if a.tool == Tool::Ruler {
        let label = format!("{:.0} px", (q[0] - p[0]).hypot(q[1] - p[1]));
        lettering::print(
            dst,
            w,
            [
                ((p[0] + q[0]) / 2.) as i32,
                ((p[1] + q[1]) / 2.) as i32 - 16,
            ],
            &label,
            17,
            a.style.color,
            true,
        );
    }
}
pub(super) fn apply(dst: &mut [u8], w: u32, h: u32, a: &Annotation) {
    if w == 0 || h == 0 || dst.len() != w as usize * h as usize * 4 {
        return;
    }
    let Some(&p) = a.points.first() else { return };
    let at = p.map(|n| n.round() as i32);
    match a.tool {
        Tool::Text => {
            return lettering::print(dst, w, at, &a.label, a.font_size(), a.style.color, false);
        }
        Tool::Number => {
            let Some(mut canvas) = PixmapMut::from_bytes(dst, w, h) else {
                return;
            };
            let mut paint = Paint::default();
            let [r, g, b, _] = a.style.color;
            paint.set_color_rgba8(r, g, b, 255);
            if let Some(path) = PathBuilder::from_circle(p[0], p[1], a.font_size() as f32 * 0.85) {
                canvas.fill_path(
                    &path,
                    &paint,
                    tiny_skia::FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
            let ink = if r as u32 * 299 + g as u32 * 587 + b as u32 * 114 > 158000 {
                [25, 31, 43, 255]
            } else {
                [255; 4]
            };
            return lettering::print(dst, w, at, &a.label, a.font_size() * 4 / 5, ink, true);
        }
        Tool::Dash | Tool::Ruler => return segment(dst, w, h, a),
        _ => {}
    }
    let Some(&q) = a.points.get(1) else { return };
    let (min, max) = normalize_rect(p, q);
    let x0 = min[0].floor().clamp(0., w as f32) as usize;
    let x1 = max[0].ceil().clamp(0., w as f32) as usize;
    let y0 = min[1].floor().clamp(0., h as f32) as usize;
    let y1 = max[1].ceil().clamp(0., h as f32) as usize;
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let stride = w as usize * 4;
    let block = (a.style.width as usize * 2 + 4).clamp(6, 64);
    match a.tool {
        Tool::Redact => {
            for y in y0..y1 {
                for p in dst[y * stride + x0 * 4..y * stride + x1 * 4]
                    .as_chunks_mut::<4>()
                    .0
                {
                    p.copy_from_slice(&[22, 27, 35, 255])
                }
            }
        }
        Tool::Spotlight => {
            for (y, line) in dst.chunks_exact_mut(stride).enumerate() {
                for (x, p) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    if !(x0..x1).contains(&x) || !(y0..y1).contains(&y) {
                        for c in &mut p[..3] {
                            *c = (*c as u16 * 145 / 255) as u8
                        }
                    }
                }
            }
        }
        Tool::Mosaic => {
            for y in (y0..y1).step_by(block) {
                for x in (x0..x1).step_by(block) {
                    let (end_x, end_y) = ((x + block).min(x1), (y + block).min(y1));
                    let mut sum = [0u32; 3];
                    for row in y..end_y {
                        for c in dst[row * stride + x * 4..row * stride + end_x * 4]
                            .as_chunks::<4>()
                            .0
                        {
                            for i in 0..3 {
                                sum[i] += c[i] as u32
                            }
                        }
                    }
                    let [r, g, b] = sum.map(|s| (s / ((end_x - x) * (end_y - y)) as u32) as u8);
                    for row in y..end_y {
                        for c in dst[row * stride + x * 4..row * stride + end_x * 4]
                            .as_chunks_mut::<4>()
                            .0
                        {
                            c.copy_from_slice(&[r, g, b, 255])
                        }
                    }
                }
            }
        }
        Tool::Blur | Tool::Zoom => {
            let (rw, rh) = (x1 - x0, y1 - y0);
            let mut src = Vec::with_capacity(rw * rh * 4);
            for y in y0..y1 {
                src.extend_from_slice(&dst[y * stride + x0 * 4..y * stride + x1 * 4]);
            }
            if a.tool == Tool::Blur {
                let mut tmp = vec![0; src.len()];
                for y in 0..rh {
                    blur_line(&src, &mut tmp, y * rw, 1, rw, block / 2)
                }
                for x in 0..rw {
                    blur_line(&tmp, &mut src, x, rw, rh, block / 2)
                }
            }
            for y in 0..rh {
                let row = &mut dst[(y + y0) * stride + x0 * 4..(y + y0) * stride + x1 * 4];
                if a.tool == Tool::Blur {
                    row.copy_from_slice(&src[y * rw * 4..(y + 1) * rw * 4])
                } else {
                    for (x, c) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let i = ((rh / 4 + y / 2) * rw + rw / 4 + x / 2) * 4;
                        c.copy_from_slice(&src[i..i + 4])
                    }
                }
            }
        }
        _ => {}
    }
}
// Sliding box filter. Both passes touch each pixel a constant number of times.
fn blur_line(src: &[u8], dst: &mut [u8], start: usize, step: usize, n: usize, r: usize) {
    let mut sum = [0u32; 4];
    let mut left = 0;
    let mut right = 0;
    for i in 0..n {
        while right < (i + r + 1).min(n) {
            let j = (start + right * step) * 4;
            for k in 0..4 {
                sum[k] += src[j + k] as u32
            }
            right += 1
        }
        while left < i.saturating_sub(r) {
            let j = (start + left * step) * 4;
            for k in 0..4 {
                sum[k] -= src[j + k] as u32
            }
            left += 1
        }
        let j = (start + i * step) * 4;
        for k in 0..4 {
            dst[j + k] = (sum[k] / (right - left) as u32) as u8
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Style, compose};
    fn item(tool: Tool) -> Annotation {
        Annotation {
            id: 0,
            tool,
            label: if tool == Tool::Number {
                "1"
            } else {
                "新版 OxPin"
            }
            .into(),
            style: Style {
                width: 3.,
                color: [255, 108, 0, 210],
            },
            points: vec![[24., 25.], [98., 63.]],
        }
    }
    fn source() -> Vec<u8> {
        (0..128 * 96)
            .flat_map(|i| [(i % 127) as u8, (i % 247) as u8, 125, 255])
            .collect()
    }
    #[test]
    fn every_rendering_tool_changes_pixels() {
        for t in [
            Tool::Rectangle,
            Tool::Ellipse,
            Tool::Line,
            Tool::Dash,
            Tool::Arrow,
            Tool::Ruler,
            Tool::Pen,
            Tool::Highlighter,
            Tool::Zoom,
            Tool::Blur,
            Tool::Mosaic,
            Tool::Redact,
            Tool::Spotlight,
            Tool::Number,
            Tool::Text,
        ] {
            let src = source();
            let mut out = src.clone();
            compose(&mut out, 128, 96, &[item(t)]);
            assert!(out != src, "empty tool {t:?}");
            assert!(out.as_chunks::<4>().0.iter().all(|p| p[3] == 255), "{t:?}");
            if t != Tool::Spotlight {
                assert_eq!(&src[..128 * 4], &out[..128 * 4], "{t:?}");
            }
        }
    }
    #[test]
    fn reverse_drag_and_clipped_filters_leave_surroundings_untouched() {
        for t in [Tool::Mosaic, Tool::Zoom, Tool::Blur, Tool::Redact] {
            let mut a = item(t);
            a.points = vec![[42.01, 27.6], [-12., -9.]];
            let original = source();
            let mut pixels = original.clone();
            compose(&mut pixels, 128, 96, &[a]);
            for (i, (src, out)) in original
                .as_chunks::<4>()
                .0
                .iter()
                .zip(pixels.as_chunks::<4>().0)
                .enumerate()
            {
                if i % 128 >= 43 || i / 128 >= 28 {
                    assert_eq!(src, out, "{t:?}")
                } else if t == Tool::Redact {
                    assert_eq!(*out, [22, 27, 35, 255])
                }
            }
        }
    }
    #[test]
    fn redaction_survives_sampling_and_all_layer_orders() {
        let mut mask = item(Tool::Redact);
        mask.points = vec![[49.5, 34.], [66.2, 49.3]];
        let mut other = source();
        for y in 34..50 {
            for x in 49..67 {
                let i = (y * 128 + x) * 4;
                other[i..i + 4].copy_from_slice(&[200, 255, 250, 255])
            }
        }
        let mut src = source();
        compose(
            &mut src,
            128,
            96,
            &[mask.clone(), item(Tool::Zoom), item(Tool::Blur)],
        );
        compose(
            &mut other,
            128,
            96,
            &[item(Tool::Zoom), item(Tool::Blur), mask],
        );
        assert!(src == other);
        assert_eq!(&src[(34 * 128 + 49) * 4..][..4], &[22, 27, 35, 255])
    }
    #[test]
    fn select_only_near_actual_stroke() {
        let a = item(Tool::Arrow);
        assert!(a.hit([60., 44.], 3.));
        assert!(!a.hit([28., 62.], 3.));
        let b = item(Tool::Rectangle);
        assert!(b.hit([24., 40.], 3.));
        assert!(!b.hit([60., 44.], 3.))
    }
    #[test]
    fn clipboard_text_has_a_visible_mask() {
        let (w, h, frame) = crate::text_frame("欢迎使用 OxPin\n1234").unwrap();
        assert_eq!(frame.len(), (w * h * 4) as usize);
        assert!(frame.as_chunks::<4>().0.iter().any(|p| p[0] < 80));
        assert!(crate::text_frame("").is_none())
    }
}
