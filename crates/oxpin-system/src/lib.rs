//! 桌面集成，包括热键、托盘、控件探测、开机自启和覆盖层定位。

#[cfg(windows)]
pub mod autostart;
pub mod hotkey;
#[cfg(not(target_os = "linux"))]
pub mod tray;
#[cfg(windows)]
pub mod uia;
#[cfg(windows)]
pub mod window_topmost;

#[cfg(windows)]
pub use autostart::{
    AutostartError, is_enabled as autostart_enabled, set_enabled as set_autostart,
};
pub use hotkey::{HotkeyError, HotkeyManager, parse_hotkey};
#[cfg(not(target_os = "linux"))]
pub use tray::{Tray, TrayCommand, TrayError};
#[cfg(windows)]
pub use uia::{RegionDetector, SnapRect};
#[cfg(windows)]
pub use window_topmost::place_fullscreen_topmost;

#[cfg(windows)]
pub mod floating;

/// Must run before tray/hotkey HWNDs or capture/UIA workers are created.
#[cfg(windows)]
pub fn initialize_dpi() {
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
    };
    // SAFETY: invoked once at process entry. A manifest may already have selected it.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}
#[cfg(unix)]
mod desktop;
#[cfg(unix)]
pub use desktop::*;
#[cfg(target_os = "macos")]
pub use oxpin_native::{mirror_overlay, window_id};
