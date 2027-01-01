//! Only use compositor-authorized pixels. Never try XWayland's partial root.
//! Blocking calls run on the screenshot or clipboard worker.
use super::{BgraFrame, CaptureError, CaptureFrame, Screen};
use image::{ImageEncoder, ImageFormat, ImageReader};
use std::{
    io::{Cursor, Read, Write},
    process::{Command, Stdio},
    sync::RwLock,
};
static LAST: RwLock<Option<Screen>> = RwLock::new(None);
pub(crate) fn bounds() -> Option<Screen> {
    *LAST.read().ok()?
}
fn png(bytes: &[u8]) -> Result<CaptureFrame, String> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(400_000_000);
    reader.limits(limits);
    let rgba = reader
        .decode()
        .map_err(|_| "未能解码桌面返回的 PNG 图片")?
        .into_rgba8();
    Ok(CaptureFrame {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

fn query(program: &str, args: &[&str], limit: u64) -> Option<Vec<u8>> {
    let mut child = Command::new("/usr/bin/timeout")
        .args(["-k", "1s", "8s", program])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut data = Vec::new();
    let read = child.stdout.take()?.take(limit + 1).read_to_end(&mut data);
    let ok = child.wait().ok()?.success();
    (ok && read.is_ok() && data.len() as u64 <= limit).then_some(data)
}
fn focused(outputs: &[u8]) -> Option<(String, String)> {
    let list: serde_json::Value = serde_json::from_slice(outputs).ok()?;
    let current = list
        .as_array()?
        .iter()
        .find(|v| v["focused"] == true && v["active"] == true)?;
    let scale = current["scale"].as_f64().unwrap_or(1.0);
    if !(0.25..=8.0).contains(&scale) {
        return None;
    }
    Some((current["name"].as_str()?.to_owned(), scale.to_string()))
}
// Read this once before the overlay covers the current workspace. Keep only
// the client PID and geometry. No titles or accessibility text are retained.
fn layout(
    tree: &[u8],
    output: &str,
    frame: &CaptureFrame,
) -> Vec<oxpin_native::compositor::Client> {
    use oxpin_native::compositor::Client;
    use serde_json::Value;
    fn rect(v: &Value) -> Option<[i32; 4]> {
        let i = |key: &str| i32::try_from(v[key].as_i64()?).ok();
        Some([i("x")?, i("y")?, i("width")?, i("height")?])
    }
    fn walk(v: &Value, origin: [i32; 2], scale: [f64; 2], out: &mut Vec<Client>) {
        for group in ["floating_nodes", "nodes"] {
            if let Some(children) = v[group].as_array() {
                for child in children.iter().rev() {
                    walk(child, origin, scale, out)
                }
            }
        }
        if v["visible"] != true {
            return;
        }
        let Some(pid) = v["pid"].as_u64().and_then(|p| u32::try_from(p).ok()) else {
            return;
        };
        if pid == std::process::id() || pid == 0 {
            return;
        }
        let Some([x, y, w, h]) = rect(&v["rect"]) else {
            return;
        };
        let [dx, dy, w, h] = rect(&v["window_rect"])
            .filter(|r| r[2] > 0 && r[3] > 0)
            .unwrap_or([0, 0, w, h]);
        let point = |n: i32, d: i32, axis: usize| {
            ((f64::from(n) + f64::from(d) - f64::from(origin[axis])) * scale[axis]).round() as i32
        };
        let rect = [
            point(x, dx, 0),
            point(y, dy, 1),
            (f64::from(w) * scale[0]).round() as i32,
            (f64::from(h) * scale[1]).round() as i32,
        ];
        out.push(Client { pid, rect, scale });
    }
    let mut windows = Vec::new();
    if let Ok(root) = serde_json::from_slice::<Value>(tree)
        && let Some(node) = root["nodes"].as_array().and_then(|nodes| {
            nodes
                .iter()
                .find(|n| n["type"] == "output" && n["name"] == output)
        })
        && let Some([x, y, w, h]) = rect(&node["rect"])
        && w > 0
        && h > 0
    {
        walk(
            node,
            [x, y],
            [
                f64::from(frame.width) / f64::from(w),
                f64::from(frame.height) / f64::from(h),
            ],
            &mut windows,
        );
    }
    windows
}

fn desktop(snapshot: bool) -> Result<CaptureFrame, CaptureError> {
    if snapshot {
        oxpin_native::compositor::publish(Vec::new());
    }
    if std::env::var_os("SWAYSOCK").is_some() {
        // Sway focuses the output that receives the launch shortcut. Capture
        // that output alone at native resolution, even on a mixed-scale desk.
        if let Some((output, scale)) =
            query("/usr/bin/swaymsg", &["-r", "-t", "get_outputs"], 1_000_000)
                .and_then(|data| focused(&data))
            && let Some(data) = query(
                "/usr/bin/grim",
                &["-l", "0", "-o", &output, "-s", &scale, "-"],
                400_000_000,
            )
        {
            let frame = png(&data).map_err(CaptureError::Desktop)?;
            if snapshot
                && let Some(tree) = query("/usr/bin/swaymsg", &["-r", "-t", "get_tree"], 4_000_000)
            {
                oxpin_native::compositor::publish(layout(&tree, &output, &frame));
            }
            return Ok(frame);
        }
    }
    let file = oxpin_native::portal_screenshot()
        .map_err(|message| CaptureError::Desktop(message.into()))?
        .ok_or(CaptureError::Cancelled)?;
    let mut buf = Vec::new();
    std::fs::File::open(file)
        .and_then(|f| f.take(400_000_001).read_to_end(&mut buf))
        .map_err(|_| CaptureError::Desktop("无法读取桌面门户返回的图片".into()))?;
    if buf.len() > 400_000_000 {
        return Err(CaptureError::Desktop("桌面图片超过支持尺寸".into()));
    }
    let frame = png(&buf).map_err(CaptureError::Desktop)?;
    if snapshot
        && std::env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .split(':')
            .any(|d| d.eq_ignore_ascii_case("GNOME") || d.eq_ignore_ascii_case("KDE"))
    {
        oxpin_native::compositor::publish_portal(&frame.rgba, frame.width, frame.height);
    }
    Ok(frame)
}

pub(crate) fn capture(region: Option<Screen>) -> Result<(BgraFrame, Screen), CaptureError> {
    let mut f = desktop(region.is_none())?;
    let full = Screen {
        x: 0,
        y: 0,
        w: f.width as i32,
        h: f.height as i32,
    };
    if let Some(area) = region {
        f = f
            .crop(area.x, area.y, area.w as u32, area.h as u32)
            .ok_or_else(|| CaptureError::Desktop("选区超出当前输出，请重新框选".into()))?;
    } else if let Ok(mut state) = LAST.write() {
        *state = Some(full);
    }
    for p in f.rgba.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Ok((
        BgraFrame {
            width: f.width,
            height: f.height,
            pixels: f.rgba,
        },
        region.unwrap_or(full),
    ))
}

pub fn copy(f: &CaptureFrame) -> Result<(), String> {
    // Some compositors never grant the helper focus after a portal closes.
    // Bound the wait including the pipe write, as we do for clipboard reads.
    let mut child = Command::new("/usr/bin/timeout")
        .args(["-k", "1s", "8s", "/usr/bin/wl-copy"])
        .args(["--type", "image/png"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "请安装 wl-clipboard 后重试")?;
    let mut stream = std::io::BufWriter::new(child.stdin.take().ok_or("无法写入剪贴板")?);
    let result = image::codecs::png::PngEncoder::new_with_quality(
        &mut stream,
        image::codecs::png::CompressionType::Fast,
        image::codecs::png::FilterType::NoFilter,
    )
    .write_image(&f.rgba, f.width, f.height, image::ExtendedColorType::Rgba8);
    let sent = stream.flush().is_ok();
    drop(stream);
    if !child.wait().is_ok_and(|s| s.success()) || result.is_err() || !sent {
        return Err("Wayland 剪贴板写入失败".into());
    }
    Ok(())
}
pub fn clipboard_image() -> Result<CaptureFrame, String> {
    let data = query(
        "/usr/bin/wl-paste",
        &["--no-newline", "--type", "image/png"],
        128_000_000,
    )
    .ok_or("剪贴板中没有 PNG 图片")?;
    png(&data)
}
pub fn clipboard_text() -> Option<String> {
    String::from_utf8(query(
        "/usr/bin/wl-paste",
        &["--no-newline", "--type", "text"],
        1_000_000,
    )?)
    .ok()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sway_clients_use_the_captured_outputs_offset_and_scale() {
        let tree=br#"{"nodes":[{"name":"DP-2","type":"output","rect":{"x":-800,"y":32,"width":800,"height":600},"nodes":[
          {"pid":44,"visible":false}, {"pid":22,"visible":true,"rect":{"x":-750,"y":42,"width":500,"height":400},"window_rect":{"x":2,"y":22,"width":496,"height":376}}]}]}"#;
        let f = CaptureFrame {
            width: 1600,
            height: 1200,
            rgba: Vec::new(),
        };
        let clients = layout(tree, "DP-2", &f);
        assert_eq!(clients.len(), 1);
        assert_eq!(clients[0].rect, [104, 64, 992, 752]);
        assert!(layout(tree, "DP-3", &f).is_empty());
    }
    #[test]
    fn selects_only_active_focused_output() {
        let list=br#"[{"name":"DP-1","focused":true,"active":false},{"name":"DP-2","scale":1.25,"active":true,"focused":true}]"#;
        assert_eq!(focused(list), Some(("DP-2".to_owned(), "1.25".to_owned())));
        assert_eq!(focused(b"[]"), None);
        assert!(png(b"invalid").is_err());
    }
}
