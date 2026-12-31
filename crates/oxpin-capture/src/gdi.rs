//! 桌面单帧捕获。DIB 为顶向下的 BGRA，预览不经过整屏 RGBA 往返转换。
use crate::{BgraFrame, CaptureBackend, CaptureError, CaptureFrame};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, HBITMAP, HDC, HGDIOBJ, ReleaseDC,
    SRCCOPY, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

pub struct GdiBackend;

#[derive(Default)]
struct Resources {
    screen: HDC,
    memory: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
}

impl Drop for Resources {
    fn drop(&mut self) {
        // SAFETY: 资源均来自当前线程，退出各错误分支时只释放已经获取的句柄。
        unsafe {
            if !self.previous.is_invalid() {
                SelectObject(self.memory, self.previous);
            }
            if !self.bitmap.is_invalid() {
                let _ = DeleteObject(self.bitmap.into());
            }
            if !self.memory.is_invalid() {
                let _ = DeleteDC(self.memory);
            }
            if !self.screen.is_invalid() {
                ReleaseDC(None, self.screen);
            }
        }
    }
}

impl CaptureBackend for GdiBackend {
    fn capture_primary_monitor(&self) -> Result<CaptureFrame, CaptureError> {
        let BgraFrame {
            width,
            height,
            mut pixels,
        } = self.capture_preview()?;
        for p in pixels.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        Ok(CaptureFrame {
            width,
            height,
            rgba: pixels,
        })
    }

    fn capture_preview(&self) -> Result<BgraFrame, CaptureError> {
        // SAFETY: querying the primary monitor does not retain handles.
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        capture_region(crate::Screen { x: 0, y: 0, w, h })
    }
}
pub fn capture_desktop() -> Result<(BgraFrame, crate::Screen), CaptureError> {
    let desktop = crate::Screen::bounds();
    let frame = capture_region(desktop)?;
    Ok((frame, desktop))
}
pub fn capture_region(area: crate::Screen) -> Result<BgraFrame, CaptureError> {
    // SAFETY: this scope owns the DC and releases it on this thread.
    let desktop = Resources {
        screen: unsafe { GetDC(None) },
        ..Default::default()
    };
    read_region(desktop.screen, area)
}
fn read_region(
    source_dc: HDC,
    crate::Screen { x, y, w, h }: crate::Screen,
) -> Result<BgraFrame, CaptureError> {
    // SAFETY: GdiFlush 后才能读 DIB。复制完成前 Resources 保持位图存活。
    unsafe {
        if w <= 0 || h <= 0 || w > 16384 || h > 16384 || i64::from(w) * i64::from(h) > 100_000_000 {
            return Err(CaptureError::Gdi("桌面尺寸无效或超出图形设备限制".into()));
        }
        let mut res = Resources::default();
        if source_dc.is_invalid() {
            return Err(CaptureError::Gdi("GetDC 失败".into()));
        }
        res.memory = CreateCompatibleDC(Some(source_dc));
        if res.memory.is_invalid() {
            return Err(CaptureError::Gdi("CreateCompatibleDC 失败".into()));
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut data = std::ptr::null_mut();
        res.bitmap = CreateDIBSection(Some(source_dc), &info, DIB_RGB_COLORS, &mut data, None, 0)
            .map_err(|e| CaptureError::Gdi(format!("CreateDIBSection: {e}")))?;
        res.previous = SelectObject(res.memory, res.bitmap.into());
        if res.previous.is_invalid() || data.is_null() {
            return Err(CaptureError::Gdi("无法选入屏幕位图".into()));
        }
        BitBlt(res.memory, 0, 0, w, h, Some(source_dc), x, y, SRCCOPY)
            .map_err(|e| CaptureError::Gdi(format!("BitBlt: {e}")))?;
        if !GdiFlush().as_bool() {
            return Err(CaptureError::Gdi("GdiFlush 失败".into()));
        }
        let source = std::slice::from_raw_parts(data.cast::<u8>(), w as usize * h as usize * 4);
        // BI_RGB 的保留字节不表示透明度。复制和设置 alpha 在同一轮完成。
        let pixels = source
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[b, g, r, _]| [b, g, r, 255])
            .collect::<Vec<_>>()
            .into_flattened();
        Ok(BgraFrame {
            width: w as u32,
            height: h as u32,
            pixels,
        })
    }
}

#[cfg(test)]
mod memory_tests {
    use super::*;
    fn pattern(w: i32, h: i32) -> Resources {
        // SAFETY: the source is a memory-only DIB with a deterministic pixel
        // pattern. No display DC or desktop pixels are acquired.
        unsafe {
            let mut src = Resources {
                memory: CreateCompatibleDC(None),
                ..Default::default()
            };
            assert!(!src.memory.is_invalid());
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut ptr = std::ptr::null_mut();
            src.bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut ptr, None, 0).unwrap();
            assert!(!ptr.is_null());
            let bytes = std::slice::from_raw_parts_mut(ptr.cast::<[u8; 4]>(), (w * h) as usize);
            for (i, p) in bytes.iter_mut().enumerate() {
                *p = [(i % w as usize) as u8, (i / w as usize) as u8, 67, 0];
            }
            src.previous = SelectObject(src.memory, src.bitmap.into());
            assert!(!src.previous.is_invalid());
            src
        }
    }
    #[test]
    fn memory_dc_crop_preserves_every_channel() {
        let source = pattern(192, 135);
        let frame = read_region(
            source.memory,
            crate::Screen {
                x: 23,
                y: 18,
                w: 147,
                h: 102,
            },
        )
        .unwrap();
        for (i, p) in frame.pixels.as_chunks::<4>().0.iter().enumerate() {
            assert_eq!(*p, [(23 + i % 147) as u8, (18 + i / 147) as u8, 67, 255]);
        }
    }
    #[test]
    #[ignore = "只测内存 DIB 到 BGRA，未读取桌面"]
    fn synthetic_gdi_timings() {
        for (w, h) in [(1920, 1080), (3840, 2160)] {
            let src = pattern(w, h);
            let mut samples = Vec::new();
            for n in 0..33 {
                let start = std::time::Instant::now();
                let frame = read_region(src.memory, crate::Screen { x: 0, y: 0, w, h }).unwrap();
                let elapsed = start.elapsed().as_micros();
                assert_eq!(frame.pixels.len(), (w * h * 4) as usize);
                if n >= 3 {
                    samples.push(elapsed);
                }
            }
            samples.sort_unstable();
            eprintln!(
                "memory-DIB {w}x{h} n=30 median={}us p95={}us max={}us",
                (samples[14] + samples[15]) / 2,
                samples[28],
                samples[29]
            );
        }
    }
}
