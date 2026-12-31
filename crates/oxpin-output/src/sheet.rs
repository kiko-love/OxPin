//! Recover ruled cells or aligned text. Keep all strings literal even if a
//! recognition result starts with "=" or includes an account's leading zero.
use oxpin_capture::CaptureFrame;
use oxpin_ocr::layout::{Area, Block};
use rust_xlsxwriter::{Format, FormatAlign, FormatBorder, Workbook};

#[derive(Clone, Default)]
pub struct Cell {
    pub area: Area,
    pub value: String,
    pub span: usize,
}
#[derive(Clone, Default)]
pub struct Sheet {
    pub rows: Vec<Vec<Cell>>,
    pub ruled: bool,
}

fn centers(mut v: Vec<u32>, distance: u32) -> Vec<u32> {
    v.sort_unstable();
    v.dedup_by(|a, b| a.abs_diff(*b) < distance);
    v
}

fn borders(points: Vec<u32>, end: u32) -> Vec<u32> {
    let mut result = vec![0];
    result.extend(points.windows(2).map(|w| (w[0] + w[1]) / 2));
    result.push(end);
    result
}

/// Detect long runs with contrast to both sides instead of assuming black borders.
fn rules(img: &CaptureFrame, vertical: bool) -> Vec<u32> {
    let (w, h) = if vertical {
        (img.width, img.height)
    } else {
        (img.height, img.width)
    };
    if w < 10 || h < 10 {
        return vec![];
    }
    let tone = |x: u32, y: u32| -> i32 {
        let index = if vertical {
            y * img.width + x
        } else {
            x * img.width + y
        };
        i32::from(img.rgba[(index * 4 + 1) as usize])
    };
    let stride = (h / 256).max(1) as usize;
    let mut lines = vec![];
    for x in 3..w - 3 {
        let mut count = 0;
        for y in (0..h).step_by(stride) {
            let v = tone(x, y);
            let a = v - tone(x - 3, y);
            let b = v - tone(x + 3, y);
            if (a >= 20 && b >= 20) || (a <= -20 && b <= -20) {
                count += 1;
            }
        }
        if count * 100 >= h.div_ceil(stride as u32) * 45 {
            lines.push(x)
        }
    }
    centers(lines, 6)
}
fn with_edges(mut r: Vec<u32>, end: u32) -> Vec<u32> {
    if r.first().is_none_or(|x| *x > 12) {
        r.insert(0, 0)
    }
    if r.last().is_none_or(|x| end - *x > 12) {
        r.push(end)
    }
    r
}
fn index(p: u32, cuts: &[u32]) -> usize {
    cuts.partition_point(|&x| x <= p)
        .saturating_sub(1)
        .min(cuts.len() - 2)
}
impl Sheet {
    pub fn detect(img: &CaptureFrame, blocks: &[Block]) -> Self {
        let mut heights: Vec<_> = blocks.iter().map(|b| b.area.h).collect();
        heights.sort_unstable();
        let font = heights
            .get(heights.len() / 2)
            .copied()
            .unwrap_or(16)
            .clamp(6, 100);
        let mut xs = rules(img, true);
        let mut ys = rules(img, false);
        let ruled = !xs.is_empty() && !ys.is_empty();
        if ruled {
            xs = with_edges(xs, img.width);
            ys = with_edges(ys, img.height);
        } else {
            let bands = centers(
                blocks.iter().map(|b| b.area.y + b.area.h / 2).collect(),
                font,
            );
            ys = borders(bands, img.height);
            // Use the row with the most entries as a template. An empty cell
            // in another row does not shift later values to the left.
            let mut parts = vec![vec![]; ys.len() - 1];
            for b in blocks {
                parts[index(b.area.y + b.area.h / 2, &ys)].push(b.area);
            }
            xs = vec![0];
            if let Some(line) = parts.iter_mut().max_by_key(|r| r.len()) {
                line.sort_by_key(|r| r.x);
                for pair in line.windows(2) {
                    if pair[0].right() < pair[1].x {
                        xs.push((pair[0].right() + pair[1].x) / 2)
                    }
                }
            }
            xs.push(img.width);
        }
        Self::build(img, blocks, &xs, &ys, ruled)
    }

    fn build(img: &CaptureFrame, blocks: &[Block], xs: &[u32], ys: &[u32], ruled: bool) -> Self {
        if xs.len() > 65 || ys.len() > 513 || (xs.len() - 1) * (ys.len() - 1) > 4096 {
            return Self::default();
        }
        let mut rows = Vec::new();
        for y in ys.windows(2) {
            let mut row = Vec::new();
            for x in xs.windows(2) {
                row.push(Cell {
                    area: Area {
                        x: x[0],
                        y: y[0],
                        w: x[1] - x[0],
                        h: y[1] - y[0],
                    },
                    span: 1,
                    ..Default::default()
                });
            }
            rows.push(row);
        }
        for b in blocks {
            let i = index(b.area.y + b.area.h / 2, ys);
            let j = index(b.area.x + b.area.w / 2, xs);
            let cell = &mut rows[i][j];
            if !cell.value.is_empty() {
                cell.value.push(' ');
            }
            cell.value.push_str(&b.text);
        }
        let mut table = Self { rows, ruled };
        if ruled {
            for i in 0..table.rows.len() {
                for j in (1..table.rows[i].len()).rev() {
                    let a = table.rows[i][j].area;
                    if a.h < 10 || a.x < 3 || a.x + 3 >= img.width {
                        continue;
                    }
                    let n = (a.y + 3..a.bottom() - 3)
                        .filter(|&y| {
                            let index = ((y * img.width + a.x) * 4) as usize;
                            img.rgba[index].abs_diff(img.rgba[index - 12]) > 15
                                || img.rgba[index].abs_diff(img.rgba[index + 12]) > 15
                        })
                        .count();
                    if n * 5 < (a.h - 6) as usize {
                        table.merge(i, j - 1);
                    }
                }
            }
        }
        table
    }
    /// Fine-tune a separator on the source image. Recompute from original
    /// blocks after a manual change, never from previously shifted cell text.
    pub fn toggle_separator(&mut self, img: &CaptureFrame, blocks: &[Block], x: u32) {
        let Some(row) = self.rows.first() else { return };
        let mut xs: Vec<_> = row.iter().map(|c| c.area.x).collect();
        let mut ys: Vec<_> = self.rows.iter().map(|r| r[0].area.y).collect();
        xs.push(row[row.len() - 1].area.right());
        ys.push(self.rows[self.rows.len() - 1][0].area.bottom());
        if x < xs[0] + 5 || x + 5 > xs[xs.len() - 1] {
            return;
        }
        if let Some(i) = xs.iter().position(|v| v.abs_diff(x) < 5) {
            xs.remove(i);
        } else if xs.len() < 65 {
            xs.push(x);
            xs.sort_unstable();
        }
        if (xs.len() - 1) * (ys.len() - 1) <= 4096 {
            *self = Self::build(img, blocks, &xs, &ys, false);
        }
    }

