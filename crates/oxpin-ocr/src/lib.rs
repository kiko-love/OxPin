//! 离线文字识别。只接受用户选区，不读取桌面，不上传图片。
pub mod layout;
#[cfg(any(windows, target_os = "linux"))]
mod mobile;
mod spacing;
#[cfg(any(test, windows, target_os = "linux"))]
use image::{GrayImage, imageops};
#[cfg(windows)]
use windows::{
    Globalization::Language,
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::HSTRING,
};

#[cfg(windows)]
struct Apartment;
#[cfg(windows)]
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: 仅在当前线程成功初始化 WinRT 后创建，最后一个 WinRT 对象已释放。
        unsafe { RoUninitialize() };
    }
}

#[cfg(windows)]
fn engine() -> windows::core::Result<OcrEngine> {
    // 优先使用支持中英混排的中文引擎，再尝试用户已安装的识别语言。
    for tag in ["zh-Hans-CN", "zh-Hant-TW"] {
        if let Ok(lang) = Language::CreateLanguage(&HSTRING::from(tag))
            && OcrEngine::IsLanguageSupported(&lang).unwrap_or(false)
            && let Ok(engine) = OcrEngine::TryCreateFromLanguage(&lang)
        {
            return Ok(engine);
        }
    }
    OcrEngine::TryCreateFromUserProfileLanguages().or_else(|_| {
        let language = OcrEngine::AvailableRecognizerLanguages()?.GetAt(0)?;
        OcrEngine::TryCreateFromLanguage(&language)
    })
}

fn normalize(text: &str) -> String {
    let cjk = |ch: char| matches!(ch,'\u{3400}'..='\u{9fff}'|'\u{3000}'..='\u{303f}'|'\u{ff01}'..='\u{ff60}');
    let mut chars = text.trim().chars().peekable();
    let mut result = String::new();
    let mut prev = None;
    while let Some(ch) = chars.next() {
        if ch == ' ' && prev.is_some_and(cjk) && chars.peek().copied().is_some_and(cjk) {
            continue;
        }
        result.push(ch);
        prev = Some(ch);
    }
    normalize_shortcuts(result)
}

// Correct common I/l/1 confusions only in recognizable shortcut chords.
// Never rewrite amounts, identifiers or arbitrary English words.
fn normalize_shortcuts(text: String) -> String {
    if !text.contains('+') {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    let mut tail = text.as_str();
    while let Some((left, right)) = tail.split_once('+') {
        let trimmed = left.trim_end_matches(' ');
        let start = trimmed
            .trim_end_matches(|ch: char| ch.is_ascii_alphanumeric() || ch == '_')
            .len();
        let modifier = match &trimmed[start..] {
            "CtrI" | "Ctr1" | "Ctrl" => "Ctrl",
            "AIt" | "A1t" | "Alt" => "Alt",
            "ShIft" | "Shift" => "Shift",
            "Win" => "Win",
            _ => "",
        };
        let key = right.trim_start_matches(' ');
        if !modifier.is_empty() && key.starts_with(|c: char| c.is_ascii_alphanumeric()) {
            out.push_str(&trimmed[..start]);
            out.push_str(modifier);
            out.push('+');
            tail = key;
        } else {
            out.push_str(left);
            out.push('+');
            tail = right;
        }
    }
    out.push_str(tail);
    out
}

#[cfg(any(test, windows, target_os = "linux"))]
fn grayscale(rgba: &[u8], width: u32, height: u32) -> Result<GrayImage, String> {
    if width == 0
        || height == 0
        || (width as usize)
            .checked_mul(height as usize)
            .and_then(|v| v.checked_mul(4))
            != Some(rgba.len())
    {
        return Err("无效的选区图像".into());
    }
    let mut bytes: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[r, g, b, _]| ((77 * r as u32 + 150 * g as u32 + 29 * b as u32) >> 8) as u8)
        .collect();
    // 有深色背景的应用先反相。只处理 OCR 副本，原图和标注不变。
    if bytes.iter().step_by(16).map(|v| *v as u64).sum::<u64>()
        < (bytes.len().div_ceil(16) as u64) * 110
    {
        for v in &mut bytes {
            *v = 255 - *v;
        }
    }
    GrayImage::from_raw(width, height, bytes).ok_or_else(|| "选区尺寸无效".into())
}

