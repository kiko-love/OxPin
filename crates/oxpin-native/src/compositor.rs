//! A compositor can supply visible client rectangles in the captured output.
//! Cache geometry only. Translate AT-SPI window-local coordinates on the picker
//! thread, without asking the client for global Wayland coordinates.
use std::sync::RwLock;
mod portal;
pub use portal::publish_portal;

unsafe extern "C" {
    fn ox_window_controls(pid: u32, x: i32, y: i32, rects: *mut i32, capacity: i32) -> i32;
}
#[derive(Clone, Copy, Debug)]
pub struct Client {
    pub pid: u32,
    pub rect: [i32; 4],
    pub scale: [f64; 2],
}
static WINDOWS: RwLock<Vec<Client>> = RwLock::new(Vec::new());

pub fn publish(windows: Vec<Client>) {
    portal::clear();
    if let Ok(mut clients) = WINDOWS.write() {
        *clients = windows;
    }
}
impl Client {
    fn to_pixels(self, [x, y, w, h]: [i32; 4]) -> [i32; 4] {
        let [sx, sy] = self.scale;
        let px = |a: i32| (f64::from(a) * sx).round() as i32;
        let py = |a: i32| (f64::from(a) * sy).round() as i32;
        let left = px(x);
        let top = py(y);
        [
            self.rect[0].saturating_add(left),
            self.rect[1].saturating_add(top),
            px(x.saturating_add(w)).saturating_sub(left),
            py(y.saturating_add(h)).saturating_sub(top),
        ]
    }
    fn local(self, [x, y]: [i32; 2]) -> Option<[i32; 2]> {
        let [l, t, w, h] = self.rect;
        let dx = x.checked_sub(l)?;
        let dy = y.checked_sub(t)?;
        ((0..w).contains(&dx) && (0..h).contains(&dy)).then(|| {
            [
                (f64::from(dx) / self.scale[0]).floor() as i32,
                (f64::from(dy) / self.scale[1]).floor() as i32,
            ]
        })
    }
}
pub fn pick(at: [i32; 2]) -> Option<([i32; 4], Vec<[i32; 4]>)> {
    if let Some(hit) = portal::pick(at) {
        return Some(hit);
    }
    let (client, [x, y]) = WINDOWS
        .read()
        .ok()?
        .iter()
        .find_map(|c| c.local(at).map(|p| (*c, p)))?;
    let mut out = [[0; 4]; 20];
    // SAFETY: This blocking query fills at most 20 rectangles and retains no references.
    let n =
        unsafe { ox_window_controls(client.pid, x, y, out.as_mut_ptr().cast(), out.len() as i32) };
    let controls = out[..n.clamp(0, 20) as usize]
        .iter()
        .map(|r| client.to_pixels(*r))
        .collect();
    Some((client.rect, controls))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scaled_client_at_output_edge() {
        let client = Client {
            pid: 1,
            rect: [-80, 120, 500, 360],
            scale: [1.25, 1.25],
        };
        assert_eq!(client.local([45, 145]), Some([100, 20]));
        assert_eq!(client.local([420, 145]), None);
        assert_eq!(client.to_pixels([100, 20, 184, 48]), [45, 145, 230, 60]);
    }
}
