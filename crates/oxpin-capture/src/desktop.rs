//! Virtual desktop coordinates are physical pixels. Only convert to logical pixels at the view boundary.
#[cfg(windows)]
use windows::Win32::{
    Foundation::{LPARAM, RECT},
    Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR},
    UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    },
};
#[cfg(windows)]
use windows::core::BOOL;
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Screen {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Screen {
    pub fn local(&self, [x, y]: [i32; 2]) -> [i32; 2] {
        [x - self.x, y - self.y]
    }
    pub fn global(&self, [x, y]: [i32; 2]) -> [i32; 2] {
        [x + self.x, y + self.y]
    }
    pub fn contains(&self, [x, y]: [i32; 2]) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }
    #[cfg(unix)]
    pub fn bounds() -> Self {
        #[cfg(target_os = "linux")]
        if crate::is_wayland() {
            return crate::wayland::bounds().unwrap_or_default();
        }
        let [x, y, w, h] = oxpin_native::display().unwrap_or_default();
        Self { x, y, w, h }
    }
    #[cfg(unix)]
    pub fn monitors() -> Vec<Self> {
        let displays: Vec<_> = oxpin_native::monitors()
            .into_iter()
            .filter(|r| r[2] > 0 && r[3] > 0)
            .map(|[x, y, w, h]| Self { x, y, w, h })
            .collect();
        if displays.is_empty() {
            vec![Self::bounds()]
        } else {
            displays
        }
    }
    #[cfg(windows)]
    pub fn bounds() -> Self {
        // SAFETY: System metrics do not retain pointers.
        unsafe {
            Self {
                x: GetSystemMetrics(SM_XVIRTUALSCREEN),
                y: GetSystemMetrics(SM_YVIRTUALSCREEN),
                w: GetSystemMetrics(SM_CXVIRTUALSCREEN),
                h: GetSystemMetrics(SM_CYVIRTUALSCREEN),
            }
        }
    }
    #[cfg(windows)]
    pub fn monitors() -> Vec<Self> {
        unsafe extern "system" fn add(_: HMONITOR, _: HDC, r: *mut RECT, data: LPARAM) -> BOOL {
            // SAFETY: EnumDisplayMonitors calls this synchronously with a valid rectangle.
            let (r, out) = unsafe { (*r, &mut *(data.0 as *mut Vec<Screen>)) };
            out.push(Screen {
                x: r.left,
                y: r.top,
                w: r.right - r.left,
                h: r.bottom - r.top,
            });
            true.into()
        }
        let mut out = Vec::<Self>::new();
        // SAFETY: out lives until enumeration returns.
        unsafe {
            let _ = EnumDisplayMonitors(
                None,
                None,
                Some(add),
                LPARAM(std::ptr::addr_of_mut!(out) as isize),
            );
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn negative_origins_are_reversible() {
        let bounds = Screen {
            x: -2560,
            y: -540,
            w: 4480,
            h: 1620,
        };
        for p in [[-2560, -540], [-1, -2], [0, 0], [1919, 1079]] {
            assert!(bounds.contains(p));
            assert_eq!(bounds.global(bounds.local(p)), p)
        }
        assert!(!bounds.contains([1920, 1080]));
    }
}
