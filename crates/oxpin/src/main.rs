//! 系统资源和 GPUI Kit 共用主线程消息泵，UIA 与截图处理运行在独立线程。
#![cfg_attr(
    all(windows, not(debug_assertions), not(test)),
    windows_subsystem = "windows"
)]
mod controller;
#[cfg(target_os = "linux")]
mod linux_actions;

use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, RwLock, mpsc};
use std::time::Instant;

use anyhow::Context as _;
use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
#[cfg(not(target_os = "linux"))]
use muda::MenuEvent;
use oxpin_ui::{SettingsDeps, UiEvent};

static HOTKEY_ID: AtomicU32 = AtomicU32::new(0);

fn main() -> anyhow::Result<()> {
    oxpin_system::initialize_dpi();
    // X11 serves selection data from its owner until the last Clipboard is dropped.
    #[cfg(target_os = "linux")]
    let _clipboard_owner = (!oxpin_capture::is_wayland())
        .then(arboard::Clipboard::new)
        .transpose()
        .context("无法连接 X11 剪贴板")?;
    let (events, inbox) = async_channel::unbounded();
    #[cfg(target_os = "linux")]
    if !linux_actions::attach(events.clone())? {
        return Ok(());
    }
    let (mut config, _) = oxpin_config::load_or_default();
    let db_path = dirs::data_local_dir()
        .context("无法定位本地数据目录")?
        .join("OxPin")
        .join("oxpin.db");
    let storage = oxpin_storage::Storage::open(&db_path).context("打开本地存储失败")?;
    let (controller, rx) = mpsc::channel();
    let (snap_tx, snap_rx) = async_channel::bounded(1);
    let ui = events.clone();
    oxpin_system::RegionDetector::spawn_picker(
        move || snap_rx.recv_blocking().ok(),
        move |session, at, regions, retry| {
            let regions = regions
                .into_iter()
                .map(|s| oxpin_ui::SnapRect {
                    x: s.x,
                    y: s.y,
                    w: s.w,
                    h: s.h,
                })
                .collect();
            ui.try_send(UiEvent::Snap {
                retry,
                session,
                at,
                regions,
            })
            .is_ok()
        },
    );

    let requested = config.hotkey_capture.clone();
    let mut warning = None;
    let native_keys = !oxpin_capture::is_wayland();
    let hotkey = if native_keys {
        Some(oxpin_system::HotkeyManager::new(&requested).or_else(|err| {
            for fallback in ["Ctrl+Alt+O", "Ctrl+Shift+F11", "Alt+Shift+F10"] {
                if let Ok(manager) = oxpin_system::HotkeyManager::new(fallback) {
                    config.hotkey_capture = fallback.into();
                    warning = Some(format!(
                        "{requested} 无法注册，当前使用 {fallback}。可在「截图」中更换。"
                    ));
                    return Ok(manager);
                }
            }
            Err(err)
        })?)
    } else {
        None
    };
    if let Some(key) = hotkey.as_ref().and_then(|h| h.capture()) {
        HOTKEY_ID.store(key.id(), Ordering::Release);
    }
    // 仅在可用时注册识字热键。注册失败不影响常规截图，设置页仍保留按钮。
    // Ctrl+Alt+T normally launches a terminal on Linux desktops.
    #[cfg(target_os = "linux")]
    const OCR_KEY: &str = "Ctrl+Alt+R";
    #[cfg(not(target_os = "linux"))]
    const OCR_KEY: &str = "Ctrl+Alt+T";
    #[cfg(target_os = "macos")]
    let optional_key = |key: &str| {
        hotkey
            .as_ref()?
            .additional(key)
            .map_err(|e| eprintln!("[oxpin] shortcut registration {key}: {e}"))
            .ok()
    };
    #[cfg(not(target_os = "macos"))]
    let optional_key = |key: &str| {
        native_keys
            .then(|| oxpin_system::HotkeyManager::new(key).ok())
            .flatten()
    };
    let text_hotkey = optional_key(OCR_KEY);
    let text_id = text_hotkey
        .as_ref()
        .and_then(|manager| manager.capture())
        .map(|key| key.id());
    #[cfg(target_os = "macos")]
    if std::env::var_os("OXPIN_METRICS").is_some() {
        eprintln!("[oxpin] OCR shortcut active={}", text_id.is_some());
    }
    let pin_key = optional_key("F3");
    let hide_key = optional_key("Ctrl+Shift+F3");
    let pin_id = pin_key.as_ref().and_then(|m| m.capture()).map(|k| k.id());
    let toggle_id = hide_key.as_ref().and_then(|m| m.capture()).map(|k| k.id());
    let hotkey = std::rc::Rc::new(RefCell::new(hotkey));
    let primary = hotkey.clone();
    let optional = RefCell::new([text_hotkey, pin_key, hide_key]);
    let ui = events.clone();
    GlobalHotKeyEvent::set_event_handler(Some(move |ev: GlobalHotKeyEvent| {
        if ev.state() != HotKeyState::Pressed {
            return;
        }
        if Some(ev.id()) == pin_id {
            let _ = ui.try_send(UiEvent::PinClipboard);
        } else if Some(ev.id()) == toggle_id {
            let _ = ui.try_send(UiEvent::Pins(oxpin_ui::PinCommand::Toggle));
        } else if Some(ev.id()) == text_id {
            let _ = ui.try_send(UiEvent::CaptureText(Instant::now()));
        } else if ev.id() == HOTKEY_ID.load(Ordering::Acquire) {
            let _ = ui.try_send(UiEvent::Capture(Instant::now()));
        }
    }));
    #[cfg(not(target_os = "linux"))]
    let ui = events.clone();
    #[cfg(not(target_os = "linux"))]
    MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
        let command = match ev.id().as_ref() {
            "capture" => UiEvent::Capture(Instant::now()),
            "pin" => UiEvent::PinClipboard,
            "toggle-pins" => UiEvent::Pins(oxpin_ui::PinCommand::Toggle),
            "arrange" => UiEvent::Pins(oxpin_ui::PinCommand::Arrange),
            "unlock" => UiEvent::Pins(oxpin_ui::PinCommand::Unlock),
            "settings" => UiEvent::OpenSettings,
            "quit" => UiEvent::Quit,
            _ => return,
        };
        let _ = ui.try_send(command);
    }));
    #[cfg(windows)]
    let _tray = oxpin_system::Tray::new("OxPin").context("创建托盘失败")?;
    let config = Arc::new(RwLock::new(config));
    let deps = SettingsDeps {
        pin_hotkey: pin_id.is_some(),
        hide_hotkey: toggle_id.is_some(),
        text_hotkey: text_id.map(|_| OCR_KEY),
        apply_rules: Box::new(move |rules, exe| {
            let mut result = primary
                .borrow_mut()
                .as_mut()
                .map_or(Ok(()), |h| h.apply_exceptions(rules, exe));
            for key in optional.borrow_mut().iter_mut().flatten() {
                result = result.and(key.apply_exceptions(rules, exe));
            }
            result.map_err(|e| e.to_string())
        }),
        register: Box::new(move |spec| {
            let key = hotkey
                .borrow_mut()
                .as_mut()
                .ok_or("请在 Wayland 桌面设置中绑定命令")?
                .set_capture(spec)
                .map_err(|err| err.to_string())?;
            HOTKEY_ID.store(key.id(), Ordering::Release);
            Ok(())
        }),
        autostart_enabled: || oxpin_system::autostart_enabled().map_err(|err| err.to_string()),
        autostart_set: |on| oxpin_system::set_autostart(on).map_err(|err| err.to_string()),
    };
    if let Some(warning) = &warning {
        let _ = events.try_send(UiEvent::Error(warning.clone()));
    }
    #[cfg(not(target_os = "linux"))]
    if warning.is_none() {
        if std::env::args().any(|arg| arg == "--capture") {
            let _ = events.try_send(UiEvent::Capture(Instant::now()));
        } else if std::env::args().any(|arg| arg == "--ocr") {
            let _ = events.try_send(UiEvent::CaptureText(Instant::now()));
        } else if std::env::args().any(|arg| arg == "--pin") {
            let _ = events.try_send(UiEvent::PinClipboard);
        } else if std::env::args().any(|arg| arg == "--settings")
            || (cfg!(target_os = "macos") && !std::env::args().any(|arg| arg == "--background"))
        {
            let _ = events.try_send(UiEvent::OpenSettings);
        }
    }
    let shared = config.clone();
    let ui = events.clone();
    let prefetch = snap_tx.clone();
    std::thread::spawn(move || controller::run(rx, shared, storage, ui, prefetch));
    let tx = controller.clone();
    let clip = tx.clone();
    oxpin_ui::run(
        config,
        deps,
        oxpin_ui::UiChannels {
            inbox,
            events,
            snap_tx,
            load_clipboard: Box::new(move || {
                let _ = clip.send(controller::ControllerMsg::Clipboard);
            }),
            capture: Box::new(move |start| {
                tx.send(controller::ControllerMsg::Capture(start)).is_ok()
            }),
            finish: Arc::new(move |selection| {
                let _ = controller.send(controller::ControllerMsg::Overlay(selection));
            }),
            place_overlay: oxpin_system::window_topmost::place_overlay,
        },
    );
    Ok(())
}
