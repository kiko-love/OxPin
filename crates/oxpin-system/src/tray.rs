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

        let icon = tray_icon::TrayIconBuilder::new()
            .with_tooltip(tooltip)
            .with_icon(default_icon()?)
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

/// v0.1 使用纯色占位图标，正式图标在里程碑 M1 替换。
fn default_icon() -> Result<tray_icon::Icon, TrayError> {
    const SIZE: u32 = 32;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for _ in 0..SIZE * SIZE {
        rgba.extend_from_slice(&[255, 122, 0, 255]);
    }
    tray_icon::Icon::from_rgba(rgba, SIZE, SIZE).map_err(|e| TrayError::Icon(e.to_string()))
}
