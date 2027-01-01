//! 控制器：串行处理捕获请求与覆盖层完成事件（保存 / 复制）。

use image::ImageEncoder;
use std::io::{BufWriter, ErrorKind, Write};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use oxpin_annotate::compose;
use oxpin_capture::CaptureFrame;
use oxpin_ui::{FinishSelection, UiEvent};

pub enum ControllerMsg {
    /// 热键或托盘触发的截图请求。
    Capture(Instant),
    Clipboard,
    Overlay(FinishSelection),
}

pub fn run(
    rx: Receiver<ControllerMsg>,
    config: Arc<RwLock<oxpin_config::Config>>,
    storage: oxpin_storage::Storage,
    events: async_channel::Sender<UiEvent>,
    prefetch: async_channel::Sender<(Instant, [i32; 2])>,
) {
    // 将 PNG 压缩、剪贴板、历史写入与下一次截图隔离。有界队列限制连续导出的内存。
    let (out, jobs) = std::sync::mpsc::sync_channel::<FinishSelection>(2);
    let cfg = config.clone();
    let ui = events.clone();
    std::thread::spawn(move || {
        while let Ok(finish) = jobs.recv() {
            if let Err(err) = handle_finish(&finish, &cfg, &storage, &ui) {
                let _ = ui.try_send(UiEvent::Error(format!("导出失败 · {err:#}")));
            }
        }
    });
    while let Ok(msg) = rx.recv() {
        match msg {
            ControllerMsg::Capture(start) => {
                let delay = config
                    .read()
                    .unwrap_or_else(|p| p.into_inner())
                    .capture_delay_ms;
                if delay != 0 {
                    std::thread::sleep(Duration::from_millis(delay.into()));
                }
                #[cfg(unix)]
                oxpin_native::begin_capture();
                // 利用 GDI 等待桌面合成的时间并行建立首个窗口的控件索引。
                let cursor = oxpin_system::RegionDetector::cursor_position();
                if let Some(point) = cursor {
                    let _ = prefetch.force_send((start, point));
                }
                let before = Instant::now();
                let result = match oxpin_capture::capture_desktop() {
                    Ok((frame, desktop)) => UiEvent::Frame(
                        frame,
                        oxpin_ui::CaptureTiming {
                            desktop,
                            start,
                            cursor,
                            capture: before.elapsed(),
                        },
                    ),
                    Err(oxpin_capture::CaptureError::Cancelled) => UiEvent::CaptureCancelled,
                    Err(err) => UiEvent::CaptureFailed(err.to_string()),
                };
                if events.try_send(result).is_err() {
                    break;
                }
            }
            ControllerMsg::Clipboard => {
                let event = match clipboard_pin() {
                    Ok(frame) => UiEvent::Pin(frame),
                    Err(err) => UiEvent::Error(format!("无法贴图 · {err}")),
                };
                let _ = events.try_send(event);
            }
            ControllerMsg::Overlay(finish) => {
                if out.send(finish).is_err() {
                    break;
                }
            }
        }
    }
}

fn handle_finish(
    finish: &FinishSelection,
    config: &RwLock<oxpin_config::Config>,
    storage: &oxpin_storage::Storage,
    ui: &async_channel::Sender<UiEvent>,
) -> anyhow::Result<()> {
    let mut crop = finish
        .crop()
        .ok_or_else(|| anyhow::anyhow!("选区超出捕获帧范围"))?;

    // Only keep the cropped, non-sensitive base for editable in-memory pins.
    let layers = (finish.action == oxpin_ui::FinishAction::Pin
        && !finish.annotations.is_empty()
        && !finish.annotations.iter().any(|a| {
            matches!(
                a.tool,
                oxpin_annotate::Tool::Redact
                    | oxpin_annotate::Tool::Mosaic
                    | oxpin_annotate::Tool::Blur
            )
        }))
    .then(|| crop.clone());
    // 标注合成（裁剪本地物理坐标，缩放 1.0）。
    if !finish.annotations.is_empty() {
        compose(&mut crop.rgba, crop.width, crop.height, &finish.annotations);
    }

    match finish.action {
        oxpin_ui::FinishAction::Long(area, horizontal) => {
            let _ = ui.try_send(UiEvent::Long(crop, area, horizontal));
        }
        oxpin_ui::FinishAction::Translate(at) => {
            let _ = ui.try_send(UiEvent::Translate(crop, at));
        }
        oxpin_ui::FinishAction::Inspect(page) => {
            let _ = ui.try_send(UiEvent::Inspect(crop, page));
        }
        oxpin_ui::FinishAction::Preview => {
            let _ = ui.try_send(UiEvent::Preview(crop));
        }
        oxpin_ui::FinishAction::Pin => {
            let event = match layers {
                Some(base) => UiEvent::PinLayers(crop, base, finish.annotations.clone()),
                None => UiEvent::Pin(crop),
            };
            let _ = ui.try_send(event);
        }
        oxpin_ui::FinishAction::Save => {
            let cfg = config.read().unwrap_or_else(|p| p.into_inner()).clone();
            let path = save_png(&crop, &cfg)?;
            if cfg.auto_copy_clipboard
                && let Err(err) = copy_to_clipboard(&crop)
            {
                eprintln!("[oxpin] 复制到剪贴板失败: {err}");
            }

            storage.insert_screenshot(&path.to_string_lossy(), finish.w, finish.h, "overlay")?;
            println!("[oxpin] 已保存 {}", path.display());
        }
        oxpin_ui::FinishAction::Copy => {
            copy_to_clipboard(&crop)?;
            eprintln!("[oxpin] 已复制到剪贴板");
        }
    }
    Ok(())
}

