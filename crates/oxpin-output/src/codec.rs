use super::*;
use flate2::{Compression, write::ZlibEncoder};
use std::io::{self, Write};

pub fn decode(frame: &CaptureFrame) -> Result<String, String> {
    checked(frame)?;
    if frame.rgba.len() > 64 * 1024 * 1024 {
        return Err("请缩小选区，保留完整条码和留白".into());
    }
    let mut luma = frame
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| ((77 * u32::from(p[0]) + 150 * u32::from(p[1]) + 29 * u32::from(p[2])) >> 8) as u8)
        .collect::<Vec<_>>();
    for _ in 0..2 {
        if let Ok(result) =
            rxing::helpers::detect_in_luma_slice(&luma, frame.width, frame.height, None)
            && !result.getText().is_empty()
        {
            return Ok(result.getText().to_owned());
        }
        for p in &mut luma {
            *p = 255 - *p
        }
    }
    Err("未发现完整条码，请框住一个码及四周留白".into())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Png,
    Jpeg(u8),
    Pdf,
}
impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg(_) => "jpg",
            Self::Pdf => "pdf",
        }
    }
}
pub fn encode(
    doc: &Document,
    format: Format,
    breaks: &[u32],
    output: impl Write,
) -> Result<(), String> {
    write_image(doc, format, breaks, output).map_err(|e| e.to_string())
}

fn write_image(
    doc: &Document,
    format: Format,
    breaks: &[u32],
    mut out: impl Write,
) -> io::Result<()> {
    let (w, h) = doc.size();
    let mut scratch = Vec::new();
    match format {
        Format::Png => {
            let mut encoder = png::Encoder::new(out, w, h);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_compression(png::Compression::Fast);
            let mut writer = encoder.write_header()?;
            let mut stream = writer.stream_writer()?;
            for y in 0..h {
                stream.write_all(doc.row(y as usize, &mut scratch))?;
            }
            stream.finish()?;
            writer.finish()?;
        }
        Format::Jpeg(q) => {
            if w.max(h) > 65535 {
                return Err(io::Error::other("JPEG 边长超限，请选择 PNG 或 PDF"));
            }
            let mut rgb = doc.flatten().map_err(io::Error::other)?.rgba;
            for p in 0..w as usize * h as usize {
                rgb.copy_within(p * 4..p * 4 + 3, p * 3)
            }
            rgb.truncate(w as usize * h as usize * 3);
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, q.clamp(1, 100))
                .encode(&rgb, w, h, image::ExtendedColorType::Rgb8)
                .map_err(io::Error::other)?;
        }
        Format::Pdf => pdf(doc, breaks, out)?,
    }
    Ok(())
}

// Count offsets for the cross reference and use indirect stream lengths. Even
// a single-page long image needs only one RGB row and the zlib window.
struct Count<W>(W, u64);
impl<W: Write> Write for Count<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let n = self.0.write(data)?;
        self.1 += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
