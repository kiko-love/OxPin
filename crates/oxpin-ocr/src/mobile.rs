//! Offline PP-OCRv5 recognition for short, horizontal selections.
//! Windows uses WinML. The Linux package loads a CPU session only for
//! small tables. Both share verified model bytes, preprocessing and CTC.
use crate::spacing::restore_spacing;
use image::{GrayImage, imageops};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, Weak};
#[cfg(windows)]
use windows::{
    AI::MachineLearning::{
        LearningModel, LearningModelBinding, LearningModelDevice, LearningModelDeviceKind,
        LearningModelSession, LearningModelSessionOptions, TensorFloat,
    },
    Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference},
    Win32::System::WinRT::ML::{
        ILearningModelSessionOptionsNative, ILearningModelSessionOptionsNative1,
    },
    core::{HSTRING, Interface},
};

const MODEL_HASH: &str = "da72dc72ca4dc220df0dfde68c1dedc31c58d3e76a25871122e5056227d50092";
const LABEL_HASH: &str = "5dfeb2777f6d0db8177d8128a8acfcf6e6276dc4ac73ea3bf0dc06d6a5e85d8e";
const HEIGHT: u32 = 48;
const MAX_WIDTH: u32 = 1536;
const MAX_LINES: usize = 6;
static READER: OnceLock<Option<Arc<Reader>>> = OnceLock::new();
// An OCR request arriving during a transient warmup adopts that same session.
// The weak reference alone never keeps an unused model resident.
static STARTING: Mutex<Weak<Reader>> = Mutex::new(Weak::new());

fn model_dir() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(dir) = std::env::var_os("OXPIN_OCR_MODEL_DIR") {
        return Some(dir.into());
    }
    #[cfg(target_os = "linux")]
    return Some("/usr/share/oxpin/models/ppocrv5".into());
    #[cfg(windows)]
    Some(
        std::env::current_exe()
            .ok()?
            .parent()?
            .join("models/ppocrv5"),
    )
}

fn verified(path: &Path, length: u64, hash: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() != length {
        return None;
    }
    let mut bytes = Vec::with_capacity(length as usize);
    file.take(length + 1).read_to_end(&mut bytes).ok()?;
    use std::fmt::Write;
    let mut actual = String::with_capacity(64);
    for byte in Sha256::digest(&bytes) {
        write!(actual, "{byte:02x}").ok()?;
    }
    (actual == hash).then_some(bytes)
}

// This parser only sees the exact, hash-verified upstream dictionary. Keep
// multi-codepoint entries as strings. CTC index 0 is blank, the last is space.
fn dictionary(config: &str) -> Option<Vec<String>> {
    let (_, rows) = config.split_once("  character_dict:\n")?;
    let mut labels = vec![String::new()];
    for row in rows.lines() {
        let token = row.strip_prefix("  - ")?;
        let value =
            if let Some(quoted) = token.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
                quoted.replace("''", "'")
            } else {
                token.to_owned()
            };
        if value.is_empty() {
            return None;
        }
        labels.push(value);
    }
    labels.push(" ".into());
    Some(labels)
}

struct Reader {
    #[cfg(target_os = "linux")]
    cpu: Mutex<oxpin_native::TableSession>,
    #[cfg(windows)]
    session: LearningModelSession,
    #[cfg(windows)]
    input: HSTRING,
    #[cfg(windows)]
    output: HSTRING,
    labels: Vec<String>,
}

