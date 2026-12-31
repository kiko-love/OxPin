use std::time::Instant;
#[derive(Debug, Clone, Copy)]
pub struct SnapRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub struct RegionDetector;
impl RegionDetector {
    pub fn cursor_position() -> Option<[i32; 2]> {
        oxpin_native::cursor()
    }
    pub fn spawn_picker(
        mut next: impl FnMut() -> Option<(Instant, [i32; 2])> + Send + 'static,
        mut publish: impl FnMut(Instant, [i32; 2], Vec<SnapRect>, bool) -> bool + Send + 'static,
    ) {
        std::thread::spawn(move || {
            while let Some((start, at)) = next() {
                let target =
                    oxpin_native::target(at).map(|(_, [x, y, w, h])| SnapRect { x, y, w, h });
                if !publish(start, at, target.into_iter().collect(), false) {
                    break;
                }
            }
        });
    }
}
pub mod window_topmost {
    pub fn place_overlay(id: isize, frame: Option<(u32, u32)>) -> bool {
        if id == 0 {
            return false;
        }
        if let Some((w, h)) = frame {
            oxpin_native::place(id, [0, 0, w as i32, h as i32], true)
        } else {
            oxpin_native::show(id, false)
        }
        true
    }
}
pub mod floating {
    pub use oxpin_native::{bounds, show, style as appearance};
    pub fn retire(id: isize) {
        show(id, false)
    }
    pub fn place(id: isize, rect: [i32; 4], _: bool) {
        oxpin_native::place(id, rect, false)
    }
    // X11 and Core Graphics capture visible pixels. Refuse to stitch an overlapping panel.
    pub fn exclude_from_capture(_: isize) -> bool {
        false
    }
    #[derive(Default, Clone, Copy)]
    pub struct ScrollTarget {
        id: isize,
        point: [i32; 2],
    }
    impl ScrollTarget {
        pub fn at(point: [i32; 2]) -> Option<Self> {
            oxpin_native::target(point).map(|(id, _)| Self { id, point })
        }
        pub fn same_window(self) -> bool {
            oxpin_native::target(self.point).is_some_and(|(id, _)| id == self.id)
        }
        pub fn advance(self, horizontal: bool) -> bool {
            oxpin_native::advance(self.id, self.point, horizontal)
        }
    }
}
pub fn initialize_dpi() {
    oxpin_native::start()
}
pub type AutostartError = std::io::Error;
fn startup_file() -> std::io::Result<std::path::PathBuf> {
    #[cfg(target_os = "macos")]
    let file =
        dirs::home_dir().map(|p| p.join("Library/LaunchAgents/io.github.kiko-love.OxPin.plist"));
    #[cfg(target_os = "linux")]
    let file = dirs::config_dir().map(|p| p.join("autostart/oxpin.desktop"));
    file.ok_or_else(|| std::io::Error::other("无法定位登录项目目录"))
}
pub fn autostart_enabled() -> std::io::Result<bool> {
    startup_file()?.try_exists()
}
pub fn set_autostart(on: bool) -> std::io::Result<()> {
    let file = startup_file()?;
    if !on {
        return match std::fs::remove_file(file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            result => result,
        };
    }
    let path = std::env::current_exe()?;
    let exe = path
        .to_str()
        .ok_or_else(|| std::io::Error::other("应用路径无效"))?;
    #[cfg(target_os = "macos")]
    let content = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>Label</key><string>io.github.kiko-love.OxPin</string>
<key>ProgramArguments</key><array><string>{}</string><string>--background</string></array><key>RunAtLoad</key><true/></dict></plist>"#,
        exe.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    );
    #[cfg(target_os = "linux")]
    let content = {
        if !exe
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "/_-.+".contains(ch))
        {
            return Err(std::io::Error::other("请从系统安装目录设置自启"));
        }
        format!(
            "[Desktop Entry]\nType=Application\nName=OxPin\nExec={exe} --background\nTerminal=false\n"
        )
    };
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?
    }
    std::fs::write(file, content)
}
