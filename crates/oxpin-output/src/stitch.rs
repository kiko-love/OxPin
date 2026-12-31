use super::*;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Still,
    Moved(i32),
    Uncertain,
}

pub struct Scroll {
    doc: Document,
    last: Arc<[u8]>,
    pending: Option<Arc<[u8]>>,
    undo: Option<(Document, Arc<[u8]>, i32)>,
    height: usize,
}

fn orient(frame: CaptureFrame, horizontal: bool) -> Arc<[u8]> {
    if !horizontal {
        return frame.rgba.into();
    }
    let w = frame.width as usize;
    let h = frame.height as usize;
    let mut bytes = vec![0; frame.rgba.len()];
    for (i, p) in frame.rgba.as_chunks::<4>().0.iter().enumerate() {
        let j = (i % w * h + i / w) * 4;
        bytes[j..j + 4].copy_from_slice(p);
    }
    bytes.into()
}

// Match distinctive rows instead of scoring empty white space. Ignore very
// common rows, the scrollbar gutters and fixed content at identical offsets.
fn estimate(a: &[u8], b: &[u8], stride: usize) -> Change {
    if a == b {
        return Change::Still;
    }
    let sampled = estimate_sampled(a, b, stride, 128);
    if sampled == Change::Uncertain && stride / 4 > 180 {
        return estimate_sampled(a, b, stride, stride / 4);
    }
    sampled
}
fn estimate_sampled(a: &[u8], b: &[u8], stride: usize, samples: usize) -> Change {
    let height = a.len() / stride;
    let edge = (stride / 4 / 12).clamp(2, 20);
    let signature = |row: &[u8]| {
        let middle = &row[edge * 4..stride - edge * 4];
        middle
            .as_chunks::<4>()
            .0
            .iter()
            .step_by((middle.len() / 4 / samples).max(1))
            .fold(0u64, |hash, p| {
                hash.wrapping_mul(16777619) ^ u64::from(u32::from_le_bytes([p[0], p[1], p[2], 0]))
            })
    };
    let old: Vec<_> = a.chunks_exact(stride).map(signature).collect();
    let new: Vec<_> = b.chunks_exact(stride).map(signature).collect();
    if old == new {
        return Change::Still;
    }
    let mut rows = HashMap::<u64, Vec<usize>>::new();
    for (y, &sig) in old.iter().enumerate() {
        rows.entry(sig).or_default().push(y)
    }
    let mut votes = vec![0usize; 2 * height];
    for (y, &sig) in new.iter().enumerate() {
        if sig == old[y] {
            continue;
        }
        if let Some(matches) = rows.get(&sig)
            && matches.len() <= 12
        {
            for &j in matches {
                votes[height + j - y] += 1;
            }
        }
    }
    let Some((k, &best)) = votes.iter().enumerate().max_by_key(|v| v.1) else {
        return Change::Uncertain;
    };
    let d = k as i32 - height as i32;
    let overlap = height - d.unsigned_abs() as usize;
    if best < 4
        || overlap < height / 5
        || votes
            .iter()
            .enumerate()
            .any(|(i, &v)| i != k && v * 10 >= best * 8)
    {
        return Change::Uncertain;
    }
    let left = d.max(0) as usize;
    let right = (-d).max(0) as usize;
    let mut consistent = 0;
    let mut tested = 0;
    let mut middle = 0;
    for y in 0..overlap {
        let (i, j) = (left + y, right + y);
        let matches = old[i] == new[j];
        if matches || (old[i] != new[i] && old[j] != new[j]) {
            tested += 1;
            consistent += usize::from(matches);
        }
        if y >= overlap / 3 && y < overlap * 2 / 3 && matches {
            middle += 1
        }
    }
    if consistent * 100 < tested * 88 || middle * 5 < overlap {
        Change::Uncertain
    } else {
        Change::Moved(d)
    }
}

