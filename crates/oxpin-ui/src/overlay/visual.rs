//! A bounded fallback for controls painted into a canvas or hidden from AX.
//! Seek two matching, uninterrupted strips across a button above and below
//! its caption. Confirm all four edges. Never infer a control from text alone.
use super::SnapRect;

struct Pixels<'a> {
    bytes: &'a [u8],
    width: i32,
    height: i32,
}
impl Pixels<'_> {
    fn rgb(&self, x: i32, y: i32) -> Option<[u8; 3]> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        self.bytes.get(i..i + 3)?.try_into().ok()
    }
    fn run(&self, x: i32, y: i32, dx: i32, dy: i32, max: i32, color: [u8; 3]) -> Option<i32> {
        for d in 1..=max {
            let c = self.rgb(x + d * dx, y + d * dy)?;
            if c != color {
                return c
                    .iter()
                    .zip(color)
                    .any(|(v, s)| v.abs_diff(s) > 25)
                    .then_some(d);
            }
        }
        None
    }
    fn candidate(&self, x: i32, probe: i32) -> Option<SnapRect> {
        let fill = self.rgb(x, probe)?;
        let l = x - self.run(x, probe, -1, 0, 420, fill)? + 1;
        let r = x + self.run(x, probe, 1, 0, 420, fill)?;
        let w = r - l;
        if !(40..=520).contains(&w) {
            return None;
        }
        let col = l + (w / 7).min(14);
        let t = probe - self.run(col, probe, 0, -1, 112, fill)? + 1;
        let b = probe + self.run(col, probe, 0, 1, 112, fill)?;
        let h = b - t;
        if !(18..=112).contains(&h) || w > h * 14 || w < h {
            return None;
        }
        let edge = |x, y, dx, dy| {
            self.rgb(x, y) == Some(fill)
                && self
                    .rgb(x + dx, y + dy)
                    .is_some_and(|c| c.iter().zip(fill).any(|(v, s)| v.abs_diff(s) > 25))
        };
        for k in 1..=7 {
            let xx = l + w * k / 8;
            if !edge(xx, t, 0, -1) || !edge(xx, b - 1, 0, 1) {
                return None;
            }
        }
        for k in 1..=3 {
            let yy = t + h * k / 4;
            if !edge(l, yy, -1, 0) || !edge(r - 1, yy, 1, 0) {
                return None;
            }
        }
        Some(SnapRect { x: l, y: t, w, h })
    }
}
pub(super) fn control([x, y]: [i32; 2], raw: &[u8], size: (u32, u32)) -> Option<SnapRect> {
    let image = Pixels {
        bytes: raw,
        width: size.0.try_into().ok()?,
        height: size.1.try_into().ok()?,
    };
    image.rgb(x, y)?;
    for offset in [0, -10, 10, -15, 15, -20, 20, -26, 26, -34, 34, -44, 44] {
        if let Some(hit) = image.candidate(x, y + offset)
            && hit.contains([x, y])
        {
            return Some(hit);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caption_and_rounded_corners_do_not_hide_a_button() {
        let mut raw = vec![240; 240 * 120 * 4];
        for y in 28..76 {
            for x in 20..204 {
                let d = i32::min(x - 20, 203 - x);
                let v = i32::min(y - 28, 75 - y);
                if d + v < 5 || ((75..150).contains(&x) && (44..60).contains(&y)) {
                    continue;
                }
                let i = (y * 240 + x) as usize * 4;
                raw[i..i + 3].copy_from_slice(&[16, 100, 205]);
            }
        }
        let r = control([94, 55], &raw, (240, 120));
        assert_eq!(
            r,
            Some(SnapRect {
                x: 20,
                y: 28,
                w: 184,
                h: 48
            })
        );
        assert!(control([15, 55], &raw, (240, 120)).is_none());
        assert!(control([94, 55], &raw[..40], (240, 120)).is_none());
    }
}