#[cfg(any(test, windows))]
fn prepare(src: GrayImage, max: u32) -> GrayImage {
    let (width, height) = src.dimensions();
    // Crops of a small label often have glyphs below the engine's reliable
    // size. Keep the more expensive cubic filter bounded to small strips.
    let small = height <= 52 && width <= 1200;
    let preferred = if small {
        3.
    } else if height < 700 && width <= 1800 {
        1.75
    } else {
        1.
    };
    let factor = (max as f32 / width.max(height) as f32).min(preferred);
    if factor == 1. {
        return src;
    }
    let size = |v: u32| ((v as f32 * factor).round() as u32).clamp(1, max);
    imageops::resize(
        &src,
        size(width),
        size(height),
        if small {
            imageops::FilterType::CatmullRom
        } else {
            imageops::FilterType::Triangle
        },
    )
}

#[cfg(windows)]
fn read_lines(engine: &OcrEngine, image: &GrayImage) -> windows::core::Result<String> {
    let writer = DataWriter::new()?;
    writer.WriteBytes(image.as_raw())?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Gray8,
        image.width() as i32,
        image.height() as i32,
    )?;
    let result = engine.RecognizeAsync(&bitmap)?.join()?;
    let lines = result.Lines()?;
    let mut output = Vec::new();
    for index in 0..lines.Size()? {
        let line = normalize(&lines.GetAt(index)?.Text()?.to_string_lossy());
        if !line.is_empty() {
            output.push(line);
        }
    }
    Ok(output.join("\n"))
}

/// 后台用空白样本初始化 Windows ML，不读取桌面或联网。
#[cfg(windows)]
pub fn prime(resident: bool) {
    mobile::prime(resident)
}
/// 快捷识字开始时与框选并行。
#[cfg(windows)]
pub fn preload() {
    mobile::preload();
}

/// 在后台工作线程同步调用。任何失败都保留原选区和剪贴板。
#[cfg(windows)]
pub fn recognize(rgba: &[u8], width: u32, height: u32) -> Result<String, String> {
    // SAFETY: WinRT 初始化与清理都在本工作线程完成。
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }
        .map_err(|e| format!("初始化 Windows OCR 失败 · {e}"))?;
    let _guard = Apartment;
    let gray = grayscale(rgba, width, height)?;
    if let Some(text) = mobile::recognize(&gray) {
        return Ok(text);
    }
    windows_text(gray)
}

