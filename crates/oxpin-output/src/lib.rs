//! Offline processing of cropped pixels. No desktop or network access.
mod codec;
pub mod privacy;
pub mod sheet;
mod stitch;
pub use codec::{Format, decode, encode};
use oxpin_capture::CaptureFrame;
use std::sync::Arc;
pub use stitch::{Change, Scroll};

const MAX_BYTES: usize = 224 * 1024 * 1024;
const LIMIT: &str = "图像已达到内存上限，请先导出这一段";

#[derive(Clone)]
struct Strip {
    start: usize,
    pixels: Arc<[u8]>,
}

/// Immutable strips in the direction of travel. A snapshot for undo or export
/// shares sealed strips. Only the tail changes when the user scrolls back.
#[derive(Clone)]
pub struct Document {
    strips: Vec<Strip>,
    cross: usize,
    length: usize,
    horizontal: bool,
}

fn checked(frame: &CaptureFrame) -> Result<(), String> {
    let n = u64::from(frame.width) * u64::from(frame.height);
    if n == 0 || n > MAX_BYTES as u64 / 4 || n * 4 != frame.rgba.len() as u64 {
        Err(LIMIT.into())
    } else {
        Ok(())
    }
}

impl Document {
    pub fn new(frame: CaptureFrame) -> Result<Self, String> {
        checked(&frame)?;
        Ok(Self {
            cross: frame.width as usize,
            length: frame.height as usize,
            horizontal: false,
            strips: vec![Strip {
                start: 0,
                pixels: frame.rgba.into(),
            }],
        })
    }
    pub fn size(&self) -> (u32, u32) {
        let (w, h) = (self.cross as u32, self.length as u32);
        if self.horizontal { (h, w) } else { (w, h) }
    }
    fn strip_line(&self, line: usize) -> &[u8] {
        let strip = &self.strips[self.strips.partition_point(|s| s.start <= line) - 1];
        let i = (line - strip.start) * self.cross * 4;
        &strip.pixels[i..i + self.cross * 4]
    }
    fn row<'a>(&'a self, y: usize, scratch: &'a mut Vec<u8>) -> &'a [u8] {
        if !self.horizontal {
            return self.strip_line(y);
        }
        scratch.clear();
        for strip in &self.strips {
            for col in strip.pixels.chunks_exact(self.cross * 4) {
                scratch.extend_from_slice(&col[y * 4..y * 4 + 4]);
            }
        }
        scratch
    }
    /// One bounded nearest-pixel preview, independent of the original dimensions.
    pub fn preview(&self, max: u32) -> CaptureFrame {
        let (w, h) = self.size();
        let step = w.max(h).div_ceil(max.max(1));
        let (width, height) = (w.div_ceil(step), h.div_ceil(step));
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in (0..h).step_by(step as usize) {
            for x in (0..w).step_by(step as usize) {
                let (i, j) = if self.horizontal { (x, y) } else { (y, x) };
                let offset = j as usize * 4;
                rgba.extend_from_slice(&self.strip_line(i as usize)[offset..offset + 4]);
            }
        }
        CaptureFrame {
            width,
            height,
            rgba,
        }
    }
    pub fn flatten(&self) -> Result<CaptureFrame, String> {
        let (width, height) = self.size();
        let len = width as usize * height as usize * 4;
        if len > 96 * 1024 * 1024 {
            return Err("大图请直接保存为 PNG 或 PDF".into());
        }
        let mut rgba = Vec::with_capacity(len);
        let mut scratch = vec![];
        for y in 0..height {
            rgba.extend_from_slice(self.row(y as usize, &mut scratch))
        }
        Ok(CaptureFrame {
            width,
            height,
            rgba,
        })
    }
}