impl Scroll {
    pub fn new(frame: CaptureFrame, horizontal: bool) -> Result<Self, String> {
        checked(&frame)?;
        let (w, h) = (frame.width as usize, frame.height as usize);
        if w.min(h) < 32 || frame.rgba.len() > 48 * 1024 * 1024 {
            return Err("请选择边长至少 32 像素、面积不超过 1200 万像素的区域".into());
        }
        let (cross, height) = if horizontal { (h, w) } else { (w, h) };
        let last = orient(frame, horizontal);
        let doc = Document {
            cross,
            length: height,
            horizontal,
            strips: vec![Strip {
                start: 0,
                pixels: last.clone(),
            }],
        };
        Ok(Self {
            doc,
            last,
            pending: None,
            undo: None,
            height,
        })
    }
    pub fn document(&self) -> &Document {
        &self.doc
    }
    pub fn push(&mut self, frame: CaptureFrame) -> Result<Change, String> {
        checked(&frame)?;
        let size = if self.doc.horizontal {
            (self.height, self.doc.cross)
        } else {
            (self.doc.cross, self.height)
        };
        if size != (frame.width as usize, frame.height as usize) {
            return Err("选区尺寸已改变，已暂停".into());
        }
        let next = orient(frame, self.doc.horizontal);
        self.pending = None;
        let event = estimate(&self.last, &next, self.doc.cross * 4);
        match event {
            Change::Moved(d) if self.doc.length as i32 + d >= self.height as i32 => {
                self.append(next, d)?
            }
            Change::Still => {}
            _ => {
                self.pending = Some(next);
                return Ok(Change::Uncertain);
            }
        }
        Ok(event)
    }
    fn append(&mut self, next: Arc<[u8]>, delta: i32) -> Result<(), String> {
        if delta.unsigned_abs() as usize >= self.height {
            return Err("接缝超出当前范围".into());
        }
        let length = (self.doc.length as i32 + delta) as usize;
        if length < self.height {
            return Err("接缝超出当前范围".into());
        }
        let stride = self.doc.cross * 4;
        if length * stride > MAX_BYTES || length > 150000 {
            return Err(LIMIT.into());
        }
        // Splice in the middle of the shared viewport. The first header and
        // newest footer survive once, including on partial reverse movements.
        let take = (self.height as i32 + delta) as usize / 2;
        let cut = length - take;
        let mut doc = self.doc.clone();
        doc.strips.retain(|s| s.start < cut);
        if let Some(tail) = doc.strips.last_mut() {
            let keep = (cut - tail.start) * stride;
            if keep < tail.pixels.len() {
                tail.pixels = Arc::from(&tail.pixels[..keep]);
            }
        }
        doc.strips.push(Strip {
            start: cut,
            pixels: Arc::from(&next[(self.height - take) * stride..]),
        });
        doc.length = length;
        self.undo = Some((
            std::mem::replace(&mut self.doc, doc),
            std::mem::replace(&mut self.last, next),
            delta,
        ));
        self.pending = None;
        Ok(())
    }
    pub fn offset(&self) -> Option<i32> {
        if self.pending.is_some() {
            Some(0)
        } else {
            self.undo.as_ref().map(|u| u.2)
        }
    }
    /// A 1:1 crop around the proposed join. Dragging never rewrites the strips.
    pub fn seam_preview(&self, delta: i32) -> Option<CaptureFrame> {
        let (previous, next) = if let Some(pending) = &self.pending {
            (&self.last, pending)
        } else {
            (&self.undo.as_ref()?.1, &self.last)
        };
        if delta.unsigned_abs() as usize >= self.height {
            return None;
        }
        let n = self.height as i32;
        let take = (n + delta) / 2;
        let axis = if self.doc.horizontal { 256 } else { 104 };
        let across = self
            .doc
            .cross
            .min(if self.doc.horizontal { 104 } else { 256 });
        let along = axis.min((n - delta.abs()) as usize);
        if along < 2 {
            return None;
        }
        let offset = (self.doc.cross - across) / 2;
        let mut pixels = Vec::with_capacity(across * along * 4);
        for i in 0..along {
            let (src, y) = if i < along / 2 {
                (previous, n - take + delta)
            } else {
                (next, n - take)
            };
            let start = ((y as usize + i - along / 2) * self.doc.cross + offset) * 4;
            pixels.extend_from_slice(src.get(start..start + across * 4)?);
        }
        let mut frame = CaptureFrame {
            width: across as u32,
            height: along as u32,
            rgba: pixels,
        };
        if self.doc.horizontal {
            let (width, height) = (frame.height, frame.width);
            frame = CaptureFrame {
                width,
                height,
                rgba: orient(frame, true).to_vec(),
            };
        }
        Some(frame)
    }
    pub fn adjust(&mut self, delta: i32) -> Result<(), String> {
        if let Some(next) = self.pending.clone() {
            return self.append(next, delta);
        }
        let Some((before, last, _)) = self.undo.as_ref() else {
            return Err("滚动后可微调最近接缝".into());
        };
        let (doc, old) = (before.clone(), last.clone());
        let restore = (
            std::mem::replace(&mut self.doc, doc),
            std::mem::replace(&mut self.last, old),
        );
        if let Err(e) = self.append(restore.1.clone(), delta) {
            (self.doc, self.last) = restore;
            return Err(e);
        }
        Ok(())
    }
    pub fn undo(&mut self) {
        self.pending = None;
        if let Some((before, last, _)) = self.undo.take() {
            self.doc = before;
            self.last = last;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(seed: u32, offset: u32, height: u32, horizontal: bool) -> CaptureFrame {
        let mut rgba = Vec::new();
        for y in 0..height {
            let row = if y < 9 {
                0
            } else if y >= height - 7 {
                1
            } else {
                y + offset + 7
            };
            for x in 0..96u32 {
                let v = (row * 917 + x * 317 + seed * 1337).wrapping_mul(31771839);
                rgba.extend_from_slice(&[v as u8, (v >> 8) as u8, (v >> 16) as u8, 255]);
            }
        }
        let mut f = CaptureFrame {
            width: 96,
            height,
            rgba,
        };
        if horizontal {
            f.rgba = orient(f.clone(), true).to_vec();
            std::mem::swap(&mut f.width, &mut f.height)
        }
        f
    }
    #[test]
    fn reference_scrolls_with_sticky_edges_reverse_and_undo() {
        for i in 0..120 {
            let h = i % 2 == 0;
            let mut s = Scroll::new(frame(i, 0, 140, h), h).unwrap();
            let d = i % 56 + 11;
            for pos in [d, 2 * d, d, 2 * d, 3 * d] {
                let result = s.push(frame(i, pos, 140, h)).unwrap();
                assert!(matches!(result, Change::Moved(_)), "{i} {pos} {result:?}");
                assert_eq!(
                    s.doc.flatten().unwrap().rgba,
                    frame(i, 0, 140 + pos, h).rgba
                );
            }
            let seam = s.seam_preview(d as i32).unwrap();
            assert_eq!(seam.rgba.len(), (seam.width * seam.height * 4) as usize);
            assert!(s.adjust(i32::MAX).is_err());
            s.adjust(d as i32 - 1).unwrap();
            s.adjust(d as i32).unwrap();
            assert_eq!(
                s.doc.flatten().unwrap().rgba,
                frame(i, 0, 140 + 3 * d, h).rgba
            );
            s.undo();
            assert_eq!(
                s.doc.flatten().unwrap().rgba,
                frame(i, 0, 140 + 2 * d, h).rgba
            );
        }
    }
    #[test]
    fn transient_empty_frame_retries_at_the_last_verified_position() {
        let mut s = Scroll::new(frame(0, 0, 140, false), false).unwrap();
        assert_eq!(s.push(frame(0, 62, 140, false)).unwrap(), Change::Moved(62));
        let mut partial = frame(0, 124, 140, false);
        partial.rgba.fill(255);
        assert_eq!(s.push(partial).unwrap(), Change::Uncertain);
        assert_eq!(
            s.push(frame(0, 124, 140, false)).unwrap(),
            Change::Moved(62)
        );
        assert_eq!(s.doc.flatten().unwrap().rgba, frame(0, 0, 264, false).rgba);
    }
    #[test]
    fn ambiguity_does_not_mutate_verified_pixels() {
        let first = frame(1, 0, 150, false);
        let mut s = Scroll::new(first.clone(), false).unwrap();
        assert_eq!(s.push(first.clone()).unwrap(), Change::Still);
        assert_eq!(
            s.push(frame(2, 1000, 150, false)).unwrap(),
            Change::Uncertain
        );
        assert!(s.adjust(800).is_err());
        assert!(s.adjust(i32::MAX).is_err());
        assert_eq!(s.doc.flatten().unwrap().rgba, first.rgba);
        s.adjust(40).unwrap();
        assert_eq!(s.doc.size(), (96, 190));
    }
}
