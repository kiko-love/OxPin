//! 系统托盘：图标 + 菜单（截图 / 设置 / 退出）。

use muda::{Menu, MenuItem, PredefinedMenuItem};

#[derive(Debug, thiserror::Error)]
pub enum TrayError {
    #[error("托盘菜单错误: {0}")]
    Menu(String),
    #[error("托盘图标错误: {0}")]
    Icon(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    Capture,
    OpenSettings,
    Quit,
}

pub struct Tray {
    _menu: Menu,
    /// 保持存活以维持托盘图标；轮询走全局菜单事件通道。
    _icon: tray_icon::TrayIcon,
}

impl Tray {
    /// 创建托盘。必须在主线程创建（其内部窗口依赖该线程的消息泵）。
    pub fn new(tooltip: &str) -> Result<Self, TrayError> {
        let menu = Menu::new();
        let capture = MenuItem::with_id("capture", "截图", true, None);
        let settings = MenuItem::with_id("settings", "设置", true, None);
        let separator = PredefinedMenuItem::separator();
        let quit = MenuItem::with_id("quit", "退出", true, None);
        menu.append(&capture)
            .map_err(|e| TrayError::Menu(e.to_string()))?;
        for (id, label) in [
            ("pin", "剪贴板贴图"),
            ("toggle-pins", "隐藏 / 显示全部贴图"),
            ("arrange", "按组排列贴图"),
            ("unlock", "解除穿透与锁定"),
        ] {
            menu.append(&MenuItem::with_id(id, label, true, None))
                .map_err(|e| TrayError::Menu(e.to_string()))?;
        }
        menu.append(&settings)
            .map_err(|e| TrayError::Menu(e.to_string()))?;
        menu.append(&separator)
            .map_err(|e| TrayError::Menu(e.to_string()))?;
        menu.append(&quit)
            .map_err(|e| TrayError::Menu(e.to_string()))?;

        let builder = tray_icon::TrayIconBuilder::new();
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(default_icon()?);
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(default_icon()?);
        let icon = builder
            .with_tooltip(tooltip)
            .with_menu(Box::new(menu.clone()))
            .build()
            .map_err(|e| TrayError::Icon(e.to_string()))?;
        Ok(Self {
            _menu: menu,
            _icon: icon,
        })
    }

    /// 非阻塞轮询一条菜单命令。
    pub fn poll(&self) -> Option<TrayCommand> {
        while let Ok(ev) = muda::MenuEvent::receiver().try_recv() {
            match ev.id().as_ref() {
                "capture" => return Some(TrayCommand::Capture),
                "settings" => return Some(TrayCommand::OpenSettings),
                "quit" => return Some(TrayCommand::Quit),
                _ => continue,
            }
        }
        None
    }
}

#[cfg(windows)]
fn default_icon() -> Result<tray_icon::Icon, TrayError> {
    const SIZE: u32 = 32;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for _ in 0..SIZE * SIZE {
        rgba.extend_from_slice(&[255, 122, 0, 255]);
    }
    tray_icon::Icon::from_rgba(rgba, SIZE, SIZE).map_err(|e| TrayError::Icon(e.to_string()))
}

/// Let AppKit tint the viewfinder to match either menu-bar appearance.
#[cfg(target_os = "macos")]
fn default_icon() -> Result<tray_icon::Icon, TrayError> {
    const SIZE: u32 = 40;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x.min(SIZE - 1 - x);
            let dy = y.min(SIZE - 1 - y);
            let corner = (4..14).contains(&dx) && (5..15).contains(&dy) && (dx < 8 || dy < 9);
            let scan = (18..22).contains(&y) && dx >= 11;
            if corner || scan {
                rgba[((y * SIZE + x) * 4 + 3) as usize] = 255;
            }
        }
    }
    tray_icon::Icon::from_rgba(rgba, SIZE, SIZE).map_err(|e| TrayError::Icon(e.to_string()))
}
