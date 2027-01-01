//! Kit 窗口与宿主的事件桥。主线程只消费事件，捕获、UIA 和图片导出均不在此阻塞。
mod insight;
pub use insight::Page;
mod overlay;
mod pin;
mod settings;
mod studio;
mod theme;

use gpui_kit::component::{self, WindowExt, notification::Notification};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, AsyncApp, Context, Entity, IntoElement, ParentElement,
    QuitMode, Render, Styled, WeakEntity, Window, div,
};
use oxpin_capture::BgraFrame;
use oxpin_config::Config;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    rc::Rc,
    sync::{Arc, RwLock},
    time::Instant,
};

use overlay::OverlayWindow;
pub use overlay::{FinishAction, FinishSelection, SnapRect};
pub use pin::PinCommand;
pub use settings::SettingsDeps;
/// Keep the documented Ctrl bindings and accept Command on macOS.
fn shortcut(modifiers: &gpui_kit::Modifiers) -> bool {
    modifiers.control || (cfg!(target_os = "macos") && modifiers.platform)
}

pub(crate) fn image_from_rgba(
    mut frame: oxpin_capture::CaptureFrame,
) -> Arc<gpui_kit::RenderImage> {
    for p in frame.rgba.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    overlay::render_image(BgraFrame {
        width: frame.width,
        height: frame.height,
        pixels: frame.rgba,
    })
}
fn native_id(window: &Window) -> Option<isize> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        #[cfg(windows)]
        RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
        #[cfg(target_os = "linux")]
        RawWindowHandle::Xcb(w) => Some(w.window.get() as isize),
        #[cfg(target_os = "linux")]
        RawWindowHandle::Xlib(w) => Some(w.window as isize),
        #[cfg(target_os = "macos")]
        RawWindowHandle::AppKit(w) => {
            // SAFETY: GPUI holds this borrowed NSView during the main-thread update.
            Some(unsafe { oxpin_system::window_id(w.ns_view.as_ptr()) })
        }
        _ => None,
    }
}
use settings::SettingsWindow;

#[derive(Clone, Copy)]
pub struct CaptureTiming {
    pub desktop: oxpin_capture::Screen,
    pub start: Instant,
    pub capture: std::time::Duration,
    pub cursor: Option<[i32; 2]>,
}

pub enum UiEvent {
    Prepare,
    Refresh,
    Pin(oxpin_capture::CaptureFrame),
    PinAt(oxpin_capture::CaptureFrame, [i32; 2]),
    Translate(oxpin_capture::CaptureFrame, [i32; 2]),
    Models,
    PinLayers(
        oxpin_capture::CaptureFrame,
        oxpin_capture::CaptureFrame,
        Vec<oxpin_annotate::Annotation>,
    ),
    Long(oxpin_capture::CaptureFrame, oxpin_capture::Screen, bool),
    Inspect(oxpin_capture::CaptureFrame, Page),
    Preview(oxpin_capture::CaptureFrame),
    Export(oxpin_output::Document),
    PinClipboard,
    Pins(PinCommand),
    EditPin(
        Arc<gpui_kit::RenderImage>,
        (u32, u32),
        Vec<oxpin_annotate::Annotation>,
    ),
    Capture(Instant),
    CaptureText(Instant),
    Frame(BgraFrame, CaptureTiming),
    RetrySnap(Instant),
    Snap {
        retry: bool,
        session: Instant,
        at: [i32; 2],
        regions: Vec<SnapRect>,
    },
    CaptureCancelled,
    CaptureFailed(String),
    Error(String),
    OpenSettings,
    Quit,
}

type Finish = Arc<dyn Fn(FinishSelection) + Send + Sync>;

type PlaceOverlay = fn(isize, Option<(u32, u32)>) -> bool;

pub struct UiChannels {
    pub events: async_channel::Sender<UiEvent>,
    pub inbox: async_channel::Receiver<UiEvent>,
    pub snap_tx: async_channel::Sender<(Instant, [i32; 2])>,
    pub capture: Box<dyn Fn(Instant) -> bool>,
    pub load_clipboard: Box<dyn Fn()>,
    pub finish: Finish,
    pub place_overlay: PlaceOverlay,
}

/// 只提前创建渲染表面。桌面像素只在用户触发截图后读取，关闭即释放整窗。
struct Surface(Option<Entity<OverlayWindow>>);

