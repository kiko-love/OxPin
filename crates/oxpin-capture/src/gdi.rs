//! 主屏单帧捕获。DIB 为顶向下的 BGRA，预览不经过整屏 RGBA 往返转换。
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
        // SAFETY: GdiFlush 后才能读 DIB。复制完成前 Resources 保持位图存活。
        unsafe {
            let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            if w <= 0 || h <= 0 {
                return Err(CaptureError::Gdi("主屏尺寸无效".into()));
            }
            let mut res = Resources {
                screen: GetDC(None),
                ..Default::default()
            };
            if res.screen.is_invalid() {
                return Err(CaptureError::Gdi("GetDC 失败".into()));
            }
            res.memory = CreateCompatibleDC(Some(res.screen));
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
            res.bitmap =
                CreateDIBSection(Some(res.screen), &info, DIB_RGB_COLORS, &mut data, None, 0)
                    .map_err(|e| CaptureError::Gdi(format!("CreateDIBSection: {e}")))?;
            res.previous = SelectObject(res.memory, res.bitmap.into());
            if res.previous.is_invalid() || data.is_null() {
                return Err(CaptureError::Gdi("无法选入屏幕位图".into()));
            }
            BitBlt(res.memory, 0, 0, w, h, Some(res.screen), 0, 0, SRCCOPY)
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
}