fn save_target(config: &oxpin_config::Config) -> PathBuf {
    let dir = config
        .save_dir
        .clone()
        .or_else(|| dirs::picture_dir().map(|p| p.join("OxPin")))
        .unwrap_or_else(std::env::temp_dir);
    dir.join(format!(
        "{}.png",
        oxpin_config::render_filename(&config.save_filename_template)
    ))
}

fn save_png(crop: &CaptureFrame, config: &oxpin_config::Config) -> anyhow::Result<PathBuf> {
    let path = save_target(config);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    // 模板默认精确到秒。连续保存使用独立文件，不能覆盖前一次截图。
    let mut candidate = path.clone();
    let mut suffix = 1u32;
    let file = loop {
        match std::fs::File::create_new(&candidate) {
            Ok(file) => break file,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                candidate = path.with_file_name(format!("{stem} ({suffix}).png"));
                suffix += 1;
            }
            Err(e) => return Err(e.into()),
        }
    };
    let encoded = (|| -> anyhow::Result<()> {
        let mut writer = BufWriter::new(file);
        image::codecs::png::PngEncoder::new(&mut writer).write_image(
            &crop.rgba,
            crop.width,
            crop.height,
            image::ExtendedColorType::Rgba8,
        )?;
        writer.flush()?;
        Ok(())
    })();
    if let Err(err) = encoded {
        let _ = std::fs::remove_file(&candidate);
        return Err(err);
    }
    Ok(candidate)
}

fn copy_to_clipboard(crop: &CaptureFrame) -> anyhow::Result<()> {
    #[cfg(target_os = "linux")]
    if oxpin_capture::is_wayland() {
        return oxpin_capture::wayland::copy(crop).map_err(anyhow::Error::msg);
    }
    let mut clipboard = arboard::Clipboard::new()?;
    clipboard.set_image(arboard::ImageData {
        width: crop.width as usize,
        height: crop.height as usize,
        bytes: std::borrow::Cow::Borrowed(&crop.rgba),
    })?;
    Ok(())
}

