//! Text locations in selection-local *physical* pixels. No work is scheduled
//! until the user explicitly requests OCR or opens the inspector.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Area {
    pub fn right(self) -> u32 {
        self.x.saturating_add(self.w)
    }
    pub fn bottom(self) -> u32 {
        self.y.saturating_add(self.h)
    }
    pub fn union(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Self {
            x,
            y,
            w: self.right().max(other.right()) - x,
            h: self.bottom().max(other.bottom()) - y,
        }
    }
    pub fn pad(self, n: u32, w: u32, h: u32) -> Self {
        let x = self.x.saturating_sub(n).min(w);
        let y = self.y.saturating_sub(n).min(h);
        Self {
            x,
            y,
            w: self.right().saturating_add(n).min(w).saturating_sub(x),
            h: self.bottom().saturating_add(n).min(h).saturating_sub(y),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub area: Area,
    pub text: String,
}

#[cfg(windows)]
fn windows_words(gray: &GrayImage) -> windows::core::Result<Vec<Block>> {
    let engine = engine()?;
    let im = prepare(gray.clone(), OcrEngine::MaxImageDimension()?);
    let writer = DataWriter::new()?;
    writer.WriteBytes(im.as_raw())?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Gray8,
        im.width() as i32,
        im.height() as i32,
    )?;
    let lines = engine.RecognizeAsync(&bitmap)?.join()?.Lines()?;
    let dx = gray.width() as f32 / im.width() as f32;
    let dy = gray.height() as f32 / im.height() as f32;
    let mut out = Vec::new();
    for i in 0..lines.Size()? {
        let words = lines.GetAt(i)?.Words()?;
        for j in 0..words.Size()? {
            let word = words.GetAt(j)?;
            let r = word.BoundingRect()?;
            let x = (r.X * dx).floor() as u32;
            let y = (r.Y * dy).floor() as u32;
            let w = (((r.X + r.Width) * dx).ceil() as u32).saturating_sub(x);
            let h = (((r.Y + r.Height) * dy).ceil() as u32).saturating_sub(y);
            let area = Area { x, y, w, h }.pad(0, gray.width(), gray.height());
            let text = word.Text()?.to_string_lossy();
            if area.w > 0 && area.h > 0 && !text.trim().is_empty() {
                out.push(Block { area, text });
            }
        }
    }
    Ok(out)
}

// Only enlarge small ruled tables. Require long strokes in both
// directions, so normal text, photos and the quick single-line path stay cheap.
#[cfg(any(target_os = "linux", test))]
fn small_grid(rgba: &[u8], w: u32, h: u32) -> bool {
    if !(96..=1920).contains(&w) || !(64..=1080).contains(&h) || rgba.len() != (w * h * 4) as usize
    {
        return false;
    }
    let stride = w as usize;
    let channel = |i: usize| rgba[i * 4 + 1];
    let rules = |width: usize, height: usize, step: usize, row: usize| {
        let mut previous = None;
        let mut count = 0;
        for y in 2..height - 2 {
            let mut pixels = 0;
            for x in 0..width {
                let i = y * row + x * step;
                let v = channel(i);
                if v.abs_diff(channel(i - row * 2)) >= 24 && v.abs_diff(channel(i + row * 2)) >= 24
                {
                    pixels += 1;
                    if pixels * 4 >= width * 3 {
                        if previous.is_none_or(|last| y - last >= 10) {
                            previous = Some(y);
                            count += 1;
                            if count == 3 {
                                return true;
                            }
                        }
                        break;
                    }
                }
            }
        }
        false
    };
    rules(stride, h as usize, 1, stride) && rules(h as usize, stride, stride, 1)
}

#[cfg(target_os = "linux")]
fn native_words(rgba: &[u8], w: u32, h: u32) -> Result<Vec<oxpin_native::LocatedText>, String> {
    // Tesseract can join a rule to a short CJK heading or drop punctuation
    // at screen resolution. Keep the original pixels and boxes for export.
    let src =
        image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(w, h, rgba).ok_or("无效的选区图像")?;
    let scaled = image::imageops::resize(&src, w * 2, h * 2, image::imageops::FilterType::Triangle);
    let mut words = oxpin_native::recognize(scaled.as_raw(), w * 2, h * 2, true)?;
    for word in &mut words {
        let [x, y, w, h] = word.rect;
        word.rect = [
            x / 2,
            y / 2,
            (x + w).div_ceil(2) - x / 2,
            (y + h).div_ceil(2) - y / 2,
        ];
    }
    Ok(words)
}

