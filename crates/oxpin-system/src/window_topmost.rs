//! GPUI 创建窗口后直接校准显示区域，避免按标题轮询导致首帧偏移。
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_STYLE, GetSystemMetrics, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, HWND_TOPMOST, SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, WS_POPUP,
};
use windows::core::BOOL;

pub(crate) static OVERLAY: AtomicIsize = AtomicIsize::new(0);

/// 在隐藏阶段分配全屏交换链，触发时直接显示。只接受本进程主线程持有的窗口。
pub fn place_overlay(handle: isize, frame: Option<(u32, u32)>) -> bool {
    let hwnd = HWND(handle as *mut _);
    // SAFETY: 先校验句柄所属进程，操作期间窗口仍由主线程持有。
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != std::process::id() {
            return false;
        }
        OVERLAY.store(handle, Ordering::Release);
        let (width, height, flags) = match frame {
            Some((w, h)) => (w as i32, h as i32, SWP_SHOWWINDOW),
            None => {
                // 样式为 0 的顶层窗口仍有隐形边框，会缩放冻结图并偏移裁剪坐标。
                SetWindowLongPtrW(hwnd, GWL_STYLE, WS_POPUP.0 as isize);
                (
                    GetSystemMetrics(SM_CXVIRTUALSCREEN),
                    GetSystemMetrics(SM_CYVIRTUALSCREEN),
                    SWP_FRAMECHANGED | SWP_NOACTIVATE,
                )
            }
        };
        if SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            width,
            height,
            flags,
        )
        .is_err()
        {
            return false;
        }
        if frame.is_some() {
            let _ = SetForegroundWindow(hwnd);
        }
        true
    }
}

struct WindowCtx<'a> {
    pid: u32,
    title: &'a str,
    hits: usize,
}

/// 把本进程中标题精确匹配的窗口置顶并铺满主显示器（同时强制显示）。
/// 不以可见性为前置条件（不可见正是要修复的症状之一）。
/// 返回命中的窗口数（0 = 未找到，调用方记录诊断）。
pub fn place_fullscreen_topmost(title: &str) -> usize {
    let mut ctx = WindowCtx {
        pid: std::process::id(),
        title,
        hits: 0,
    };
    let ctx_ptr = &mut ctx as *mut WindowCtx;
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(ctx_ptr as isize));
    }
    ctx.hits
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(lparam.0 as *mut WindowCtx<'_>) };
    // 注意：GetWindowThreadProcessId 的返回值是线程 id，进程 id 经出参获取。
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid != ctx.pid {
        return true.into();
    }
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len == 0 {
        return true.into();
    }
    let mut buf = vec![0u16; len as usize + 1];
    unsafe { GetWindowTextW(hwnd, &mut buf) };
    if String::from_utf16_lossy(&buf[..len as usize]) != ctx.title {
        return true.into();
    }
    // 显示（SetWindowPlacement 场景下窗口可能处于隐藏状态）+ 置顶 + 铺满主屏。
    let (w, h) = (unsafe { GetSystemMetrics(SM_CXSCREEN) }, unsafe {
        GetSystemMetrics(SM_CYSCREEN)
    });
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            w,
            h,
            SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
    }
    ctx.hits += 1;
    true.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_title_hits_zero() {
        assert_eq!(place_fullscreen_topmost("OxPin-不存在的窗口-9x9"), 0);
    }
}
