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
