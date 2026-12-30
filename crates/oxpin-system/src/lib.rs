//! Windows 集成，包括热键、托盘、控件探测、开机自启和覆盖层定位。

pub mod autostart;
pub mod hotkey;
pub mod tray;
pub mod uia;
pub mod window_topmost;

pub use autostart::{
    AutostartError, is_enabled as autostart_enabled, set_enabled as set_autostart,
};
pub use hotkey::{HotkeyError, HotkeyManager, parse_hotkey};
pub use tray::{Tray, TrayCommand, TrayError};
pub use uia::{RegionDetector, SnapRect};
pub use window_topmost::place_fullscreen_topmost;

pub mod floating;

/// Must run before tray/hotkey HWNDs or capture/UIA workers are created.
pub fn initialize_dpi() {
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
    };
    // SAFETY: invoked once at process entry. A manifest may already have selected it.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}