impl Reader {
    fn load(dir: &Path) -> Option<Self> {
        let config = verified(&dir.join("inference.yml"), 148345, LABEL_HASH)?;
        let labels = dictionary(std::str::from_utf8(&config).ok()?)?;
        let bytes = verified(&dir.join("inference.onnx"), 16534782, MODEL_HASH)?;
        #[cfg(target_os = "linux")]
        {
            Some(Self {
                cpu: Mutex::new(oxpin_native::TableSession::new(&bytes)?),
                labels,
            })
        }
        #[cfg(windows)]
        Self::open_winml(bytes, labels)
    }
    #[cfg(windows)]
    fn open_winml(bytes: Vec<u8>, labels: Vec<String>) -> Option<Self> {
        // Feed only the bytes that were verified, without reopening the path.
        let data = DataWriter::new().ok()?;
        data.WriteBytes(&bytes).ok()?;
        let stream = InMemoryRandomAccessStream::new().ok()?;
        let written = stream
            .WriteAsync(&data.DetachBuffer().ok()?)
            .ok()?
            .join()
            .ok()?;
        if written as usize != bytes.len() {
            return None;
        }
        stream.Seek(0).ok()?;
        let source = RandomAccessStreamReference::CreateFromStream(&stream).ok()?;
        let model = LearningModel::LoadFromStream(&source).ok()?;
        let input = model.InputFeatures().ok()?.GetAt(0).ok()?.Name().ok()?;
        let output = model.OutputFeatures().ok()?.GetAt(0).ok()?.Name().ok()?;
        let options = LearningModelSessionOptions::new().ok()?;
        // SAFETY: these are optional interfaces on the local WinML options
        // object. Bound CPU use and let worker threads sleep between captures.
        unsafe {
            if let Ok(native) = options.cast::<ILearningModelSessionOptionsNative>() {
                native.SetIntraOpNumThreadsOverride(2).ok()?;
            }
            if let Ok(native) = options.cast::<ILearningModelSessionOptionsNative1>() {
                native.SetIntraOpThreadSpinning(0).ok()?;
            }
        }
        let cpu = LearningModelDevice::Create(LearningModelDeviceKind::Cpu).ok()?;
        let session =
            LearningModelSession::CreateFromModelOnDeviceWithSessionOptions(&model, &cpu, &options)
                .ok()?;
        Some(Self {
            session,
            input,
            output,
            labels,
        })
    }
    fn line(&self, src: &GrayImage) -> Option<String> {
        let w = src.width() * HEIGHT / src.height();
        if !(8..=MAX_WIDTH).contains(&w) {
            return None;
        }
        let width = w.next_multiple_of(16).max(64);
        let small = imageops::resize(src, w, HEIGHT, imageops::FilterType::Triangle);
        let plane = (HEIGHT * width) as usize;
        let mut input = vec![0f32; 3 * plane];
        for (row, src) in input[..plane]
            .chunks_exact_mut(width as usize)
            .zip(small.rows())
        {
            for (v, p) in row.iter_mut().zip(src) {
                *v = f32::from(p[0]) / 127.5 - 1.;
            }
        }
        input.copy_within(..plane, plane);
        input.copy_within(..plane, 2 * plane);
        #[cfg(windows)]
        let data = self.evaluate(width, &input)?;
        #[cfg(target_os = "linux")]
        let data = {
            let mut data = vec![0.; self.labels.len() * (width as usize / 8)];
            self.cpu
                .lock()
                .ok()?
                .evaluate(&mut input, width as usize, &mut data)
                .then_some(data)?
        };
        decode(&data, &self.labels).map(|text| restore_spacing(src, text))
    }
    #[cfg(windows)]
    fn evaluate(&self, width: u32, input: &[f32]) -> Option<Vec<f32>> {
        let tensor = TensorFloat::CreateFromShapeArrayAndDataArray(
            &[1, 3, HEIGHT.into(), width.into()],
            input,
        )
        .ok()?;
        let binding = LearningModelBinding::CreateFromSession(&self.session).ok()?;
        binding.Bind(&self.input, &tensor).ok()?;
        let result = self.session.Evaluate(&binding, &HSTRING::new()).ok()?;
        let out = result
            .Outputs()
            .ok()?
            .Lookup(&self.output)
            .ok()?
            .cast::<TensorFloat>()
            .ok()?;
        let values = out.GetAsVectorView().ok()?;
        let count = values.Size().ok()? as usize;
        if count != self.labels.len() * (width as usize / 8) {
            return None;
        }
        let mut data = vec![0f32; count];
        if values.GetMany(0, &mut data).ok()? as usize != count {
            return None;
        }
        Some(data)
    }
}

fn decode(values: &[f32], labels: &[String]) -> Option<String> {
    let mut result = String::new();
    let (mut prev, mut count, mut total) = (0, 0, 0.);
    for step in values.chunks_exact(labels.len()) {
        let mut best = 0;
        for i in 1..step.len() {
            if step[i] > step[best] {
                best = i;
            }
        }
        if best != 0 && best != prev {
            result.push_str(&labels[best]);
            count += 1;
            total += step[best];
        }
        prev = best;
    }
    let text = super::normalize(&result);
    (total >= 0.70 * count as f32 && !text.is_empty()).then_some(text)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Band {
    left: u32,
    right: u32,
    top: u32,
    bottom: u32,
}

// Estimate the paper level from the image border. Split only simple blocks
// with clear gaps between rows. Leave photos and complicated layouts to the OS.
fn bands(image: &GrayImage) -> Option<Vec<Band>> {
    let (w, h) = image.dimensions();
    let mut border = Vec::with_capacity((w * 2) as usize);
    for x in 0..w {
        border.push(image[(x, 0)][0]);
        border.push(image[(x, h - 1)][0]);
    }
    let n = border.len();
    let background = *border.select_nth_unstable(n / 2).1;
    if border
        .iter()
        .filter(|v| v.abs_diff(background) > 32)
        .count()
        > n / 4
    {
        return None;
    }
    let mut lines: Vec<Band> = vec![];
    let mut ink = 0;
    for (y, row) in image.rows().enumerate() {
        let y = y as u32;
        let (mut left, mut right) = (w, 0);
        for (x, p) in row.enumerate() {
            if p[0].abs_diff(background) > 38 {
                ink += 1;
                left = left.min(x as u32);
                right = x as u32 + 1;
            }
        }
        if left >= right {
            continue;
        }
        if let Some(last) = lines.last_mut()
            && y <= last.bottom + 2
        {
            last.left = last.left.min(left);
            last.right = last.right.max(right);
            last.bottom = y + 1;
        } else {
            if lines.len() >= MAX_LINES {
                return None;
            }
            lines.push(Band {
                left,
                right,
                top: y,
                bottom: y + 1,
            });
        }
    }
    if ink > w * h / 2 || lines.is_empty() {
        return None;
    }
    let mut output = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let height = line.bottom - line.top;
        if !(6..=96).contains(&height) || line.right - line.left < 4 {
            return None;
        }
        let pad = height * 35 / 100;
        let top = if i == 0 {
            0
        } else {
            (lines[i - 1].bottom + line.top) / 2
        };
        let bottom = lines
            .get(i + 1)
            .map_or(h, |next| (line.bottom + next.top) / 2);
        output.push(Band {
            left: line.left.saturating_sub(pad + 2),
            right: (line.right + pad + 2).min(w),
            top: line.top.saturating_sub(pad).max(top),
            bottom: (line.bottom + pad).min(bottom),
        });
    }
    Some(output)
}