impl Render for Surface {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().children(self.0.clone())
    }
}

fn place_window(window: &Window, place: PlaceOverlay, frame: Option<(u32, u32)>) -> bool {
    if oxpin_capture::is_wayland() {
        // xdg-shell owns placement. The fullscreen request is issued at creation.
        return true;
    }
    native_id(window).is_some_and(|id| place(id, frame))
}

async fn prepare(
    cx: &mut AsyncApp,
    place: PlaceOverlay,
) -> Option<(AnyWindowHandle, Entity<Surface>)> {
    let request = cx.update(|cx| {
        let display = cx
            .primary_display()
            .or_else(|| cx.displays().into_iter().next())?;
        let mut options = overlay::overlay_window_options(display.bounds());
        if oxpin_capture::is_wayland() {
            options.show = true;
            options.focus = true;
            options.window_bounds = Some(gpui_kit::WindowBounds::Fullscreen(display.bounds()));
        } else {
            options.display_id = Some(display.id());
        }
        Some(gpui_kit::open_window(options, cx, move |w, cx| {
            place_window(w, place, None);
            cx.new(|_| Surface(None))
        }))
    })?;
    request
        .await
        .map_err(|err| eprintln!("[oxpin] 创建截图表面失败: {err}"))
        .ok()
}

fn monitor_settings(
    cx: &mut App,
    config: Arc<RwLock<Config>>,
    deps: Rc<SettingsDeps>,
    events: async_channel::Sender<UiEvent>,
) {
    cx.spawn(async move |cx| {
        #[cfg(windows)]
        let start = Instant::now();
        #[cfg(windows)]
        let mut warmed = None;
        let mut active = false;
        let mut warned = false;
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(if active {
                    120
                } else {
                    650
                }))
                .await;
            let (rules, idle) = {
                let cfg = config.read().unwrap_or_else(|p| p.into_inner());
                (cfg.hotkey_exceptions.clone(), cfg.idle_ocr)
            };
            #[cfg(not(windows))]
            let _ = idle;
            #[cfg(windows)]
            let resident = idle == Some(true);
            #[cfg(windows)]
            if idle != Some(false)
                && !warmed.is_some_and(|full| full || !resident)
                && start.elapsed().as_millis() >= 1800
            {
                // Avoid tying up the capture or UI executors during the cold WinML load.
                warmed = Some(resident);
                let _ = std::thread::Builder::new()
                    .name("oxpin-ocr-prepare".into())
                    .spawn(move || oxpin_ocr::prime(resident));
            }
            if !active && rules.is_empty() {
                continue;
            }
            let exe = if rules.is_empty() {
                String::new()
            } else {
                cx.background_executor()
                    .spawn(async { oxpin_system::hotkey::foreground_exe().unwrap_or_default() })
                    .await
            };
            match (deps.apply_rules)(&rules, &exe) {
                Ok(()) => {
                    active = !rules.is_empty();
                    warned = false;
                }
                Err(err) => {
                    active = true;
                    if !warned {
                        let _ = events
                            .try_send(UiEvent::Error(format!("无法切换快捷键，正在重试 · {err}")));
                        warned = true;
                    }
                }
            }
        }
    })
    .detach()
}

