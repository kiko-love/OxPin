//! 桌面捕获及像素裁剪。GDI 提供 BGRA 预览和 RGBA 导出。

mod desktop;
#[cfg(unix)]
mod desktop_backend;
#[cfg(windows)]
mod gdi;
pub use desktop::Screen;
#[cfg(unix)]
pub use desktop_backend::{capture_desktop, capture_region};
#[cfg(windows)]
pub use gdi::{capture_desktop, capture_region};

use thiserror::Error;

#[cfg(windows)]
pub use gdi::GdiBackend;

#[derive(Debug, Error)]
pub enum CaptureError {
    #[error("已取消截图")]
    Cancelled,
    #[error("GDI 调用失败: {0}")]
    Gdi(String),
    #[error("{0}")]
    Desktop(String),
}

/// 一帧 RGBA8（自上而下、非预乘）屏幕图像，坐标为物理像素。
#[derive(Debug, Clone)]
pub struct CaptureFrame {
    pub width: u32,
    pub height: u32,
    /// 长度恒为 `width * height * 4`。
    pub rgba: Vec<u8>,
}

/// GPUI 和 Win32 共用的顶向下、不透明 BGRA8 格式。
pub struct BgraFrame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl CaptureFrame {
    /// 按物理像素裁剪；越界或空区域返回 `None`。
    pub fn crop(&self, x: i32, y: i32, w: u32, h: u32) -> Option<CaptureFrame> {
        Self::crop_bytes(&self.rgba, (self.width, self.height), x, y, w, h)
    }

    /// 只为最终选区转换颜色通道，全屏预览直接用 GDI 的 BGRA。
    pub fn crop_bgra(
        bytes: &[u8],
        size: (u32, u32),
        x: i32,
        y: i32,
        w: u32,
        h: u32,
    ) -> Option<Self> {
        Self::copy_region(bytes, size, x, y, w, h, true)
    }

    fn crop_bytes(
        bytes: &[u8],
        (width, height): (u32, u32),
        x: i32,
        y: i32,
        w: u32,
        h: u32,
    ) -> Option<Self> {
        Self::copy_region(bytes, (width, height), x, y, w, h, false)
    }
    fn copy_region(
        bytes: &[u8],
        (width, height): (u32, u32),
        x: i32,
        y: i32,
        w: u32,
        h: u32,
        bgra: bool,
    ) -> Option<Self> {
        if w == 0 || h == 0 || x < 0 || y < 0 {
            return None;
        }
        let (x, y) = (x as u32, y as u32);
        if x.checked_add(w)? > width
            || y.checked_add(h)? > height
            || (width as usize)
                .checked_mul(height as usize)?
                .checked_mul(4)?
                != bytes.len()
        {
            return None;
        }
        let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
        let stride = width as usize * 4;
        for row in y..y + h {
            let start = row as usize * stride + x as usize * 4;
            let line = &bytes[start..start + w as usize * 4];
            if bgra {
                rgba.extend(
                    line.as_chunks::<4>()
                        .0
                        .iter()
                        .flat_map(|&[b, g, r, a]| [r, g, b, a]),
                );
            } else {
                rgba.extend_from_slice(line);
            }
        }
        Some(CaptureFrame {
            width: w,
            height: h,
            rgba,
        })
    }
}

/// 捕获后端契约。实现须输出物理像素、自上而下、非预乘 RGBA8。
pub trait CaptureBackend: Send + Sync {
    /// 捕获主显示器当前合成画面。
    fn capture_primary_monitor(&self) -> Result<CaptureFrame, CaptureError>;

    fn capture_preview(&self) -> Result<BgraFrame, CaptureError> {
        let CaptureFrame {
            width,
            height,
            mut rgba,
        } = self.capture_primary_monitor()?;
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        Ok(BgraFrame {
            width,
            height,
            pixels: rgba,
        })
    }
}