    pub fn merge(&mut self, i: usize, j: usize) {
        let Some(row) = self.rows.get_mut(i) else {
            return;
        };
        let Some(c) = row.get(j) else { return };
        let k = j + c.span;
        if k == j || k >= row.len() {
            return;
        }
        let (l, r) = row.split_at_mut(k);
        if !l[j].value.is_empty() && !r[0].value.is_empty() {
            l[j].value.push(' ');
        }
        l[j].value.push_str(&r[0].value);
        r[0].value.clear();
        l[j].span += r[0].span;
        r[0].span = 0;
    }
    pub fn split(&mut self, i: usize, j: usize) {
        if let Some(row) = self.rows.get_mut(i)
            && let Some(cell) = row.get(j)
        {
            let end = j + cell.span;
            for c in &mut row[j..end] {
                c.span = 1;
            }
        }
    }
    pub fn area(&self, i: usize, j: usize) -> Option<Area> {
        let row = self.rows.get(i)?;
        let cell = row.get(j)?;
        (cell.span > 0).then(|| cell.area.union(row[j + cell.span - 1].area))
    }
    pub fn text(&self, md: bool, row: Option<usize>, column: Option<usize>) -> String {
        let mut lines = vec![];
        for (i, cells) in self.rows.iter().enumerate() {
            if row.is_some_and(|r| r != i) {
                continue;
            }
            let data: Vec<_> = cells
                .iter()
                .enumerate()
                .filter(|(j, _)| column.is_none_or(|c| c == *j))
                .map(|(_, c)| {
                    let v = c.value.replace(['\n', '\r', '\t'], " ");
                    if md {
                        v.replace('|', "\\|")
                    } else if v.trim_start().starts_with(['=', '+', '-', '@'])
                        || (v.starts_with('0')
                            && v.len() > 1
                            && v.chars().all(|x| x.is_ascii_digit()))
                    {
                        format!("'{v}")
                    } else {
                        v
                    }
                })
                .collect();
            if md {
                lines.push(format!("| {} |", data.join(" | ")));
                if lines.len() == 1 {
                    lines.push(format!("|{}", " --- |".repeat(data.len())))
                }
            } else {
                lines.push(data.join("\t"))
            }
        }
        lines.join("\n")
    }
    pub fn excel(&self) -> Result<Vec<u8>, rust_xlsxwriter::XlsxError> {
        let mut book = Workbook::new();
        let sheet = book.add_worksheet();
        let base = Format::new()
            .set_align(FormatAlign::VerticalCenter)
            .set_border(FormatBorder::Thin)
            .set_border_color(0xDCE4EF)
            .set_num_format("@");
        let title = base.clone().set_bold().set_background_color(0xEAF1FB);
        for (i, row) in self.rows.iter().enumerate() {
            sheet.set_row_height(i as u32, 22.)?;
            let f = if i == 0 { &title } else { &base };
            for (j, c) in row.iter().enumerate() {
                if c.span == 0 {
                    continue;
                }
                if c.span > 1 {
                    sheet.merge_range(
                        i as u32,
                        j as u16,
                        i as u32,
                        (j + c.span - 1) as u16,
                        "",
                        f,
                    )?;
                }
                sheet.write_string_with_format(i as u32, j as u16, &c.value, f)?;
            }
        }
        sheet.set_freeze_panes(1, 0)?.autofit();
        book.save_to_buffer()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blank_cells_and_spreadsheet_literals_survive() {
        let frame = CaptureFrame {
            width: 320,
            height: 96,
            rgba: vec![255; 320 * 96 * 4],
        };
        let word = |x, y, s: &str| Block {
            area: Area { x, y, w: 30, h: 14 },
            text: s.to_string(),
        };
        let mut s = Sheet::detect(
            &frame,
            &[
                word(4, 8, "ID"),
                word(120, 8, "Item"),
                word(228, 8, "Note"),
                word(4, 50, "001"),
                word(228, 50, "=1+1"),
            ],
        );
        assert_eq!(s.text(false, Some(1), None), "'001\t\t'=1+1");
        s.merge(0, 1);
        assert_eq!(s.rows[0][1].span, 2);
        assert!(s.excel().unwrap().starts_with(b"PK"));
        s.split(0, 1);
        assert_eq!(s.rows[0][2].span, 1);
    }
}