pub fn run(config: Arc<RwLock<Config>>, deps: SettingsDeps, channels: UiChannels) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            // AppKit must have GPUI's application delegate before creating NSStatusItem.
            #[cfg(target_os = "macos")]
            let tray = oxpin_system::Tray::new("OxPin").map_err(|err| {
                let _ = channels
                    .events
                    .try_send(UiEvent::Error(format!("创建菜单栏图标失败: {err}")));
            });
            component::set_locale("zh-CN");
            theme::apply(
                config.read().unwrap_or_else(|p| p.into_inner()).appearance,
                cx,
            );
            // Pay DirectWrite fallback initialization before the first live
            // overlay. No input, desktop pixels or screenshot cache involved.
            #[cfg(windows)]
            cx.text_system().prewarm_fonts(&[
                gpui_kit::font("Microsoft YaHei UI"),
                gpui_kit::font("Segoe UI"),
            ]);
            let deps = Rc::new(deps);
            monitor_settings(cx, config.clone(), deps.clone(), channels.events.clone());
            let mut settings: Option<AnyWindowHandle> = None;
            let mut overlay: Option<WeakEntity<OverlayWindow>> = None;
            let mut pending = false;
            let mut prefetched = None;
            let mut quick_text = false;
            let mut surface = None;
            let mut pins = pin::Manager::default();
            let mut screen_handle: Option<AnyWindowHandle> = None;
            let mut refreshing = false;
            let mut editing = None;
            let _ = channels.events.try_send(UiEvent::Prepare);
            cx.spawn(async move |cx| {
                #[cfg(target_os = "macos")]
                let _tray = tray;
                while let Ok(event) = channels.inbox.recv().await {
                    match event {
                        UiEvent::Long(frame, area, horizontal) => {
                            if let Err(e) = studio::scroll::open(
                                frame,
                                area,
                                horizontal,
                                channels.events.clone(),
                                cx,
                            )
                            .await
                            {
                                let _ = channels.events.try_send(UiEvent::Error(e));
                            }
                        }
                        UiEvent::Models | UiEvent::Translate(..) | UiEvent::Inspect(..) => {
                            let (frame, page, at) = match event {
                                UiEvent::Models => (
                                    oxpin_capture::CaptureFrame {
                                        width: 1,
                                        height: 1,
                                        rgba: vec![255; 4],
                                    },
                                    Page::Models,
                                    None,
                                ),
                                UiEvent::Translate(f, a) => (f, Page::Translate, Some(a)),
                                UiEvent::Inspect(f, p) => (f, p, None),
                                _ => continue,
                            };
                            let cfg = config.read().unwrap_or_else(|p| p.into_inner()).clone();
                            let tx = channels.events.clone();
                            cx.spawn(async move |cx| {
                                if let Err(e) =
                                    insight::open(frame, page, at, cfg, tx.clone(), cx).await
                                {
                                    let _ = tx.try_send(UiEvent::Error(e));
                                }
                            })
                            .detach();
                        }
                        UiEvent::Preview(frame) => {
                            let event = match cx
                                .background_executor()
                                .spawn(async move { oxpin_output::Document::new(frame) })
                                .await
                            {
                                Ok(doc) => UiEvent::Export(doc),
                                Err(e) => UiEvent::Error(e),
                            };
                            let _ = channels.events.try_send(event);
                        }
                        UiEvent::Export(doc) => {
                            let cfg = config.read().unwrap_or_else(|p| p.into_inner()).clone();
                            if let Err(e) = studio::open(doc, cfg, cx).await {
                                let _ = channels.events.try_send(UiEvent::Error(e));
                            }
                        }
                        UiEvent::PinAt(frame, at) => {
                            pins.open(
                                frame,
                                None,
                                Some(at),
                                channels.events.clone(),
                                channels.finish.clone(),
                                cx,
                            )
                            .await;
                        }
                        UiEvent::Pin(frame) => {
                            pins.open(
                                frame,
                                None,
                                None,
                                channels.events.clone(),
                                channels.finish.clone(),
                                cx,
                            )
                            .await;
                        }
                        UiEvent::PinLayers(frame, base, items) => {
                            pins.open(
                                frame,
                                Some((base, items)),
                                None,
                                channels.events.clone(),
                                channels.finish.clone(),
                                cx,
                            )
                            .await;
                        }
                        UiEvent::Pins(action) => pins.command(action, cx),
                        UiEvent::PinClipboard => {
                            if let Some(view) = overlay.as_ref().and_then(WeakEntity::upgrade) {
                                if let Some(handle) = screen_handle {
                                    let _ = handle.update(cx, |_, w, cx| {
                                        view.update(cx, |ov, cx| ov.pin(w, cx))
                                    });
                                }
                            } else if !pending {
                                (channels.load_clipboard)();
                            }
                        }
                        UiEvent::EditPin(image, size, items) => {
                            if pending || overlay.as_ref().and_then(WeakEntity::upgrade).is_some() {
                                continue;
                            }
                            let desktop = oxpin_capture::Screen::bounds();
                            let task = cx.background_executor().spawn(async move {
                                pin::board(image, size, desktop, pin::screen())
                            });
                            if let Some((frame, rect)) = task.await {
                                editing = Some((rect, items));
                                pending = true;
                                quick_text = false;
                                pins.suspend(true, cx);
                                let _ = channels.events.try_send(UiEvent::Frame(
                                    frame,
                                    CaptureTiming {
                                        desktop,
                                        start: Instant::now(),
                                        cursor: None,
                                        capture: Default::default(),
                                    },
                                ));
                            } else {
                                let _ = channels
                                    .events
                                    .try_send(UiEvent::Error("贴图超出桌面可编辑尺寸".into()));
                            }
                        }
                        UiEvent::Refresh => {
                            if !pending
                                && let Some(handle) = screen_handle
                                && let Ok(Some(hwnd)) = handle.update(cx, |_, w, _| native_id(w))
                            {
                                oxpin_system::floating::show(hwnd, false);
                                pending = (channels.capture)(Instant::now());
                                refreshing = pending;
                                if !pending {
                                    oxpin_system::floating::show(hwnd, true);
                                }
                            }
                        }
                        UiEvent::Prepare => {
                            if !pending {
                                pins.suspend(false, cx);
                                screen_handle = None;
                            }
                            // A hidden GPUI surface is safe on Win32, AppKit and X11.
                            // Wayland fullscreen negotiation must follow an explicit action.
                            if !oxpin_capture::is_wayland() && surface.is_none() {
                                surface = prepare(cx, channels.place_overlay).await;
                            }
                        }
                        UiEvent::Quit => {
                            cx.update(|cx| cx.quit());
                            break;
                        }
                        UiEvent::Capture(start) | UiEvent::CaptureText(start) => {
                            if !pending && overlay.as_ref().and_then(WeakEntity::upgrade).is_none()
                            {
                                quick_text = matches!(event, UiEvent::CaptureText(_));
                                if config
                                    .read()
                                    .unwrap_or_else(|p| p.into_inner())
                                    .hide_pins_on_capture
                                {
                                    pins.suspend(true, cx);
                                }
                                pending = (channels.capture)(start);
                                if !pending {
                                    pins.suspend(false, cx);
                                }
                            }
                        }
                        UiEvent::RetrySnap(session) => {
                            if let Some(view) = overlay.as_ref().and_then(WeakEntity::upgrade) {
                                view.update(cx, |ov, _| ov.retry_snap(session));
                            }
                        }
                        UiEvent::Snap {
                            retry,
                            session,
                            at,
                            regions,
                        } => {
                            if retry {
                                let events = channels.events.clone();
                                let pause = cx
                                    .background_executor()
                                    .timer(std::time::Duration::from_millis(75));
                                cx.background_executor()
                                    .spawn(async move {
                                        pause.await;
                                        let _ = events.try_send(UiEvent::RetrySnap(session));
                                    })
                                    .detach();
                            }
                            if pending {
                                // GDI and discovery run concurrently. Retain an early result
                                // for the first visible frame of this exact capture.
                                prefetched = Some((session, at, regions));
                            } else if let Some(view) =
                                overlay.as_ref().and_then(WeakEntity::upgrade)
                            {
                                view.update(cx, |ov, cx| {
                                    if ov.session == session {
                                        ov.set_snap(at, regions, cx);
                                    }
                                });
                            }
                        }
                        UiEvent::Frame(frame, timing) => {
                            pending = false;
                            let early = prefetched
                                .take()
                                .filter(|(start, _, _)| *start == timing.start);
                            let displays = oxpin_capture::Screen::monitors();
                            #[cfg(unix)]
                            if std::env::var_os("OXPIN_METRICS").is_some() {
                                eprintln!(
                                    "[oxpin] monitors={} frame={:?}",
                                    displays.len(),
                                    timing.desktop
                                );
                            }
                            if std::mem::take(&mut refreshing)
                                && let Some(handle) = screen_handle
                                && let Some(view) = overlay.as_ref().and_then(WeakEntity::upgrade)
                            {
                                let _ = handle.update(cx, |_, w, cx| {
                                    let dims = (frame.width, frame.height);
                                    view.update(cx, |ov, cx| {
                                        ov.connect(channels.events.clone(), displays);
                                        ov.replace(frame, timing, w, cx);
                                        if let Some((_, at, regions)) = early {
                                            ov.set_snap(at, regions, cx);
                                        }
                                    });
                                    if !place_window(w, channels.place_overlay, Some(dims)) {
                                        w.remove_window()
                                    }
                                    w.refresh();
                                });
                                continue;
                            }
                            let snap = channels.snap_tx.clone();
                            let finish = channels.finish.clone();
                            let place = channels.place_overlay;
                            if surface.is_none() {
                                surface = prepare(cx, channels.place_overlay).await;
                            }
                            let Some((handle, host)) = surface.take() else {
                                pins.suspend(false, cx);
                                editing = None;
                                let _ = channels
                                    .events
                                    .try_send(UiEvent::Error("无法创建截图窗口".into()));
                                continue;
                            };
                            let events = channels.events.clone();
                            let pin_rect = editing.take();
                            let result = handle.update(cx, |_, window, cx| {
                                let width = frame.width;
                                let height = frame.height;
                                let view = cx.new(|cx| {
                                    cx.on_release(move |_, _| {
                                        let _ = events.try_send(UiEvent::Prepare);
                                    })
                                    .detach();
                                    let mut view =
                                        OverlayWindow::new(frame, finish, snap, timing, window, cx);
                                    view.quick_text = quick_text;
                                    view.magnifier =
                                        config.read().unwrap_or_else(|p| p.into_inner()).magnifier;
                                    view.connect(channels.events.clone(), displays);
                                    if let Some((rect, items)) = pin_rect {
                                        view.start_pin_editor(rect, window, cx);
                                        view.restore_items(items, view.frame_scale(window), cx);
                                    } else if let Some((_, at, regions)) = early {
                                        view.set_snap(at, regions, cx);
                                    }
                                    view
                                });
                                host.update(cx, |host, cx| {
                                    host.0 = Some(view.clone());
                                    cx.notify();
                                });
                                if !place_window(window, place, Some((width, height))) {
                                    window.remove_window();
                                    return None;
                                }
                                window.refresh();
                                Some(view.downgrade())
                            });
                            match result {
                                Ok(Some(view)) => {
                                    overlay = Some(view);
                                    screen_handle = Some(handle);
                                }
                                Ok(None) => {
                                    let _ = channels
                                        .events
                                        .try_send(UiEvent::Error("无法显示截图窗口".into()));
                                }
                                Err(err) => {
                                    let _ = channels
                                        .events
                                        .try_send(UiEvent::Error(format!("显示截图失败 · {err}")));
                                }
                            }
                        }
                        UiEvent::OpenSettings
                        | UiEvent::Error(_)
                        | UiEvent::CaptureFailed(_)
                        | UiEvent::CaptureCancelled => {
                            if matches!(
                                event,
                                UiEvent::CaptureFailed(_) | UiEvent::CaptureCancelled
                            ) {
                                pending = false;
                                if refreshing && let Some(h) = screen_handle {
                                    let _ = h.update(cx, |_, w, _| {
                                        if let Some(id) = native_id(w) {
                                            oxpin_system::floating::show(id, true)
                                        }
                                    });
                                } else {
                                    pins.suspend(false, cx)
                                }
                                refreshing = false;
                                prefetched = None;
                                if matches!(event, UiEvent::CaptureCancelled) {
                                    continue;
                                }
                            }
                            if !settings.is_some_and(|h| {
                                h.update(cx, |_, w, _| w.activate_window()).is_ok()
                            }) {
                                let cfg = config.clone();
                                let deps = deps.clone();
                                let events = channels.events.clone();
                                let opened = cx
                                    .update(|cx| {
                                        gpui_kit::open_window(
                                            SettingsWindow::options(cx),
                                            cx,
                                            move |window, cx| {
                                                cx.new(|cx| {
                                                    SettingsWindow::new(
                                                        cfg, deps, events, window, cx,
                                                    )
                                                })
                                            },
                                        )
                                    })
                                    .await;
                                match opened {
                                    Ok((handle, _)) => settings = Some(handle),
                                    Err(err) => {
                                        eprintln!("[oxpin] 设置窗口打开失败: {err:#}");
                                        continue;
                                    }
                                }
                            }
                            if let (
                                Some(handle),
                                UiEvent::Error(msg) | UiEvent::CaptureFailed(msg),
                            ) = (settings, event)
                            {
                                let _ = handle.update(cx, |_, w, cx| {
                                    w.push_notification(Notification::error(msg), cx)
                                });
                            }
                        }
                    }
                }
            })
            .detach();
        });
}