fn pdf(doc: &Document, breaks: &[u32], out: impl Write) -> io::Result<()> {
    let (w, h) = doc.size();
    let mut ends: Vec<_> = breaks.iter().copied().filter(|&v| v > 0 && v < h).collect();
    ends.sort_unstable();
    ends.dedup();
    ends.push(h);
    let mut out = Count(out, 0);
    let mut offsets = vec![];
    let mut obj = |out: &mut Count<_>| -> io::Result<()> {
        offsets.push(out.1);
        writeln!(out, "{} 0 obj", offsets.len())
    };
    out.write_all(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n")?;
    obj(&mut out)?;
    writeln!(out, "<< /Type /Catalog /Pages 2 0 R >>\nendobj")?;
    obj(&mut out)?;
    write!(out, "<< /Type /Pages /Count {} /Kids [", ends.len())?;
    for i in 0..ends.len() {
        write!(out, "{} 0 R ", 3 + i * 4)?;
    }
    writeln!(out, "] >>\nendobj")?;
    let mut start = 0;
    let mut row = vec![];
    let mut rgb = Vec::with_capacity(w as usize * 3);
    for (page, end) in ends.into_iter().enumerate() {
        let base = 3 + page * 4;
        let height = end - start;
        let scale = (595. / w as f64).min(14400. / height as f64);
        let media = format!("{:.4} {:.4}", scale * w as f64, scale * height as f64);
        obj(&mut out)?;
        writeln!(
            out,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {media}] /Resources << /XObject << /Im {} 0 R >> >> /Contents {} 0 R >>\nendobj",
            base + 1,
            base + 3
        )?;
        obj(&mut out)?;
        writeln!(
            out,
            "<< /Type /XObject /Subtype /Image /Width {w} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} 0 R >>\nstream",
            base + 2
        )?;
        let begin = out.1;
        let mut z = ZlibEncoder::new(&mut out, Compression::fast());
        for y in start..end {
            rgb.clear();
            for p in doc.row(y as usize, &mut row).as_chunks::<4>().0.iter() {
                rgb.extend_from_slice(&p[..3])
            }
            z.write_all(&rgb)?;
        }
        z.finish()?;
        let len = out.1 - begin;
        writeln!(out, "\nendstream\nendobj")?;
        obj(&mut out)?;
        writeln!(out, "{len}\nendobj")?;
        obj(&mut out)?;
        let mut dims = media.split_whitespace();
        let draw = format!(
            "q {} 0 0 {} 0 0 cm /Im Do Q\n",
            dims.next().unwrap(),
            dims.next().unwrap()
        );
        writeln!(
            out,
            "<< /Length {} >>\nstream\n{draw}endstream\nendobj",
            draw.len()
        )?;
        start = end;
    }
    let xref = out.1;
    let size = offsets.len() + 1;
    writeln!(out, "xref\n0 {size}\n0000000000 65535 f ")?;
    for offset in offsets {
        writeln!(out, "{offset:010} 00000 n ")?;
    }
    writeln!(
        out,
        "trailer\n<< /Root 1 0 R /Size {size} >>\nstartxref\n{xref}\n%%EOF"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codes_are_returned_verbatim() {
        use rxing::{BarcodeFormat::*, MultiFormatWriter, Writer};
        for (format, text) in [
            (QR_CODE, "https://example.invalid/00123"),
            (CODE_128, "A1020304"),
            (EAN_13, "5901234123457"),
            (DATA_MATRIX, "OxPin123"),
        ] {
            let code = MultiFormatWriter.encode(text, &format, 320, 240).unwrap();
            let (width, height) = (code.getWidth() + 48, code.getHeight() + 48);
            let mut rgba = vec![255; (width * height * 4) as usize];
            for y in 0..height - 48 {
                for x in 0..width - 48 {
                    if code.get(x, y) {
                        let i = (((y + 24) * width + x + 24) * 4) as usize;
                        rgba[i..i + 3].fill(0)
                    }
                }
            }
            assert_eq!(
                decode(&CaptureFrame {
                    width,
                    height,
                    rgba
                })
                .as_deref(),
                Ok(text),
                "{format:?}"
            );
        }
    }
    #[test]
    fn image_exports_and_pdf_offsets() {
        let doc = Document::new(CaptureFrame {
            width: 22,
            height: 38,
            rgba: [147, 63, 128, 255].repeat(22 * 38),
        })
        .unwrap();
        for f in [Format::Png, Format::Jpeg(87), Format::Pdf] {
            let mut data = vec![];
            encode(&doc, f, &[0, 10, 10, 26, 60], &mut data).unwrap();
            if f == Format::Pdf {
                let s = String::from_utf8_lossy(&data);
                assert!(s.contains("/Count 3 "));
                let table = s
                    .rsplit_once("startxref\n")
                    .unwrap()
                    .1
                    .lines()
                    .next()
                    .unwrap()
                    .parse::<usize>()
                    .unwrap();
                let refs = std::str::from_utf8(&data[table..]).unwrap();
                assert!(refs.starts_with("xref\n0 15\n"));
                for (i, line) in refs.lines().skip(3).take(14).enumerate() {
                    let off = line[..10].parse::<usize>().unwrap();
                    assert!(data[off..].starts_with(format!("{} 0 obj", i + 1).as_bytes()));
                }
            } else {
                let image = image::load_from_memory(&data).unwrap();
                assert_eq!((image.width(), image.height()), doc.size());
                if f == Format::Png {
                    assert_eq!(image.to_rgba8().as_raw(), &doc.flatten().unwrap().rgba)
                }
            }
        }
    }
}
