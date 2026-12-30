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

    pub fn update(&mut self, at: [i32; 2], regions: Vec<SnapRect>) -> bool {
        // 较晚返回的控件只有仍包含最新光标位置时才可用于预览。
        if self.requested != Some(at)
            && !self
                .requested
                .is_some_and(|point| regions.first().is_some_and(|r| r.contains(point)))
        {
            return false;
        }
        if self.regions == regions {
            return false;
        }
        // 迟到的网页控件和同一父容器里的指针微移不应撤销手动滚轮选择。
        self.level = self
            .current()
            .filter(|_| self.level > 0)
            .and_then(|current| regions.iter().position(|r| *r == current))
            .unwrap_or(0);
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
    use super::{Picker, SelRect, SnapRect};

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
