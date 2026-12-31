//! Native placement for GPUI pin windows. Never change a foreign window.
use windows::Win32::{
    Foundation::{HWND, RECT},
    UI::WindowsAndMessaging::*,
};
fn owned(id: isize) -> Option<HWND> {
    let h = HWND(id as *mut _);
    let mut pid = 0;
    // SAFETY: Query only. If the handle is stale the process check fails.
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
    }
    (pid == std::process::id()).then_some(h)
}
pub fn bounds(id: isize) -> Option<[i32; 4]> {
    let h = owned(id)?;
    let mut r = RECT::default();
    // SAFETY: the stack rectangle outlives GetWindowRect.
    unsafe { GetWindowRect(h, &mut r).ok()? };
    Some([r.left, r.top, r.right - r.left, r.bottom - r.top])
}
/// Retire a capture surface on button release without requesting foreground
/// activation or moving any other window in the z-order.
pub fn retire(id: isize) {
    if let Some(h) = owned(id) {
        // SAFETY: h belongs to this process, and no pointers are retained.
        unsafe {
            let _ = SetWindowPos(
                h,
                None,
                0,
                0,
                0,
                0,
                SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_HIDEWINDOW,
            );
        }
    }
}
pub fn show(id: isize, visible: bool) {
    if let Some(h) = owned(id) {
        // SAFETY: no pointers are persisted. Do not activate pins on restore.
        unsafe {
            let _ = ShowWindow(h, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }
}
pub fn place(id: isize, [x, y, w, h]: [i32; 4], first: bool) {
    let Some(handle) = owned(id) else { return };
    // SAFETY: only a window created by this process is repositioned, without activation.
    unsafe {
        let mut flags = SWP_NOACTIVATE;
        if first {
            SetWindowLongPtrW(handle, GWL_STYLE, WS_POPUP.0 as isize);
            flags |= SWP_FRAMECHANGED | SWP_SHOWWINDOW;
        }
        let _ = SetWindowPos(handle, Some(HWND_TOPMOST), x, y, w.max(1), h.max(1), flags);
    }
}
pub fn appearance(id: isize, alpha: u8, pass: bool) {
    let Some(h) = owned(id) else { return };
    // SAFETY: standard layered window flags on a GPUI-owned popup.
    unsafe {
        let mut style = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 | WS_EX_TOOLWINDOW.0;
        if pass {
            style |= WS_EX_TRANSPARENT.0
        } else {
            style &= !WS_EX_TRANSPARENT.0
        }
        if pass || alpha != 255 {
            style |= WS_EX_LAYERED.0
        } else {
            style &= !WS_EX_LAYERED.0
        }
        SetWindowLongPtrW(h, GWL_EXSTYLE, style as isize);
        if style & WS_EX_LAYERED.0 != 0 {
            let _ = SetLayeredWindowAttributes(
                h,
                windows::Win32::Foundation::COLORREF(0),
                alpha,
                LWA_ALPHA,
            );
        }
    }
}

/// Keep the floating controller out of GDI captures, including full-screen regions.
pub fn exclude_from_capture(id: isize) -> bool {
    let Some(handle) = owned(id) else {
        return false;
    };
    // SAFETY: only change this application's own top-level window.
    unsafe { SetWindowDisplayAffinity(handle, WDA_EXCLUDEFROMCAPTURE).is_ok() }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct ScrollTarget {
    child: isize,
    root: isize,
    pid: u32,
    at: [i32; 2],
}
impl ScrollTarget {
    pub fn at([x, y]: [i32; 2]) -> Option<Self> {
        // SAFETY: use the window at the selection, without activating it.
        unsafe {
            let hwnd = WindowFromPoint(windows::Win32::Foundation::POINT { x, y });
            let root = GetAncestor(hwnd, GA_ROOT);
            let mut pid = 0;
            GetWindowThreadProcessId(root, Some(&mut pid));
            (pid != 0 && pid != std::process::id()).then_some(Self {
                child: hwnd.0 as isize,
                root: root.0 as isize,
                pid,
                at: [x, y],
            })
        }
    }
    pub fn same_window(self) -> bool {
        Self::at(self.at).is_some_and(|hit| hit.root == self.root && hit.pid == self.pid)
    }
    pub fn advance(self, horizontal: bool) -> bool {
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        let Some(hit) = Self::at(self.at) else {
            return false;
        };
        // Stop an automatic sequence if a different application takes focus.
        let mut foreground_pid = 0;
        // SAFETY: read-only query. The PID buffer lives through this call.
        unsafe {
            GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut foreground_pid));
        }
        if foreground_pid != self.pid && foreground_pid != std::process::id() {
            return false;
        }
        if hit.pid != self.pid || hit.root != self.root || hit.child != self.child {
            return false;
        }
        let [x, y] = self.at;
        let (msg, delta) = if horizontal {
            (WM_MOUSEHWHEEL, 120i16)
        } else {
            (WM_MOUSEWHEEL, -120i16)
        };
        let pos = (x as u16 as u32) | ((y as u16 as u32) << 16);
        // SAFETY: wheel messages carry integers only. No global injection,
        // cursor movement or foreground activation. Recheck the target first.
        unsafe {
            PostMessageW(
                Some(HWND(self.child as *mut _)),
                msg,
                WPARAM((delta as u16 as usize) << 16),
                LPARAM(pos as isize),
            )
            .is_ok()
        }
    }
}
