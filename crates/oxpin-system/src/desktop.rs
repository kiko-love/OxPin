use std::time::Instant;
#[derive(Debug, Clone, Copy)]
pub struct SnapRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
// Accessibility providers may report off-screen rectangles or multiple wrappers
// for a single control. Clip before area comparisons and keep the window last.
fn hierarchy([px, py]: [i32; 2], window: Option<[i32; 4]>, raw: Vec<[i32; 4]>) -> Vec<SnapRect> {
    let mut out = Vec::with_capacity(raw.len() + 1);
    for [x, y, w, h] in raw.into_iter().chain(window) {
        let (mut l, mut t, mut r, mut b) = (x, y, x.saturating_add(w), y.saturating_add(h));
        if let Some([u, v, a, c]) = window {
            l = l.max(u);
            t = t.max(v);
            r = r.min(u.saturating_add(a));
            b = b.min(v.saturating_add(c));
        }
        let (w, h) = (r.saturating_sub(l), b.saturating_sub(t));
        if (l..r).contains(&px)
            && (t..b).contains(&py)
            && (4..=65536).contains(&w)
            && (4..=65536).contains(&h)
        {
            out.push(SnapRect { x: l, y: t, w, h });
        }
    }
    out.sort_unstable_by_key(|r| (i64::from(r.w) * i64::from(r.h), r.x, r.y, r.w));
    out.dedup_by_key(|r| (r.x, r.y, r.w, r.h));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hit_path_keeps_nested_controls_and_clips_at_negative_origins() {
        let v = hierarchy(
            [-250, 62],
            Some([-500, 0, 450, 240]),
            vec![
                [-800, 0, 900, 300],
                [-320, 48, 130, 40],
                [-320, 48, 130, 40],
                [-480, 25, 385, 122],
                [-199, 12, 15, 40],
                [1, 1, i32::MAX, i32::MAX],
            ],
        );
        assert_eq!(
            v.iter().map(|r| (r.x, r.w)).collect::<Vec<_>>(),
            [(-320, 130), (-480, 385), (-500, 450)]
        );
    }
}

fn pick(at: [i32; 2]) -> Vec<SnapRect> {
    #[cfg(target_os = "linux")]
    if let Some((window, controls)) = oxpin_native::compositor::pick(at) {
        return hierarchy(at, Some(window), controls);
    }
    let target = oxpin_native::target(at);
    let controls = oxpin_native::controls(at, target.map_or(0, |(id, _)| id));
    hierarchy(at, target.map(|(_, r)| r), controls)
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
            let mut last: Option<(Instant, [i32; 2], Vec<SnapRect>, Instant)> = None;
            let metrics = std::env::var_os("OXPIN_METRICS").is_some();
            while let Some((start, at)) = next() {
                if let Some((session, point, regions, stamp)) = &last
                    && *session == start
                    && stamp.elapsed().as_millis() < 60
                    && point[0].abs_diff(at[0]) <= 4
                    && point[1].abs_diff(at[1]) <= 4
                    && regions.len() > 1
                    && regions.iter().all(|r| {
                        (r.x..r.x + r.w).contains(&at[0]) && (r.y..r.y + r.h).contains(&at[1])
                    })
                {
                    if !publish(start, at, regions.clone(), false) {
                        break;
                    }
                    continue;
                }
                let now = Instant::now();
                let regions = pick(at);
                if metrics {
                    eprintln!(
                        "[oxpin] picker={}us depth={} leaf={:?}",
                        now.elapsed().as_micros(),
                        regions.len(),
                        regions.first()
                    );
                }
                last = Some((start, at, regions.clone(), Instant::now()));
                if !publish(start, at, regions, false) {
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
            let [x, y, ..] = oxpin_native::display().unwrap_or_default();
            oxpin_native::place(id, [x, y, w as i32, h as i32], true)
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
