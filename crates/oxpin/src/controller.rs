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
    Overlay(FinishSelection),
}

pub fn run(
    rx: Receiver<ControllerMsg>,
    config: Arc<RwLock<oxpin_config::Config>>,
    storage: oxpin_storage::Storage,
    events: async_channel::Sender<UiEvent>,
    prefetch: async_channel::Sender<(Instant, [i32; 2])>,
) {
    let backend = oxpin_capture::best_backend();
    // 将 PNG 压缩、剪贴板、历史写入与下一次截图隔离。有界队列限制连续导出的内存。
    let (out, jobs) = std::sync::mpsc::sync_channel::<FinishSelection>(2);
    let cfg = config.clone();
    let ui = events.clone();
    std::thread::spawn(move || {
        while let Ok(finish) = jobs.recv() {
            if let Err(err) = handle_finish(&finish, &cfg, &storage) {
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
                // 利用 GDI 等待桌面合成的时间并行建立首个窗口的控件索引。
                let cursor = oxpin_system::RegionDetector::cursor_position();
                if let Some(point) = cursor {
                    let _ = prefetch.force_send((start, point));
                }
                let before = Instant::now();
                let result = match backend.capture_preview() {
                    Ok(frame) => UiEvent::Frame(
                        frame,
                        oxpin_ui::CaptureTiming {
                            start,
                            cursor,
                            capture: before.elapsed(),
                        },
                    ),
                    Err(err) => UiEvent::CaptureFailed(err.to_string()),
                };
                if events.try_send(result).is_err() {
                    break;
                }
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
) -> anyhow::Result<()> {
    let mut crop = finish
        .crop()
        .ok_or_else(|| anyhow::anyhow!("选区超出捕获帧范围"))?;

    // 标注合成（裁剪本地物理坐标，缩放 1.0）。
    if !finish.annotations.is_empty() {
        compose(&mut crop.rgba, crop.width, crop.height, &finish.annotations);
    }

    match finish.action {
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
    let mut clipboard = arboard::Clipboard::new()?;
    clipboard.set_image(arboard::ImageData {
        width: crop.width as usize,
        height: crop.height as usize,
        bytes: std::borrow::Cow::Borrowed(&crop.rgba),
    })?;
    Ok(())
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
