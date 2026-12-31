use super::*;
/// 吸附矩形（屏幕物理像素）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl SnapRect {
    pub(super) fn contains(self, [x, y]: [i32; 2]) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    // Provisional first-frame hit on the frozen image only. Require a closed,
    // high-contrast boundary with uniform inner and outer rings. Never guess
    // widths across a gradient, rounded corner, glyph or partial occlusion.
    pub(super) fn solid_control([x, y]: [i32; 2], pixels: &[u8], size: (u32, u32)) -> Option<Self> {
        let (w, h) = (size.0 as i32, size.1 as i32);
        if x < 1
            || y < 1
            || x >= w - 1
            || y >= h - 1
            || pixels.len() / 4 != size.0 as usize * size.1 as usize
        {
            return None;
        }
        let color = |u: i32, v: i32| {
            let i = (v as usize * w as usize + u as usize) * 4;
            [pixels[i], pixels[i + 1], pixels[i + 2]]
        };
        let fill = color(x, y);
        let seek = |dx: i32, dy: i32, max: i32| -> Option<i32> {
            for n in 1..=max {
                let (u, v) = (x + dx * n, y + dy * n);
                if u < 0 || v < 0 || u >= w || v >= h {
                    return None;
                }
                if color(u, v) != fill {
                    return Some(n);
                }
            }
            None
        };
        let (l, r, t, b) = (
            x - seek(-1, 0, 512)?,
            x + seek(1, 0, 512)?,
            y - seek(0, -1, 160)?,
            y + seek(0, 1, 160)?,
        );
        let rect = Self {
            x: l + 1,
            y: t + 1,
            w: r - l - 1,
            h: b - t - 1,
        };
        if !(24..=512).contains(&rect.w) || !(16..=160).contains(&rect.h) {
            return None;
        }
        let bg = color(l, y);
        if (0..3).all(|i| bg[i].abs_diff(fill[i]) < 48) {
            return None;
        }
        let horizontal = (l + 1..r).all(|u| {
            color(u, t) == bg
                && color(u, b) == bg
                && color(u, t + 1) == fill
                && color(u, b - 1) == fill
        });
        let vertical = (t + 1..b).all(|v| {
            color(l, v) == bg
                && color(r, v) == bg
                && color(l + 1, v) == fill
                && color(r - 1, v) == fill
        });
        (horizontal && vertical).then_some(rect)
    }
    /// UIA rounds subpixel bounds outwards. For a flat rectangular control,
    /// trim a single background row/column only when all four edges agree
    /// on both colors. Never alter the source, a parent or a manual selection.
    pub(super) fn align_flat_edges(self, at: [i32; 2], pixels: &[u8], size: (u32, u32)) -> Self {
        let (width, height) = size;
        if self.x < 1
            || self.y < 1
            || self.w < 16
            || self.h < 16
            || i64::from(self.x) + i64::from(self.w) >= i64::from(width)
            || i64::from(self.y) + i64::from(self.h) >= i64::from(height)
            || (width as usize)
                .checked_mul(height as usize)
                .and_then(|n| n.checked_mul(4))
                != Some(pixels.len())
        {
            return self;
        }
        let pixel = |x: usize, y: usize| {
            let start = (y * width as usize + x) * 4;
            &pixels[start..start + 3]
        };
        let l = self.x as usize;
        let t = self.y as usize;
        let r = l + self.w as usize - 1;
        let b = t + self.h as usize - 1;
        let background = pixel(l - 1, t + self.h as usize / 4);
        let fill = pixel(l + 2, t + self.h as usize / 4);
        if !background
            .iter()
            .zip(fill)
            .any(|(a, b)| a.abs_diff(*b) >= 24)
        {
            return self;
        }
        let mut trim = [0; 4];
        for (i, part) in [1, 2, 6, 7].into_iter().enumerate() {
            let x = l + self.w as usize * part / 8;
            let y = t + self.h as usize * part / 8;
            for (side, (outside, edge, inside)) in [
                (pixel(l - 1, y), pixel(l, y), pixel(l + 1, y)),
                (pixel(r + 1, y), pixel(r, y), pixel(r - 1, y)),
                (pixel(x, t - 1), pixel(x, t), pixel(x, t + 1)),
                (pixel(x, b + 1), pixel(x, b), pixel(x, b - 1)),
            ]
            .into_iter()
            .enumerate()
            {
                if outside != background || inside != fill || (edge != fill && edge != background) {
                    return self;
                }
                let extra = i32::from(edge == background);
                if i > 0 && trim[side] != extra {
                    return self;
                }
                trim[side] = extra;
            }
        }
        let [left, right, top, bottom] = trim;
        // A partial outline or a shadow is content, even between probes.
        if (left != 0 && (t..=b).any(|y| pixel(l, y) != background))
            || (right != 0 && (t..=b).any(|y| pixel(r, y) != background))
            || (top != 0 && (l..=r).any(|x| pixel(x, t) != background))
            || (bottom != 0 && (l..=r).any(|x| pixel(x, b) != background))
        {
            return self;
        }
        let aligned = Self {
            x: self.x + left,
            y: self.y + top,
            w: self.w - left - right,
            h: self.h - top - bottom,
        };
        if aligned.contains(at) { aligned } else { self }
    }
    pub(super) fn rect(self, scale: f32) -> SelRect {
        SelRect::from_two(
            (self.x as f32 / scale, self.y as f32 / scale),
            (
                (self.x + self.w) as f32 / scale,
                (self.y + self.h) as f32 / scale,
            ),
        )
    }
}

