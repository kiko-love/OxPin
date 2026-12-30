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
