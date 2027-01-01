//! Narrow interface to the native window server, OCR and credential store.
//! A GPUI window handle is borrowed on the main thread for a single synchronous call.
#![cfg(unix)]
use std::ffi::{CStr, CString, c_char, c_void};
use zeroize::Zeroizing;

#[cfg(target_os = "linux")]
pub mod compositor;
#[cfg(target_os = "linux")]
mod reader;
#[cfg(target_os = "linux")]
pub use reader::TableSession;

type Word = unsafe extern "C" fn(*mut c_void, *const c_char, i32, i32, i32, i32);
unsafe extern "C" {
    #[cfg(target_os = "macos")]
    fn ox_handle(view: *mut c_void) -> isize;
    #[cfg(target_os = "linux")]
    fn ox_portal_path(path: *mut c_char, capacity: i32) -> i32;
    fn ox_start();
    fn ox_begin_capture();
    #[cfg(target_os = "macos")]
    fn ox_density() -> f32;
    #[cfg(target_os = "macos")]
    fn ox_peer(owner: isize, surface: isize, rect: *const i32);
    fn ox_monitors(rects: *mut i32, capacity: i32) -> i32;
    fn ox_controls(x: i32, y: i32, window: isize, rects: *mut i32, capacity: i32) -> i32;
    fn ox_display(bounds: *mut i32) -> bool;
    fn ox_capture(x: i32, y: i32, w: i32, h: i32, pixels: *mut u8) -> bool;
    fn ox_cursor(point: *mut i32) -> bool;
    fn ox_epoch() -> u32;
    fn ox_target(x: i32, y: i32, bounds: *mut i32) -> isize;
    fn ox_advance(id: isize, x: i32, y: i32, horizontal: bool) -> bool;
    fn ox_bounds(id: isize, r: *mut i32) -> bool;
    fn ox_show(id: isize, visible: bool);
    fn ox_place(id: isize, r: *const i32, overlay: bool);
    fn ox_style(id: isize, alpha: u8, pass: bool);
    fn ox_mask(
        text: *const c_char,
        size: i32,
        weight: i32,
        out: *mut *mut u8,
        w: *mut i32,
        h: *mut i32,
    ) -> bool;
    fn ox_ocr(
        rgba: *const u8,
        width: i32,
        height: i32,
        table: bool,
        word: Word,
        ctx: *mut c_void,
    ) -> bool;
    fn ox_secret(id: *const c_char, value: *const c_char, out: *mut u8, capacity: i32) -> i32;
    fn ox_foreground(name: *mut c_char, capacity: i32) -> bool;
    fn free(data: *mut c_void);
}

/// # Safety
/// The view must be borrowed from a live GPUI window on the AppKit thread.
#[cfg(target_os = "macos")]
pub unsafe fn window_id(view: *mut c_void) -> isize {
    unsafe { ox_handle(view) }
}
pub fn start() {
    unsafe { ox_start() }
}
pub fn begin_capture() {
    // Choose the active display once, before sampling the cursor or starting hit testing.
    unsafe { ox_begin_capture() }
}

pub fn monitors() -> Vec<[i32; 4]> {
    let mut out = [[0; 4]; 32];
    // Native adapters write at most capacity four-integer rectangles and retain no pointers.
    let n = unsafe { ox_monitors(out.as_mut_ptr().cast(), out.len() as i32) };
    out[..n.clamp(0, 32) as usize].to_vec()
}

pub fn controls([x, y]: [i32; 2], window: isize) -> Vec<[i32; 4]> {
    let mut out = [[0; 4]; 20];
    // Accessibility calls run exclusively on the picker worker. No text is requested.
    let n = unsafe { ox_controls(x, y, window, out.as_mut_ptr().cast(), out.len() as i32) };
    out[..n.clamp(0, 20) as usize].to_vec()
}