#[derive(Default)]
pub(super) struct Picker {
    pub requested: Option<[i32; 2]>,
    regions: Vec<SnapRect>,
    level: usize,
    manual: bool,
    pub window_only: bool,
    scroll: f32,
}

impl Picker {
    pub fn current(&self) -> Option<SnapRect> {
        if self.window_only {
            self.regions.last().copied()
        } else {
            self.regions.get(self.level).copied()
        }
    }

    pub fn multiple(&self) -> bool {
        !self.window_only && self.regions.len() > 1
    }

    pub fn position(&self) -> (usize, usize) {
        (self.level + 1, self.regions.len())
    }

    // Prefer a compact clickable tile to its inset text label. Keep both
    // candidates so scrolling inward still reaches individual glyph bounds.
    fn preferred(regions: &[SnapRect]) -> usize {
        let [label, tile, _, ..] = regions else {
            return 0;
        };
        // A scroll rail can cover the edge of the row text. Keep its own
        // thumb and arrow controls selectable before the rail itself.
        if let Some(index) = regions[..regions.len() - 1].iter().position(|r| {
            (8..=36).contains(&r.w)
                && r.h >= r.w * 6
                && label.w >= r.w * 2
                && label.h <= r.w * 3
                && label.x < r.x
                && label.x + label.w > r.x
        }) {
            return index;
        }
        let pad = tile.h - label.h;
        // Tiny centered icons embedded in a toolbar button are decoration.
        // Do not promote off-center icons in a row or next to another action.
        if (9..=34).contains(&label.w)
            && (9..=34).contains(&label.h)
            && tile.w >= label.w + 4
            && tile.h >= label.h + 4
            && tile.w <= label.w * 3
            && tile.h <= label.h * 3
            && (tile.x + tile.w / 2 - label.x - label.w / 2).abs() <= 2
            && (tile.y + tile.h / 2 - label.y - label.h / 2).abs() <= 2
        {
            return 1;
        }
        usize::from(
            (12..=54).contains(&label.h)
                && label.w >= label.h
                && tile.w >= label.w + 6
                && tile.w <= tile.h * 9
                && (4..=label.h).contains(&pad)
                && (tile.y + tile.h / 2 - label.y - label.h / 2).abs() <= 2
                && label.x > tile.x
                && label.x + label.w < tile.x + tile.w
                && label.y >= tile.y
                && label.y + label.h <= tile.y + tile.h,
        )
    }
    pub fn update(&mut self, at: [i32; 2], regions: Vec<SnapRect>) -> bool {
        // A stale ancestor can cover the new pointer and still replace a better
        // current hit. Only publish results for the exact requested position.
        if self.requested != Some(at) {
            return false;
        }
        if self.regions == regions {
            return false;
        }
        // 迟到的网页控件和同一父容器里的指针微移不应撤销手动滚轮选择。
        let chosen = self
            .current()
            .filter(|_| self.manual)
            .and_then(|current| regions.iter().position(|r| *r == current));
        self.manual = chosen.is_some();
        self.level = chosen.unwrap_or_else(|| Self::preferred(&regions));
        self.regions = regions;
        self.scroll = 0.;
        true
    }

    pub fn step(&mut self, delta: f32) -> bool {
        if !self.multiple() {
            return false;
        }
        if self.scroll.signum() != delta.signum() {
            self.scroll = 0.;
        }
        self.scroll += delta;
        if self.scroll.abs() < 1. {
            return false;
        }
        let old = self.level;
        self.level = if self.scroll > 0. {
            (self.level + 1).min(self.regions.len() - 1)
        } else {
            self.level.saturating_sub(1)
        };
        self.scroll = 0.;
        self.manual = true;
        self.level != old
    }
}