#[cfg(unix)]
pub fn locate(rgba: &[u8], w: u32, h: u32) -> Result<Vec<Block>, String> {
    #[cfg(target_os = "linux")]
    let words = if small_grid(rgba, w, h) {
        if let Some(blocks) = projection(&grayscale(rgba, w, h)?) {
            return Ok(blocks);
        }
        native_words(rgba, w, h)?
    } else {
        oxpin_native::recognize(rgba, w, h, false)?
    };
    #[cfg(not(target_os = "linux"))]
    let words = oxpin_native::recognize(rgba, w, h, false)?;
    let mut blocks = group(
        words
            .into_iter()
            .map(|item| {
                let [x, y, w, h] = item.rect;
                Block {
                    area: Area { x, y, w, h },
                    text: item.text,
                }
            })
            .collect(),
    );
    // Some native recognizers return an entire cell as one token. Restore
    // a missing script separator only when the corresponding pixels are blank.
    for block in &mut blocks {
        if !block
            .text
            .chars()
            .any(|c| ('\u{3400}'..='\u{9fff}').contains(&c))
            || !block.text.bytes().any(|c| c.is_ascii_alphanumeric())
        {
            continue;
        }
        let a = block.area.pad(3, w, h);
        if !(8..=2048).contains(&a.w) || !(8..=150).contains(&a.h) {
            continue;
        }
        let strip = image::GrayImage::from_fn(a.w, a.h, |x, y| {
            let offset = (((a.y + y) * w + a.x + x) * 4) as usize;
            image::Luma([rgba[offset + 1]])
        });
        block.text = spacing::restore_spacing(&strip, std::mem::take(&mut block.text));
    }
    Ok(blocks)
}
fn group(mut words: Vec<Block>) -> Vec<Block> {
    words.sort_by_key(|b| b.area.y + b.area.h / 2);
    let mut rows: Vec<Vec<Block>> = Vec::new();
    for word in words {
        let a = word.area;
        if let Some(row) = rows.last_mut()
            && let Some(first) = row.first()
        {
            let b = first.area;
            let overlap = a.bottom().min(b.bottom()).saturating_sub(a.y.max(b.y));
            if overlap * 2 >= a.h.min(b.h)
                && (a.y + a.h / 2).abs_diff(b.y + b.h / 2) * 2 <= a.h.max(b.h)
            {
                row.push(word);
                continue;
            }
        }
        rows.push(vec![word]);
    }
    let mut out = Vec::new();
    for mut row in rows {
        row.sort_by_key(|b| b.area.x);
        let mut pending: Option<Block> = None;
        for word in row {
            if let Some(b) = pending.as_mut() {
                let gap = word.area.x.saturating_sub(b.area.right());
                if gap <= (b.area.h.max(word.area.h) * 6 / 5).max(9) {
                    if gap * 7 >= b.area.h.min(word.area.h) {
                        b.text.push(' ');
                    }
                    b.text.push_str(&word.text);
                    b.area = b.area.union(word.area);
                    continue;
                }
            }
            if let Some(v) = pending.replace(word) {
                out.push(v)
            }
        }
        out.extend(pending);
    }
    for b in &mut out {
        b.text = normalize(&b.text);
    }
    out
}

// Suppress continuous rules and bars without losing labels sharing the same
// scan line. Counting the total ink on a row also erases dense text.
#[cfg(any(test, windows, target_os = "linux"))]
fn clear_rules(line: &mut [u8], background: u8) {
    let min = (line.len() / 5).max(40);
    let mut start = 0;
    for i in 0..=line.len() {
        if i == line.len() || line[i].abs_diff(background) <= 28 {
            if i - start >= min {
                line[start..i].fill(background);
            }
            start = i + 1;
        }
    }
}

// Projection for clean forms and tabular screenshots, including mixed-script
// systems with no matching OCR pack. Suppress full-width/height rules first.
#[cfg(any(windows, target_os = "linux"))]
pub(super) fn projection(gray: &GrayImage) -> Option<Vec<Block>> {
    let (w, h) = gray.dimensions();
    if w < 12 || h < 10 || w > 5000 || h > 5000 {
        return None;
    }
    let mut samples: Vec<_> = gray
        .as_raw()
        .iter()
        .copied()
        .step_by((gray.len() / 1024).max(1))
        .collect();
    let mid = samples.len() / 2;
    let bg = *samples.select_nth_unstable(mid).1;
    if samples.iter().filter(|v| v.abs_diff(bg) <= 16).count() * 100 < samples.len() * 65 {
        return None;
    }
    let mut data = gray.clone();
    for row in data.as_mut().chunks_exact_mut(w as usize) {
        clear_rules(row, bg);
    }
    for x in 0..w {
        if (0..h)
            .filter(|&y| data[(x, y)][0].abs_diff(bg) > 28)
            .count()
            * 2
            > h as usize
        {
            for y in 0..h {
                data[(x, y)][0] = bg
            }
        }
    }
    fn intervals(limit: u32, gap: u32, ink: impl Fn(u32) -> bool) -> Vec<(u32, u32)> {
        let mut spans: Vec<(u32, u32)> = vec![];
        for n in (0..limit).filter(|&n| ink(n)) {
            if let Some(last) = spans.last_mut()
                && n <= last.1 + gap
            {
                last.1 = n + 1;
            } else {
                spans.push((n, n + 1))
            }
        }
        spans
    }
    let black = |x, y| data[(x, y)][0].abs_diff(bg) > 56;
    let rows = intervals(h, 2, |y| (0..w).any(|x| black(x, y)));
    let mut areas = vec![];
    for (t, b) in rows {
        if !(6..=100).contains(&(b - t)) {
            continue;
        }
        for (x, r) in intervals(w, (b - t).max(12), |x| (t..b).any(|y| black(x, y))) {
            if r - x < 3 {
                continue;
            }
            if r - x > 2048 || areas.len() >= 48 {
                return None;
            }
            areas.push(Area {
                x,
                y: t,
                w: r - x,
                h: b - t,
            })
        }
    }
    let mut result = vec![];
    for area in areas {
        let a = area.pad((area.h / 4).clamp(3, 10), w, h);
        let im = imageops::crop_imm(&data, a.x, a.y, a.w, a.h).to_image();
        if let Some(text) = mobile::recognize(&im).filter(|t| !t.trim().is_empty()) {
            result.push(Block { area, text });
        } else if cfg!(target_os = "linux") {
            // Never lose an uncertain cell when the system reader can try the page.
            return None;
        }
    }
    (!result.is_empty()).then_some(result)
}