fn acquire() -> Option<Arc<Reader>> {
    let mut slot = STARTING.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(shared) = slot.upgrade() {
        return Some(shared);
    }
    let shared = Arc::new(Reader::load(&model_dir()?)?);
    *slot = Arc::downgrade(&shared);
    Some(shared)
}

fn reader() -> Option<&'static Reader> {
    READER.get_or_init(acquire).as_deref()
}

/// Exercise WinML on a synthetic image only. Balanced startup drops the
/// temporary CPU model once the cold OS libraries and kernels are ready.
#[cfg(windows)]
pub(super) fn prime(resident: bool) {
    if READER.get().is_some() {
        return;
    }
    // SAFETY: WinRT is balanced on this worker.
    if unsafe { super::RoInitialize(super::RO_INIT_MULTITHREADED) }.is_ok() {
        let _guard = super::Apartment;
        let Some(temporary) = acquire() else { return };
        if resident {
            READER.get_or_init(|| Some(temporary.clone()));
        }
        let _ = temporary.line(&GrayImage::new(320, HEIGHT));
    }
}
#[cfg(windows)]
pub(super) fn preload() {
    if READER.get().is_some() {
        return;
    }
    // The caller runs this on a background executor, never the GPUI thread.
    // SAFETY: initialize and balance WinRT on this worker only.
    if unsafe { super::RoInitialize(super::RO_INIT_MULTITHREADED) }.is_ok() {
        let _guard = super::Apartment;
        let _ = reader();
    }
}

#[cfg(windows)]
pub(super) fn located(gray: &GrayImage) -> Option<Vec<super::layout::Block>> {
    use super::layout::{Area, Block};
    let mut result = vec![];
    for b in bands(gray)? {
        let area = Area {
            x: b.left,
            y: b.top,
            w: b.right - b.left,
            h: b.bottom - b.top,
        };
        if area.h == 0 || area.w > 2048 {
            continue;
        }
        let src = imageops::crop_imm(gray, area.x, area.y, area.w, area.h).to_image();
        if let Some(text) = reader()?.line(&src) {
            result.push(Block { area, text });
        }
    }
    Some(result)
}
pub(super) fn recognize(gray: &GrayImage) -> Option<String> {
    if gray.width() > 2048 || gray.height() > 420 || gray.width() < 8 || gray.height() < 6 {
        return None;
    }
    let lines = bands(gray)?;
    let reader = reader()?;
    let mut output = Vec::with_capacity(lines.len());
    for b in lines {
        let src =
            imageops::crop_imm(gray, b.left, b.top, b.right - b.left, b.bottom - b.top).to_image();
        output.push(reader.line(&src)?);
    }
    Some(output.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ctc_collapses_repeats_preserves_blank_separated_letters_and_rejects_noise() {
        let dict = vec![String::new(), "中".into(), "a".into()];
        let values = [0, 1, 1, 2, 0, 2]
            .into_iter()
            .flat_map(|id| {
                let mut step = [0.0; 3];
                step[id] = 0.99;
                step
            })
            .collect::<Vec<_>>();
        assert_eq!(decode(&values, &dict).as_deref(), Some("中aa"));
        assert!(decode(&[0.2, 0.4, 0.4], &dict).is_none());
        assert!(decode(&[1., 0., 0.], &dict).is_none());
        let labels = dictionary("  character_dict:\n  - ''''\n  - 🇫🇷\n").unwrap();
        assert_eq!(labels, ["", "'", "🇫🇷", " "]);
    }
    #[test]
    fn blank_pages_overfull_layouts_and_overlaps_are_rejected_or_separated() {
        let mut img = GrayImage::new(64, 150);
        assert!(bands(&img).is_none());
        for row in 0..7 {
            for y in 6 + row * 19..20 + row * 19 {
                for x in 10..30 {
                    img[(x, y)] = image::Luma([192]);
                }
            }
            if row == 1 {
                let out = bands(&img).unwrap();
                assert_eq!(out.len(), 2);
                assert!(out[0].bottom <= out[1].top);
            }
        }
        assert!(bands(&img).is_none());
    }
    #[test]
    fn incomplete_model_directory_is_optional() {
        assert!(Reader::load(Path::new(env!("CARGO_MANIFEST_DIR"))).is_none());
    }
}