/// 自有矩形（逻辑像素，窗口坐标系）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelRect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl SelRect {
    pub fn from_two(a: (f32, f32), b: (f32, f32)) -> Self {
        Self {
            x0: a.0.min(b.0),
            y0: a.1.min(b.1),
            x1: a.0.max(b.0),
            y1: a.1.max(b.1),
        }
    }

    /// Only pointer gestures include both endpoint pixels. Snap rectangles,
    /// typed dimensions and exported rectangles already have exclusive ends.
    pub(super) fn from_drag(a: (f32, f32), b: (f32, f32), s: f32) -> Self {
        let axis = |v: f32| (v * s).round();
        let x = axis(a.0);
        let y = axis(a.1);
        let x2 = axis(b.0);
        let y2 = axis(b.1);
        Self {
            x0: x.min(x2) / s,
            y0: y.min(y2) / s,
            x1: (x.max(x2) + 1.) / s,
            y1: (y.max(y2) + 1.) / s,
        }
    }

    pub fn width(&self) -> f32 {
        self.x1 - self.x0
    }

    pub fn height(&self) -> f32 {
        self.y1 - self.y0
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }

    /// 转物理像素，并钳制到帧尺寸。
    pub fn to_physical(self, scale: f32, frame_w: u32, frame_h: u32) -> (i32, i32, u32, u32) {
        // 吸附和二次映射都会先除再乘缩放率。仅修正近似整数的浮点误差。
        let edge = |v: f32, max: u32| {
            let v = (v * scale).clamp(0., max as f32);
            if (v - v.round()).abs() <= v * f32::EPSILON {
                v.round()
            } else {
                v
            }
        };
        let x0 = edge(self.x0, frame_w).floor() as i32;
        let y0 = edge(self.y0, frame_h).floor() as i32;
        let x1 = edge(self.x1, frame_w).ceil() as i32;
        let y1 = edge(self.y1, frame_h).ceil() as i32;
        (x0, y0, (x1 - x0).max(0) as u32, (y1 - y0).max(0) as u32)
    }
}