#[cfg(target_os = "macos")]
pub fn mirror_overlay(owner: isize, surface: isize, rect: [i32; 4]) {
    // SAFETY: called on the AppKit thread, which copies the rectangle before return.
    unsafe { ox_peer(owner, surface, rect.as_ptr()) }
}
#[cfg(target_os = "macos")]
pub fn capture_density() -> f32 {
    // SAFETY: atomic scalar from the frozen capture grid. No AppKit calls.
    unsafe { ox_density() }
}
pub fn display() -> Option<[i32; 4]> {
    let mut rect = [0; 4];
    unsafe { ox_display(rect.as_mut_ptr()) }.then_some(rect)
}
pub fn cursor() -> Option<[i32; 2]> {
    let mut point = [0; 2];
    unsafe { ox_cursor(point.as_mut_ptr()) }.then_some(point)
}
pub fn epoch() -> u32 {
    unsafe { ox_epoch() }
}
pub fn target([x, y]: [i32; 2]) -> Option<(isize, [i32; 4])> {
    let mut r = [0; 4];
    let id = unsafe { ox_target(x, y, r.as_mut_ptr()) };
    (id != 0 && r[2] > 0 && r[3] > 0).then_some((id, r))
}
pub fn advance(id: isize, [x, y]: [i32; 2], horizontal: bool) -> bool {
    unsafe { ox_advance(id, x, y, horizontal) }
}
pub fn foreground() -> Option<String> {
    let mut buf = [0u8; 1024];
    if unsafe { ox_foreground(buf.as_mut_ptr().cast(), buf.len() as i32) } {
        Some(
            CStr::from_bytes_until_nul(&buf)
                .ok()?
                .to_string_lossy()
                .into_owned(),
        )
    } else {
        None
    }
}
pub fn bounds(id: isize) -> Option<[i32; 4]> {
    let mut r = [0; 4];
    (id != 0 && unsafe { ox_bounds(id, r.as_mut_ptr()) }).then_some(r)
}
pub fn show(id: isize, visible: bool) {
    if id != 0 {
        unsafe { ox_show(id, visible) }
    }
}
pub fn place(id: isize, rect: [i32; 4], overlay: bool) {
    if id != 0 && rect[2] > 0 && rect[3] > 0 {
        unsafe { ox_place(id, rect.as_ptr(), overlay) }
    }
}
pub fn style(id: isize, alpha: u8, pass: bool) {
    if id != 0 {
        unsafe { ox_style(id, alpha, pass) }
    }
}
fn bytes(w: i32, h: i32) -> Option<usize> {
    (w > 0 && h > 0 && w <= 16384 && h <= 16384 && w * h <= 100_000_000)
        .then(|| (w * h * 4) as usize)
}
pub fn capture([x, y, w, h]: [i32; 4]) -> Option<Vec<u8>> {
    let mut buf = vec![0; bytes(w, h)?];
    // Both backends write exactly four BGRA bytes per pixel to this caller-owned slice.
    unsafe { ox_capture(x, y, w, h, buf.as_mut_ptr()) }.then_some(buf)
}
pub fn mask(text: &str, size: i32, weight: i32) -> Option<(u32, u32, Vec<u8>)> {
    let text = CString::new(text.chars().take(4096).collect::<String>()).ok()?;
    let (mut w, mut h, mut data) = (0, 0, std::ptr::null_mut());
    if !unsafe {
        ox_mask(
            text.as_ptr(),
            size.clamp(10, 128),
            weight,
            &mut data,
            &mut w,
            &mut h,
        )
    } || data.is_null()
    {
        return None;
    }
    // The native mask is allocated with malloc, independently of Rust's allocator.
    let pixels = (w > 0 && w <= 8192 && h > 0 && h <= 2048)
        .then(|| unsafe { std::slice::from_raw_parts(data, (w * h) as usize).to_vec() });
    unsafe { free(data.cast()) };
    Some((w as u32, h as u32, pixels?))
}
pub struct LocatedText {
    pub rect: [u32; 4],
    pub text: String,
}
pub fn recognize(rgba: &[u8], w: u32, h: u32, table: bool) -> Result<Vec<LocatedText>, String> {
    if bytes(w as i32, h as i32) != Some(rgba.len()) || rgba.len() > 96_000_000 {
        return Err("请缩小识别区域至 2400 万像素内".into());
    }
    unsafe extern "C" fn add(ctx: *mut c_void, s: *const c_char, x: i32, y: i32, w: i32, h: i32) {
        // Callback is synchronous. Both arguments remain valid until this call returns.
        let rows = unsafe { &mut *ctx.cast::<Vec<LocatedText>>() };
        if rows.len() > 1024 || s.is_null() || w < 1 || h < 1 {
            return;
        }
        let text = unsafe { CStr::from_ptr(s) }.to_string_lossy();
        if !text.trim().is_empty() {
            rows.push(LocatedText {
                rect: [x.max(0) as u32, y.max(0) as u32, w as u32, h as u32],
                text: text.trim().into(),
            })
        }
    }
    let mut rows: Vec<LocatedText> = Vec::new();
    if !unsafe {
        ox_ocr(
            rgba.as_ptr(),
            w as i32,
            h as i32,
            table,
            add,
            (&mut rows as *mut Vec<_>).cast(),
        )
    } {
        return Err("本机识别引擎不可用，请检查系统语言资源".into());
    }
    if rows.len() > 1024 {
        return Err("文字块过多，请分区识别".into());
    }
    for block in &mut rows {
        let [x, y, r, b] = block.rect;
        block.rect[2] = r.min(w.saturating_sub(x));
        block.rect[3] = b.min(h.saturating_sub(y));
    }
    rows.retain(|v| v.rect[2] > 0 && v.rect[3] > 0);
    Ok(rows)
}
pub fn secret(
    id: &str,
    value: Option<&str>,
    read: bool,
) -> Result<Option<Zeroizing<String>>, String> {
    let name = CString::new(id).map_err(|_| "密钥标识无效")?;
    let mut key = Zeroizing::new(Vec::new());
    if let Some(s) = value {
        if s.is_empty() || s.len() > 4095 || s.contains('\0') {
            return Err("密钥格式无效".into());
        }
        key.extend_from_slice(s.as_bytes());
        key.push(0);
    }
    let input = if key.is_empty() {
        std::ptr::null()
    } else {
        key.as_ptr().cast()
    };
    let mut buffer = Zeroizing::new(vec![0u8; 4096]);
    let out = if read {
        buffer.as_mut_ptr()
    } else {
        std::ptr::null_mut()
    };
    let n = unsafe { ox_secret(name.as_ptr(), input, out, buffer.len() as i32) };
    match n {
        0 => Ok(None),
        1..=4095 => Ok(Some(Zeroizing::new(
            std::str::from_utf8(&buffer[..n as usize])
                .map_err(|_| "密钥编码无效")?
                .to_owned(),
        ))),
        _ => Err("系统密钥环不可用，请解锁后重试".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_recognition_reads_rendered_words() {
        let (width, height, pixels) = mask("Flight 285", 42, 500).expect("native text rendering");
        let (w, h) = (width + 64, height + 24);
        let mut frame = vec![255u8; (w * h * 4) as usize];
        for (index, &alpha) in pixels.iter().enumerate() {
            let (x, y) = (index as u32 % width + 32, index as u32 / width + 12);
            let i = ((y * w + x) * 4) as usize;
            frame[i..i + 3].fill(255 - alpha);
        }
        let words = recognize(&frame, w, h, false).expect("native OCR engine");
        assert!(words.iter().any(|word| word.text.contains("285")));
        assert!(
            words
                .iter()
                .all(|word| word.rect[0] + word.rect[2] <= w && word.rect[1] + word.rect[3] <= h)
        );
    }
    #[test]
    fn rejects_bad_pixel_sizes_before_native_calls() {
        assert!(recognize(&[0; 4], 10, 12, false).is_err());
        assert!(capture([0, 0, i32::MAX, i32::MAX]).is_none());
    }
}
#[cfg(target_os = "linux")]
pub fn portal_screenshot() -> Result<Option<std::path::PathBuf>, &'static str> {
    use std::os::unix::ffi::OsStrExt;
    let mut path = [0u8; 4096];
    // The blocking portal request runs on the capture worker, never the UI.
    // SAFETY: the native call writes at most capacity bytes and copies the
    // result before its private event loop exits. No pointer is retained.
    match unsafe { ox_portal_path(path.as_mut_ptr().cast(), path.len() as i32) } {
        0 => return Ok(None),
        1 => {}
        _ => return Err("系统未返回截图，请检查桌面门户或重新选择屏幕"),
    }
    let invalid = "无法读取系统返回的截图文件";
    let path = std::ffi::OsStr::from_bytes(
        CStr::from_bytes_until_nul(&path)
            .map_err(|_| invalid)?
            .to_bytes(),
    );
    let path = std::path::Path::new(path);
    if !path.is_absolute() || !path.is_file() {
        return Err(invalid);
    }
    Ok(Some(path.to_path_buf()))
}
