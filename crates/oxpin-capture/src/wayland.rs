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
fn focused(outputs: &[u8]) -> Option<String> {
    let list: serde_json::Value = serde_json::from_slice(outputs).ok()?;
    let current = list
        .as_array()?
        .iter()
        .find(|v| v["focused"] == true && v["active"] == true)?;
    current["name"].as_str().map(str::to_owned)
}
fn desktop() -> Result<CaptureFrame, String> {
    if std::env::var_os("SWAYSOCK").is_some() {
        // Sway focuses the output that receives the launch shortcut. Capture
        // that output alone at native resolution, even on a mixed-scale desk.
        if let Some(output) = query("/usr/bin/swaymsg", &["-r", "-t", "get_outputs"], 1_000_000)
            .and_then(|data| focused(&data))
            && let Some(data) = query(
                "/usr/bin/grim",
                &["-l", "0", "-o", &output, "-"],
                400_000_000,
            )
        {
            return png(&data);
        }
    }
    let file = oxpin_native::portal_screenshot()
        .ok_or("未获得截图。请检查系统截图授权及桌面门户服务，或重新尝试。")?;
    let mut buf = Vec::new();
    std::fs::File::open(file)
        .and_then(|f| f.take(400_000_001).read_to_end(&mut buf))
        .map_err(|_| "无法读取桌面门户返回的图片")?;
    if buf.len() > 400_000_000 {
        return Err("桌面图片超过支持尺寸".into());
    }
    png(&buf)
}

pub(crate) fn capture(region: Option<Screen>) -> Result<(BgraFrame, Screen), CaptureError> {
    let mut f = desktop().map_err(CaptureError::Desktop)?;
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
    let mut child = Command::new("/usr/bin/wl-copy")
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
    fn selects_only_active_focused_output() {
        let list=br#"[{"name":"DP-1","focused":true,"active":false},{"name":"DP-2","active":true,"focused":true}]"#;
        assert_eq!(focused(list).as_deref(), Some("DP-2"));
        assert_eq!(focused(b"[]"), None);
        assert!(png(b"invalid").is_err());
    }
}