impl SelRect {
    pub fn bounds(self) -> Bounds<Pixels> {
        Bounds::new(
            point(px(self.x0), px(self.y0)),
            size(px(self.width()), px(self.height())),
        )
    }
    pub fn clipped(self, w: f32, h: f32) -> Self {
        Self::from_two(
            (self.x0.clamp(0., w), self.y0.clamp(0., h)),
            (self.x1.clamp(0., w), self.y1.clamp(0., h)),
        )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn covered_text_and_toolbar_icons_keep_both_levels() {
        use super::{Picker, SnapRect as R};
        let window = R {
            x: 0,
            y: 0,
            w: 1024,
            h: 768,
        };
        let text = R {
            x: 826,
            y: 408,
            w: 80,
            h: 19,
        };
        let rail = R {
            x: 897,
            y: 206,
            w: 17,
            h: 415,
        };
        assert_eq!(Picker::preferred(&[text, rail, window]), 1);
        let arrow = R {
            x: 897,
            y: 206,
            w: 17,
            h: 17,
        };
        assert_eq!(Picker::preferred(&[arrow, rail, window]), 0);
        let icon = R {
            x: 14,
            y: 16,
            w: 16,
            h: 16,
        };
        let button = R {
            x: 0,
            y: 0,
            w: 44,
            h: 48,
        };
        assert_eq!(Picker::preferred(&[icon, button, window]), 1);
        assert_eq!(
            Picker::preferred(&[icon, R { w: 280, ..button }, window]),
            0
        );
    }

    #[test]
    fn inset_label_prefers_button_and_keeps_manual_choice() {
        let a = super::SnapRect {
            x: 10,
            y: 4,
            w: 57,
            h: 16,
        };
        let b = super::SnapRect {
            x: 0,
            y: 0,
            w: 90,
            h: 24,
        };
        let outer = super::SnapRect {
            w: 900,
            h: 360,
            ..b
        };
        let mut p = super::Picker {
            requested: Some([44, 10]),
            ..Default::default()
        };
        p.update([44, 10], vec![a, b, outer]);
        assert_eq!(p.current(), Some(b));
        assert!(p.step(-1.));
        p.update([44, 10], vec![a, b, super::SnapRect { h: 480, ..outer }]);
        assert_eq!(p.current(), Some(a));
    }
    #[test]
    fn closed_control_needs_four_intact_sides() {
        let mut raw = vec![255u8; 80 * 50 * 4];
        for y in 6..40 {
            raw[(y * 80 + 10) * 4..(y * 80 + 70) * 4].fill(20);
        }
        let hit = super::SnapRect::solid_control([48, 15], &raw, (80, 50)).unwrap();
        assert_eq!((hit.x, hit.y, hit.w, hit.h), (10, 6, 60, 34));
        raw[(6 * 80 + 38) * 4] = 88;
        assert!(super::SnapRect::solid_control([48, 15], &raw, (80, 50)).is_none());
        assert!(super::SnapRect::solid_control([-7, 15], &raw, (80, 50)).is_none());
    }
    use super::{Picker, SelRect, SnapRect};

    #[test]
    fn snap_only_trims_confirmed_background_outside_a_flat_control() {
        let mut bgra = vec![240; 90 * 56 * 4];
        let target = SnapRect {
            x: 12,
            y: 8,
            w: 64,
            h: 36,
        };
        for y in 8..44 {
            bgra[(y * 90 + 12) * 4..(y * 90 + 76) * 4].fill(64);
        }
        let check = |rect: SnapRect, bytes: &[u8]| rect.align_flat_edges([50, 32], bytes, (90, 56));
        let loose = SnapRect {
            x: 11,
            y: 7,
            w: 66,
            h: 38,
        };
        assert_eq!(check(loose, &bgra), target);
        assert_eq!(check(SnapRect { h: 37, ..target }, &bgra), target);
        assert_eq!(check(target, &bgra), target);
        assert_eq!(loose.align_flat_edges([11, 32], &bgra, (90, 56)), loose);
        assert_eq!(check(loose, &bgra[4..]), loose);
        let clipped = SnapRect { x: -2, ..target };
        assert_eq!(check(clipped, &bgra), clipped);
        bgra[(44 * 90 + 25) * 4] = 11;
        assert_eq!(check(loose, &bgra), loose);
    }

    #[test]
    fn both_drag_directions_include_the_last_pixel_at_every_scale() {
        for s in [1., 1.25, 1.5, 1.75, 2.] {
            let a = (85. / s, 115. / s);
            let b = (635. / s, 455. / s);
            for r in [SelRect::from_drag(a, b, s), SelRect::from_drag(b, a, s)] {
                assert_eq!(r.to_physical(s, 1024, 768), (85, 115, 551, 341));
                assert_eq!(r.to_physical(s, 600, 400), (85, 115, 515, 285));
            }
        }
    }
    #[test]
    fn wheel_steps_between_control_and_window_and_ignores_stale_results() {
        let button = SnapRect {
            x: 5,
            y: 12,
            w: 60,
            h: 30,
        };
        let window = SnapRect {
            x: 0,
            y: 0,
            w: 1200,
            h: 720,
        };
        let mut picker = Picker {
            requested: Some([12, 20]),
            ..Default::default()
        };
        assert!(!picker.update(
            [0, 0],
            vec![SnapRect {
                x: 0,
                y: 0,
                w: 4,
                h: 4
            }]
        ));
        assert!(picker.update([12, 20], vec![button, window]));
        assert_eq!(picker.current(), Some(button));
        assert!(!picker.update([11, 20], vec![window]));
        assert_eq!(picker.current(), Some(button));
        assert!(picker.step(3.));
        assert!(!picker.step(3.));
        assert!(!picker.update([12, 20], vec![button, window]));
        assert_eq!(picker.current(), Some(window));
        let field = SnapRect { w: 12, ..button };
        assert!(picker.update([12, 20], vec![field, button, window]));
        assert_eq!(picker.current(), Some(window));
        assert!(!picker.step(-0.5));
        assert!(picker.step(-0.5));
        assert_eq!(picker.current(), Some(button));
        assert!(picker.step(-1.));
        assert_eq!(picker.current(), Some(field));
    }
    #[test]
    fn reverse_drag_is_clamped_at_fractional_scale() {
        let r = SelRect::from_two((120.5, 90.), (-8., 10.));
        assert_eq!(r.to_physical(1.25, 150, 100), (0, 12, 150, 88));
    }
    #[test]
    fn snap_and_export_keep_the_same_device_edges() {
        for scale in [1.25, 1.5, 1.75, 2.25] {
            for i in 0..3840 {
                let x = i as f32;
                let r =
                    SelRect::from_two((x / scale, x / scale), ((x + 1.) / scale, (x + 2.) / scale));
                assert_eq!(r.to_physical(scale, 4096, 4096), (i, i, 1, 2));
            }
        }
    }
    #[test]
    fn selection_coordinates_preserve_device_pixels() {
        for scale in [1., 1.25, 1.5, 2.] {
            let r = SelRect::from_two((12., 24.), (112., 104.));
            assert_eq!(
                r.to_physical(scale, 1920, 1080),
                (
                    (12. * scale) as i32,
                    (24. * scale) as i32,
                    (100. * scale) as u32,
                    (80. * scale) as u32
                )
            );
        }
    }
}