fn clipboard_pin() -> anyhow::Result<CaptureFrame> {
    #[cfg(target_os = "linux")]
    if oxpin_capture::is_wayland() {
        if let Ok(frame) = oxpin_capture::wayland::clipboard_image() {
            return Ok(frame);
        }
        let text = oxpin_capture::wayland::clipboard_text()
            .ok_or_else(|| anyhow::anyhow!("剪贴板中没有图片或文字"))?;
        return clipboard_text(&text);
    }
    let mut cp = arboard::Clipboard::new()?;
    if let Ok(image) = cp.get_image() {
        anyhow::ensure!(
            image.width > 0
                && image.height > 0
                && image.width <= 16384
                && image.height <= 16384
                && image.bytes.len() == image.width * image.height * 4,
            "图片尺寸不支持"
        );
        return Ok(CaptureFrame {
            width: image.width as u32,
            height: image.height as u32,
            rgba: image.bytes.into_owned(),
        });
    }
    let text = cp
        .get_text()
        .map_err(|_| anyhow::anyhow!("剪贴板中没有图片或文字"))?;
    clipboard_text(&text)
}
fn clipboard_text(text: &str) -> anyhow::Result<CaptureFrame> {
    let (width, height, mut rgba) =
        oxpin_annotate::text_frame(text).ok_or_else(|| anyhow::anyhow!("无法渲染空白文字"))?;
    if let Some(code) = text.trim().strip_prefix('#')
        && code.len() == 6
        && let Ok(rgb) = u32::from_str_radix(code, 16)
    {
        let [_, r, g, b] = rgb.to_be_bytes();
        let mut card = [r, g, b, 255].repeat(width as usize * 78);
        card.append(&mut rgba);
        return Ok(CaptureFrame {
            width,
            height: height + 78,
            rgba: card,
        });
    }
    Ok(CaptureFrame {
        width,
        height,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_saves_keep_both_pngs_with_correct_channels() {
        let dir = std::env::temp_dir().join(format!(
            "oxpin-save-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let cfg = oxpin_config::Config {
            save_dir: Some(dir.clone()),
            save_filename_template: "test".into(),
            ..Default::default()
        };
        let mut crop = CaptureFrame::crop_bgra(&[0, 12, 255, 255], (1, 1), 0, 0, 1, 1).unwrap();
        let first = save_png(&crop, &cfg).unwrap();
        crop.rgba[0] = 22;
        let second = save_png(&crop, &cfg).unwrap();
        assert_ne!(first, second);
        assert_eq!(
            image::open(&first).unwrap().into_rgba8().as_raw(),
            &[255, 12, 0, 255]
        );
        assert_eq!(
            image::open(&second).unwrap().into_rgba8().as_raw(),
            &crop.rgba
        );
        std::fs::remove_file(first).unwrap();
        std::fs::remove_file(second).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}

#[test]
fn clipboard_hex_and_plain_text_are_distinct() {
    let card = clipboard_text("#1677FF").unwrap();
    assert_eq!(&card.rgba[..4], &[22, 119, 255, 255]);
    let normal = clipboard_text("#xyzxyz").unwrap();
    assert_eq!(&normal.rgba[..4], &[248, 250, 253, 255]);
    assert_eq!(card.height, normal.height + 78);
}

#[test]
#[ignore = "合成 1080p 和 4K 图片，仅在内存合成标注、编码和解码 PNG"]
fn synthetic_export() {
    use oxpin_annotate::{Annotation, Style, Tool};
    let add = |tool, points: &[[f32; 2]], label: &str| Annotation {
        id: 0,
        label: label.into(),
        points: points.to_vec(),
        tool,
        style: Style {
            width: 4.,
            color: [250, 90, 54, 255],
        },
    };
    let items = [
        add(Tool::Text, &[[160., 160.]], "OxPin 版本检查"),
        add(Tool::Number, &[[132., 178.]], "1"),
        add(Tool::Arrow, &[[206., 246.], [326., 327.]], ""),
        add(Tool::Rectangle, &[[336., 296.], [623., 432.]], ""),
        add(Tool::Mosaic, &[[150., 500.], [650., 730.]], ""),
        add(Tool::Blur, &[[800., 540.], [1180., 680.]], ""),
        add(Tool::Redact, &[[872., 542.], [1024., 616.]], ""),
    ];
    for (width, height) in [(1920u32, 1080u32), (3840, 2160)] {
        let mut bgra = [36u8, 26, 23, 255].repeat((width * height) as usize);
        for (y, row) in bgra.chunks_exact_mut(width as usize * 4).enumerate() {
            for (x, p) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                p[0] += ((x / 24 + y / 16) % 112) as u8;
                p[1] += (y / 12 % 135) as u8;
            }
        }
        let mut render = vec![];
        let mut encode = vec![];
        for i in 0..22 {
            let start = Instant::now();
            let mut crop =
                CaptureFrame::crop_bgra(&bgra, (width, height), 0, 0, width, height).unwrap();
            compose(&mut crop.rgba, width, height, &items);
            let took = start.elapsed();
            let start = Instant::now();
            let mut png = Vec::new();
            image::codecs::png::PngEncoder::new(&mut png)
                .write_image(&crop.rgba, width, height, image::ExtendedColorType::Rgba8)
                .unwrap();
            let encoded = start.elapsed();
            if i == 0 {
                let decoded = image::load_from_memory(&png).unwrap().into_rgba8();
                assert_eq!(decoded.dimensions(), (width, height));
                assert!(decoded.as_raw() == &crop.rgba);
                assert_eq!(decoded.get_pixel(904, 590).0, [22, 27, 35, 255]);
            }
            if i >= 2 {
                render.push(took.as_micros());
                encode.push(encoded.as_micros());
            }
        }
        for (phase, mut v) in [("crop+compose", render), ("png", encode)] {
            v.sort_unstable();
            eprintln!(
                "{phase} {width}x{height} n=20 median={}us p95={}us max={}us",
                (v[9] + v[10]) / 2,
                v[18],
                v[19]
            );
        }
    }
}