/// 使用 GDI 捕获主显示器。
pub fn best_backend() -> Box<dyn CaptureBackend> {
    #[cfg(windows)]
    {
        Box::new(GdiBackend)
    }
    #[cfg(unix)]
    {
        Box::new(desktop_backend::DesktopBackend)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_crop_restores_rgba() {
        let crop =
            CaptureFrame::crop_bgra(&[1, 2, 3, 255, 0, 12, 255, 255], (2, 1), 1, 0, 1, 1).unwrap();
        assert_eq!(crop.rgba, [255, 12, 0, 255]);
        assert!(CaptureFrame::crop_bgra(&[0; 3], (1, 1), 0, 0, 1, 1).is_none());
    }

    fn sample_frame() -> CaptureFrame {
        // 4x2 红/蓝两行像素
        let mut rgba = vec![0u8; 4 * 2 * 4];
        for x in 0..4u32 {
            let px = (x as usize) * 4;
            rgba[px] = 255; // 第一行红
            let px2 = (4 + x as usize) * 4;
            rgba[px2 + 2] = 255; // 第二行蓝
        }
        CaptureFrame {
            width: 4,
            height: 2,
            rgba,
        }
    }

    #[test]
    fn crop_inside_bounds() {
        let frame = sample_frame();
        let crop = frame.crop(0, 0, 4, 1).unwrap();
        assert_eq!(crop.width, 4);
        assert_eq!(crop.height, 1);
        assert_eq!(crop.rgba.len(), 16);
        assert_eq!(crop.rgba[0], 255, "第一行应为红");
    }

    #[test]
    fn crop_sub_region_preserves_row_stride() {
        let frame = sample_frame();
        let crop = frame.crop(2, 1, 2, 1).unwrap();
        assert_eq!(crop.rgba[2], 255, "第二行右半应为蓝");
        assert_eq!(crop.rgba[0], 0);
    }

    #[test]
    fn crop_rejects_out_of_bounds_and_empty() {
        let frame = sample_frame();
        assert!(frame.crop(3, 0, 4, 1).is_none());
        assert!(frame.crop(0, 0, 0, 1).is_none());
        assert!(frame.crop(-1, 0, 2, 1).is_none());
        assert!(frame.crop(0, 2, 4, 1).is_none());
    }

    #[test]
    #[ignore = "需要活动主屏，单独运行性能测试"]
    fn preview_timings() {
        let backend = best_backend();
        let mut times = Vec::with_capacity(30);
        for i in 0..33 {
            let clock = std::time::Instant::now();
            let frame = backend.capture_preview().unwrap();
            let elapsed = clock.elapsed().as_micros();
            if i >= 3 {
                times.push(elapsed);
            } else if i == 0 {
                eprintln!("{}x{} cold={}us", frame.width, frame.height, elapsed);
            }
            assert_eq!(
                frame.pixels.len(),
                frame.width as usize * frame.height as usize * 4
            );
            assert_eq!(frame.pixels[3], 255);
            drop(frame);
            std::thread::sleep(std::time::Duration::from_millis(85));
        }
        times.sort_unstable();
        eprintln!(
            "captures={} median={}us p95={}us max={}us",
            times.len(),
            (times[14] + times[15]) / 2,
            times[28],
            times[29]
        );
    }

    #[test]
    #[ignore = "会读取真实主屏，需在有图形会话的 Windows 上单独运行"]
    fn gdi_backend_captures_display() {
        let frame = best_backend().capture_primary_monitor().unwrap();
        assert!(frame.width > 0 && frame.height > 0);
        assert_eq!(frame.rgba.len(), (frame.width * frame.height * 4) as usize);
    }
}

// No desktop or clipboard access. Timed section includes allocation, BGRA conversion and drop.
#[test]
#[ignore = "使用 release 执行内存裁剪基准"]
fn synthetic_crop_timings() {
    use std::{hint::black_box, time::Instant};
    let frame = [47u8, 71, 203, 255].repeat(3840 * 2160);
    for (w, h) in [(640, 360), (1920, 1080), (3840, 2160)] {
        let mut samples = Vec::new();
        for n in 0..65 {
            let t = Instant::now();
            let crop = CaptureFrame::crop_bgra(
                black_box(&frame),
                (3840, 2160),
                3840 - w,
                2160 - h,
                w as u32,
                h as u32,
            )
            .unwrap();
            assert_eq!(crop.rgba[..4], [203, 71, 47, 255]);
            drop(black_box(crop));
            if n >= 5 {
                samples.push(t.elapsed().as_micros());
            }
        }
        samples.sort_unstable();
        eprintln!(
            "crop={w}x{h} n=60 median={}us p95={}us max={}us",
            (samples[29] + samples[30]) / 2,
            samples[56],
            samples[59]
        );
    }
}
#[cfg(target_os = "linux")]
pub mod wayland;

#[cfg(target_os = "macos")]
pub use oxpin_native::capture_density;

pub fn is_wayland() -> bool {
    #[cfg(target_os = "linux")]
    {
        static WAYLAND: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *WAYLAND.get_or_init(|| {
            std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
                || std::env::var_os("XDG_SESSION_TYPE").is_some_and(|v| v == "wayland")
        })
    }
    #[cfg(not(target_os = "linux"))]
    false
}
