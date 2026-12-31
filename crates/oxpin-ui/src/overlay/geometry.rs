use super::SnapRect;
use oxpin_capture::Screen;

pub(super) const EDGES: [[i32; 2]; 8] = [
    [-1, -1],
    [0, -1],
    [1, -1],
    [1, 0],
    [1, 1],
    [0, 1],
    [-1, 1],
    [-1, 0],
];

impl SnapRect {
    pub fn from_desktop(self, bounds: Screen) -> Self {
        let [x, y] = bounds.local([self.x, self.y]);
        Self { x, y, ..self }
    }
    pub fn desktop(self, bounds: Screen) -> Self {
        let [x, y] = bounds.global([self.x, self.y]);
        Self { x, y, ..self }
    }
    pub fn resize(self, edge: [i32; 2], delta: [i32; 2], (w, h): (u32, u32)) -> Self {
        fn axis(start: i32, len: i32, max: i32, side: i32, d: i32) -> (i32, i32) {
            // A single physical pixel is selectable even on a fractional-DPI
            // display. Grow inward when it lies on the first or last edge.
            if max < 2 {
                return (0, max.max(0));
            }
            let start = start.clamp(0, max - 2);
            let len = len.clamp(2, max - start);
            let last = start + len;
            match side {
                -1 => {
                    let x = (start + d).clamp(0, last - 2);
                    (x, last - x)
                }
                1 => (start, (len + d).clamp(2, max - start)),
                _ => (start, len),
            }
        }
        let (x, w) = axis(self.x, self.w, w as i32, edge[0], delta[0]);
        let (y, h) = axis(self.y, self.h, h as i32, edge[1], delta[1]);
        Self { x, y, w, h }
    }
    pub fn fit(mut self, (w, h): (u32, u32)) -> Self {
        self.w = self.w.clamp(2, (w as i32).max(2));
        self.h = self.h.clamp(2, (h as i32).max(2));
        self.x = self.x.clamp(0, (w as i32 - self.w).max(0));
        self.y = self.y.clamp(0, (h as i32 - self.h).max(0));
        self
    }
    pub fn moved(self, [dx, dy]: [i32; 2], size: (u32, u32)) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
        .fit(size)
    }
    pub fn handle(self, [x, y]: [i32; 2]) -> [i32; 2] {
        [self.x + (x + 1) * self.w / 2, self.y + (y + 1) * self.h / 2]
    }
    pub fn edge(self, pt: [i32; 2], pad: i32) -> Option<[i32; 2]> {
        let [x, y] = pt;
        if x < self.x - pad
            || x > self.x + self.w + pad
            || y < self.y - pad
            || y > self.y + self.h + pad
        {
            return None;
        }
        let side = |v: i32, left: i32, n: i32| {
            if (v - left).abs() <= pad {
                -1
            } else if (v - left - n).abs() <= pad {
                1
            } else {
                0
            }
        };
        let e = [side(x, self.x, self.w), side(y, self.y, self.h)];
        (e != [0, 0]).then_some(e)
    }
}

#[derive(Clone)]
pub(super) enum Drag {
    Frame {
        at: [i32; 2],
        rect: SnapRect,
        edge: [i32; 2],
    },
    Item {
        index: usize,
        at: [i32; 2],
        original: oxpin_annotate::Annotation,
        endpoint: Option<usize>,
    },
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_handles_clamp_at_far_edge() {
        let r = SnapRect {
            x: 5,
            y: 4,
            w: 90,
            h: 90,
        };
        for edge in EDGES {
            assert_eq!(r.edge(r.handle(edge), 2), Some(edge));
            for d in [[-100, 100], [100, -100], [3, 2]] {
                let result = r.resize(edge, d, (100, 100));
                assert_eq!(result, result.fit((100, 100)));
                assert!(result.w >= 2 && result.h >= 2);
            }
        }
    }
    #[test]
    fn resize_one_pixel_at_screen_edges() {
        for (x, y) in [(0, 0), (3999, 2059)] {
            let r = SnapRect { x, y, w: 1, h: 1 };
            for e in EDGES {
                let a = r.resize(e, [0, 0], (4000, 2060));
                assert_eq!(a, a.fit((4000, 2060)));
            }
        }
    }
    #[test]
    fn mixed_dpi_negative_origin_roundtrips() {
        let virtual_screen = Screen {
            x: -1920,
            y: -270,
            w: 4480,
            h: 1710,
        };
        let r = SnapRect {
            x: -44,
            y: 20,
            w: 90,
            h: 43,
        };
        let local = r.from_desktop(virtual_screen);
        assert_eq!(local.desktop(virtual_screen), r);
        for scale in [1., 1.25, 1.5, 1.75, 2.25] {
            assert_eq!(
                local.rect(scale).to_physical(scale, 4480, 1710),
                (1876, 290, 90, 43)
            );
        }
    }
}
