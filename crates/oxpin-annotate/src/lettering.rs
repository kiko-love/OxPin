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
    font_mask(label, size, 600, false)
}
fn font_mask(label: &str, size: i32, weight: i32, require_fit: bool) -> Option<Mask> {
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
            weight,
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
        if require_fit && (rect.right > 8190 || rect.bottom > 2046) {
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
/// Paint a translated line into the source box only. Keep the original
/// untouched when the text would be unreadable, so the UI can show it beside it.
pub fn replace_line(pixels: &mut [u8], w: u32, rect: [u32; 4], label: &str) -> bool {
    let [x, y, width, height] = rect;
    if w == 0
        || width < 5
        || height < 6
        || x.saturating_add(width) > w
        || y.saturating_add(height) > (pixels.len() / 4 / w as usize) as u32
        || label.trim().is_empty()
        || label.chars().count() > 1024
    {
        return false;
    }
    let mut channels = [
        Vec::with_capacity(32),
        Vec::with_capacity(32),
        Vec::with_capacity(32),
    ];
    for i in 0..16 {
        let dx = i * (width - 1) / 15;
        for yy in [y, y + height - 1] {
            let off = ((yy * w + x + dx) * 4) as usize;
            for j in 0..3 {
                channels[j].push(pixels[off + j]);
            }
        }
    }
    let bg = channels.map(|mut c| *c.select_nth_unstable(16).1);
    let mut ink = if bg.iter().map(|n| *n as u32).sum::<u32>() > 380 {
        [22, 25, 29]
    } else {
        [245, 245, 245]
    };
    let mut best = 80;
    for j in y..y + height {
        for i in x..x + width {
            let off = ((j * w + i) * 4) as usize;
            let rgb = [pixels[off], pixels[off + 1], pixels[off + 2]];
            let distance = (0..3).map(|k| rgb[k].abs_diff(bg[k]) as u32).sum::<u32>();
            if distance > best {
                best = distance;
                ink = rgb;
            }
        }
    }
    // Match the original ink height, without counting the font's leading.
    // Downsample a larger mask with area averages for readable small CJK type.
    let Some(m) = font_mask(
        &label.replace(['\r', '\n'], " "),
        (height.clamp(8, 42) * 3) as i32,
        if height >= 27 { 600 } else { 400 },
        true,
    ) else {
        return false;
    };
    let Some(first) = m.alpha.iter().position(|&a| a != 0) else {
        return false;
    };
    let Some(last) = m.alpha.iter().rposition(|&a| a != 0) else {
        return false;
    };
    let start = first as u32 / m.width;
    let ink_height = last as u32 / m.width + 1 - start;
    let scale = (width.saturating_sub(2) as f32 / m.width as f32)
        .min(height.saturating_sub(4).max(8) as f32 / ink_height as f32)
        .min(1.);
    let ww = (m.width as f32 * scale).round() as u32;
    let hh = (ink_height as f32 * scale).round() as u32;
    if hh < 8 || hh > height || ww == 0 || ww > width {
        return false;
    }
    let top = (height - hh) / 2;
    for j in 0..height {
        for i in 0..width {
            let off = (((y + j) * w + x + i) * 4) as usize;
            let a = if (1..=ww).contains(&i) && (top..top + hh).contains(&j) {
                let y0 = start + (j - top) * ink_height / hh;
                let y1 = start + (j - top + 1) * ink_height / hh;
                let x0 = (i - 1) * m.width / ww;
                let x1 = i * m.width / ww;
                let mut coverage = 0;
                for row in y0..y1 {
                    for col in x0..x1 {
                        coverage += u32::from(m.alpha[(row * m.width + col) as usize]);
                    }
                }
                let count = (x1 - x0) * (y1 - y0);
                (coverage + count / 2) / count
            } else {
                0
            };
            for k in 0..3 {
                pixels[off + k] =
                    ((u32::from(bg[k]) * (255 - a) + u32::from(ink[k]) * a + 127) / 255) as u8;
            }
            pixels[off + 3] = 255;
        }
    }
    true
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
