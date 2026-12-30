//! Windows font fallback (including CJK). Render only the label's coverage mask.
use windows::Win32::{
    Foundation::{COLORREF, RECT},
    Graphics::Gdi::*,
};
use windows::core::w;

#[derive(Default)]
struct MaskDc {
    dc: HDC,
    font: HFONT,
    bitmap: HBITMAP,
}
impl Drop for MaskDc {
    fn drop(&mut self) {
        // SAFETY: release the owning memory DC before its selected objects.
        unsafe {
            if !self.dc.is_invalid() {
                let _ = DeleteDC(self.dc);
            }
            if !self.bitmap.is_invalid() {
                let _ = DeleteObject(self.bitmap.into());
            }
            if !self.font.is_invalid() {
                let _ = DeleteObject(self.font.into());
            }
        }
    }
}
struct Mask {
    width: u32,
    height: u32,
    alpha: Vec<u8>,
}
fn mask(label: &str, size: i32) -> Option<Mask> {
    let mut text: Vec<u16> = label
        .chars()
        .take(4096)
        .collect::<String>()
        .encode_utf16()
        .collect();
    if text.is_empty() {
        return None;
    }
    let mut g = MaskDc::default();
    // SAFETY: all handles are owned by this scoped DC. The DIB lives until the
    // mask has been copied, and is read only after flushing GDI's command queue.
    unsafe {
        g.dc = CreateCompatibleDC(None);
        if g.dc.is_invalid() {
            return None;
        }
        g.font = CreateFontW(
            -size.clamp(10, 128),
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            w!("Microsoft YaHei UI"),
        );
        if g.font.is_invalid() || SelectObject(g.dc, g.font.into()).is_invalid() {
            return None;
        }
        let mut rect = RECT::default();
        if DrawTextW(g.dc, &mut text, &mut rect, DT_CALCRECT | DT_NOPREFIX) == 0 {
            return None;
        }
        let width = (rect.right + 2).clamp(1, 8192);
        let height = (rect.bottom + 2).clamp(1, 2048);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut ptr = std::ptr::null_mut();
        g.bitmap = CreateDIBSection(Some(g.dc), &info, DIB_RGB_COLORS, &mut ptr, None, 0).ok()?;
        if ptr.is_null() || SelectObject(g.dc, g.bitmap.into()).is_invalid() {
            return None;
        }
        let len = (width * height) as usize;
        std::ptr::write_bytes(ptr.cast::<u8>(), 0, len * 4);
        SetBkMode(g.dc, TRANSPARENT);
        SetTextColor(g.dc, COLORREF(0xffffff));
        rect.right = width;
        rect.bottom = height;
        if DrawTextW(g.dc, &mut text, &mut rect, DT_NOPREFIX) == 0 || !GdiFlush().as_bool() {
            return None;
        }
        let alpha = std::slice::from_raw_parts(ptr.cast::<u8>(), len * 4)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[1])
            .collect();
        Some(Mask {
            width: width as u32,
            height: height as u32,
            alpha,
        })
    }
}
pub(crate) fn print(
    dst: &mut [u8],
    width: u32,
    at: [i32; 2],
    label: &str,
    size: i32,
    color: [u8; 4],
    center: bool,
) {
    let Some(m) = mask(label, size) else { return };
    let [mut x, mut y] = at;
    if center {
        x -= m.width as i32 / 2;
        y -= m.height as i32 / 2;
    }
    for (i, &a) in m.alpha.iter().enumerate() {
        let xx = x + (i % m.width as usize) as i32;
        let yy = y + (i / m.width as usize) as i32;
        if a == 0 || xx < 0 || xx >= width as i32 || yy < 0 {
            continue;
        }
        let start = (yy as usize * width as usize + xx as usize) * 4;
        if let Some(p) = dst.get_mut(start..start + 4) {
            let alpha = a as u32 * color[3] as u32 / 255;
            for j in 0..3 {
                p[j] = ((p[j] as u32 * (255 - alpha) + color[j] as u32 * alpha + 127) / 255) as u8;
            }
            p[3] = 255;
        }
    }
}
/// Render clipboard text into a compact, opaque reference card.
pub fn text_frame(label: &str) -> Option<(u32, u32, Vec<u8>)> {
    let m = mask(label, 20)?;
    let (w, h) = (m.width + 40, m.height + 36);
    let mut pixels = [248, 250, 253, 255].repeat((w * h) as usize);
    for (i, &a) in m.alpha.iter().enumerate() {
        let offset = ((18 + i / m.width as usize) * w as usize + 20 + i % m.width as usize) * 4;
        for (j, c) in [28u8, 37, 52].into_iter().enumerate() {
            pixels[offset + j] =
                ((pixels[offset + j] as u32 * (255 - a as u32) + c as u32 * a as u32) / 255) as u8;
        }
    }
    Some((w, h, pixels))
}