/// Locate words in the OS recognizer, refine compact labels with the bundled
/// reader. For isolated lines without a Windows language pack, use ink bands.
#[cfg(windows)]
pub fn locate(rgba: &[u8], w: u32, h: u32) -> Result<Vec<Block>, String> {
    if u64::from(w) * u64::from(h) > 24_000_000 {
        return Err("请缩小识别区域至 2400 万像素内".into());
    }
    // SAFETY: the caller is a worker thread. Apartment balances this call.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|e| e.to_string())?;
    let _guard = Apartment;
    let gray = grayscale(rgba, w, h)?;
    if let Some(v) = projection(&gray) {
        return Ok(v);
    }
    let mut blocks = group(windows_words(&gray).unwrap_or_default());
    if blocks.is_empty() {
        return Ok(mobile::located(&gray).unwrap_or_default());
    }
    if blocks.len() > 1024 {
        return Err("文字块过多，请分区识别".into());
    }
    if blocks.len() <= 48 {
        for b in &mut blocks {
            let r = b.area.pad((b.area.h / 5).clamp(2, 8), w, h);
            let im = imageops::crop_imm(&gray, r.x, r.y, r.w, r.h).to_image();
            if let Some(line) =
                mobile::recognize(&im).filter(|t| !t.contains('\n') && !t.trim().is_empty())
                && (line.chars().any(|c| ('\u{3400}'..='\u{9fff}').contains(&c))
                    || same_digits(&b.text, &line))
            {
                b.text = line;
            }
        }
    }
    Ok(blocks)
}
#[cfg(windows)]
fn same_digits(before: &str, after: &str) -> bool {
    before.len().abs_diff(after.len()) <= before.len() / 3 + 1
        && before
            .chars()
            .filter(char::is_ascii_digit)
            .eq(after.chars().filter(char::is_ascii_digit))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_dense_ruled_inputs_need_grid_preprocessing() {
        let mut data = vec![255u8; 160 * 96 * 4];
        assert!(!small_grid(&data[..256], 160, 96));
        assert!(!small_grid(&data, 160, 96));
        for y in [6, 44, 88] {
            data[y * 640..(y + 1) * 640].fill(110);
        }
        assert!(!small_grid(&data, 160, 96));
        for x in [8, 72, 152] {
            for y in 0..96 {
                data[(160 * y + x) * 4 + 1] = 110;
            }
        }
        assert!(small_grid(&data, 160, 96));
    }
    fn word(x: u32, y: u32, text: &str) -> Block {
        Block {
            area: Area { x, y, w: 30, h: 16 },
            text: text.into(),
        }
    }
    #[test]
    fn chart_bars_do_not_erase_their_labels() {
        for (paper, ink) in [(255, 12), (8, 210)] {
            let mut row = [paper; 400];
            row[10..22].fill(ink);
            row[64..310].fill(ink);
            row[358..382].fill(ink);
            clear_rules(&mut row, paper);
            assert_eq!(&row[10..22], &[ink; 12]);
            assert_eq!(&row[64..310], &[paper; 246]);
            assert_eq!(&row[358..382], &[ink; 24]);
            row.fill(ink);
            clear_rules(&mut row, paper);
            assert_eq!(row, [paper; 400]);
        }
    }

    #[test]
    fn words_join_but_table_gutters_survive() {
        let blocks = group(vec![
            word(90, 5, "007"),
            word(2, 5, "Full"),
            word(38, 4, "Name"),
            word(2, 38, "Next"),
        ]);
        assert_eq!(
            blocks.iter().map(|b| b.text.as_str()).collect::<Vec<_>>(),
            ["Full Name", "007", "Next"]
        );
    }
    #[test]
    fn clipping_preserves_boundary_pixels() {
        let a = Area {
            x: 0,
            y: 2,
            w: 38,
            h: 6,
        };
        assert_eq!(
            a.pad(3, 40, 9),
            Area {
                x: 0,
                y: 0,
                w: 40,
                h: 9
            }
        );
    }
}
