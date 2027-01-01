use super::*;

pub fn capture_desktop() -> Result<(BgraFrame, Screen), CaptureError> {
    #[cfg(target_os = "linux")]
    if crate::is_wayland() {
        return crate::wayland::capture(None);
    }
    let desktop = Screen::bounds();
    Ok((capture_region(desktop)?, desktop))
}

pub fn capture_region(area: Screen) -> Result<BgraFrame, CaptureError> {
    #[cfg(target_os = "linux")]
    if crate::is_wayland() {
        return crate::wayland::capture(Some(area)).map(|(frame, _)| frame);
    }
    let Screen { x, y, w, h } = area;
    let pixels = oxpin_native::capture([x, y, w, h]).ok_or_else(|| {
        CaptureError::Desktop(
            if cfg!(target_os = "macos") {
                "无法读取指针所在屏幕。请在系统设置的隐私与安全性中授权屏幕录制后重启 OxPin。"
            } else {
                "无法读取 X11 桌面，请检查会话和显示器设置。"
            }
            .into(),
        )
    })?;
    Ok(BgraFrame {
        width: w as u32,
        height: h as u32,
        pixels,
    })
}
pub struct DesktopBackend;
impl CaptureBackend for DesktopBackend {
    fn capture_primary_monitor(&self) -> Result<CaptureFrame, CaptureError> {
        let mut image = self.capture_preview()?;
        for px in image.pixels.chunks_exact_mut(4) {
            px.swap(0, 2)
        }
        Ok(CaptureFrame {
            width: image.width,
            height: image.height,
            rgba: image.pixels,
        })
    }
    fn capture_preview(&self) -> Result<BgraFrame, CaptureError> {
        capture_desktop().map(|x| x.0)
    }
}