#[cfg(windows)]
fn windows_text(gray: GrayImage) -> Result<String, String> {
    let engine =
        engine().map_err(|_| "未找到 OCR 语言包，请在 Windows 语言设置中安装文字识别。")?;
    // The bundled line reader handles small crops before this point. For a
    // taller, multi-column UI on an English-only machine, avoid feeding all
    // Chinese labels to the Latin recognizer. Keep the OS path for photographs.
    if gray.height() > 420
        && gray.width() <= 2048
        && gray.height() <= 2048
        && !engine
            .RecognizerLanguage()
            .and_then(|l| l.LanguageTag())
            .is_ok_and(|tag| tag.to_string_lossy().starts_with("zh"))
        && let Some(blocks) = layout::projection(&gray)
        && blocks
            .iter()
            .any(|b| b.text.chars().any(|c| matches!(c, '\u{3400}'..='\u{9fff}')))
    {
        return Ok(blocks
            .into_iter()
            .map(|b| normalize(&b.text))
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let max = OcrEngine::MaxImageDimension().map_err(|e| e.to_string())?;
    let image = prepare(gray, max);
    let text = read_lines(&engine, &image).map_err(|e| format!("识别失败 · {e}"))?;
    if text.is_empty() {
        return Err("没有识别到文字，请重新选择清晰的文字区域。".into());
    }
    Ok(text)
}

#[cfg(unix)]
pub fn recognize(rgba: &[u8], width: u32, height: u32) -> Result<String, String> {
    let lines = layout::locate(rgba, width, height)?;
    let text = lines
        .into_iter()
        .map(|b| b.text)
        .collect::<Vec<_>>()
        .join("\n");
    if text.is_empty() {
        return Err("未找到可识别文字".into());
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_chinese_keep_word_spacing() {
        assert_eq!(
            normalize(" 你 好 ， 世 界！ Hello world "),
            "你好，世界！ Hello world"
        );
        assert_eq!(normalize("A  B 123"), "A  B 123");
    }

    #[test]
    fn repair_only_shortcut_modifiers() {
        assert_eq!(normalize("复制 Ctr1 + ShIft + C"), "复制 Ctrl+Shift+C");
        assert_eq!(normalize("CtrI +AIt+ O"), "Ctrl+Alt+O");
        for s in [
            "ID: Ctr1",
            "aCtr1+B",
            "2 + 4",
            "A1t",
            "1.75 + 0.15",
            "A + B",
        ] {
            assert_eq!(normalize(s), s);
        }
    }

    #[test]
    fn checks_dimensions_and_handles_inverted_images() {
        assert!(grayscale(&[], 0, 0).is_err());
        assert!(grayscale(&[0; 4], 10, 10).is_err());
        let gray = prepare(
            grayscale(&[0, 0, 0, 255].repeat(60 * 12), 60, 12).unwrap(),
            100,
        );
        assert_eq!(gray.dimensions(), (100, 20));
        assert!(gray.as_raw().iter().all(|&p| p == 255));
    }

    #[test]
    #[ignore = "需要 Windows 简体中文识别包和 OxPin 离屏设置页"]
    #[cfg(windows)]
    fn windows_recognizes_kit_page() {
        let path = std::path::PathBuf::from(std::env::var_os("OXPIN_PREVIEW_DIR").unwrap());
        for name in ["settings.png", "settings-dark.png"] {
            let img = image::open(path.join(name)).unwrap().to_rgba8();
            let clock = std::time::Instant::now();
            let text = recognize(img.as_raw(), img.width(), img.height()).unwrap();
            let matches = [
                "截取屏幕",
                "开机自启",
                "保存后自动复制",
                "恢复默认",
                "开始截图",
            ]
            .iter()
            .filter(|s| text.contains(**s))
            .count();
            eprintln!(
                "{name} OCR time={}ms hits={matches}/5",
                clock.elapsed().as_millis()
            );
            assert!(matches >= 3, "设置页匹配过少");
        }
    }

    #[test]
    #[ignore = "仅使用离屏设置页的小区域，需中文 OCR 语言包"]
    #[cfg(windows)]
    fn synthetic_ocr_timings() {
        let path = std::path::PathBuf::from(std::env::var_os("OXPIN_PREVIEW_DIR").unwrap());
        let img = image::open(path.join("settings.png")).unwrap().to_rgba8();
        let scale = img.width() as f32 / 906.;
        let px = |v: f32| (v * scale).round() as u32;
        let crop =
            image::imageops::crop_imm(&img, px(218.), px(122.), px(674.), px(84.)).to_image();
        let mut samples = Vec::new();
        let mut hits = 0;
        for i in 0..23 {
            let start = std::time::Instant::now();
            let result = recognize(&crop, crop.width(), crop.height()).unwrap();
            let elapsed = start.elapsed().as_micros();
            if i == 0 {
                eprintln!("OCR first={}us", elapsed);
            }
            if i >= 3 {
                samples.push(elapsed);
                if result.contains("截图") || result.contains("截取") || result.contains("标注")
                {
                    hits += 1
                }
            }
        }
        samples.sort_unstable();
        eprintln!(
            "OCR {}x{} n=20 median={}us p95={}us max={}us hits={hits}/20",
            crop.width(),
            crop.height(),
            (samples[9] + samples[10]) / 2,
            samples[18],
            samples[19]
        );
        assert!(hits >= 18)
    }
}

#[cfg(test)]
#[cfg(windows)]
mod quality;
