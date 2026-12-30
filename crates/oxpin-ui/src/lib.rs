//! Kit 窗口与宿主的事件桥。主线程只消费事件，捕获、UIA 和图片导出均不在此阻塞。
mod overlay;
mod settings;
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
pub use settings::SettingsDeps;
use settings::SettingsWindow;

#[derive(Clone, Copy)]
pub struct CaptureTiming {
    pub start: Instant,
    pub capture: std::time::Duration,
    pub cursor: Option<[i32; 2]>,
}

pub enum UiEvent {
    Prepare,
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
    pub finish: Finish,
    pub place_overlay: PlaceOverlay,
}

/// 只提前创建渲染表面。主屏像素只在用户触发截图后读取，关闭即释放整窗。
struct Surface(Option<Entity<OverlayWindow>>);

impl Render for Surface {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().children(self.0.clone())
    }
}

fn place_window(window: &Window, place: PlaceOverlay, frame: Option<(u32, u32)>) -> bool {
    if let Ok(handle) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Win32(native) = handle.as_raw()
    {
        return place(native.hwnd.get(), frame);
    }
    false
}

async fn prepare(
    cx: &mut AsyncApp,
    place: PlaceOverlay,
) -> Option<(AnyWindowHandle, Entity<Surface>)> {
    let request = cx.update(|cx| {
        let display = cx.primary_display()?;
        let mut options = overlay::overlay_window_options(display.bounds());
        options.display_id = Some(display.id());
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

pub fn run(config: Arc<RwLock<Config>>, deps: SettingsDeps, channels: UiChannels) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            component::set_locale("zh-CN");
            theme::apply(
                config.read().unwrap_or_else(|p| p.into_inner()).appearance,
                cx,
            );
            let deps = Rc::new(deps);
            let mut settings: Option<AnyWindowHandle> = None;
            let mut overlay: Option<WeakEntity<OverlayWindow>> = None;
            let mut pending = false;
            let mut quick_text = false;
            let mut surface = None;
            let _ = channels.events.try_send(UiEvent::Prepare);
            cx.spawn(async move |cx| {
                while let Ok(event) = channels.inbox.recv().await {
                    match event {
                        UiEvent::Prepare => {
                            if surface.is_none() {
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
                                pending = (channels.capture)(start);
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
                                    .timer(std::time::Duration::from_millis(175));
                                cx.background_executor()
                                    .spawn(async move {
                                        pause.await;
                                        let _ = events.try_send(UiEvent::RetrySnap(session));
                                    })
                                    .detach();
                            }
                            if let Some(view) = overlay.as_ref().and_then(WeakEntity::upgrade) {
                                view.update(cx, |ov, cx| {
                                    if ov.session == session {
                                        ov.set_snap(at, regions, cx);
                                    }
                                });
                            }
                        }
                        UiEvent::Frame(frame, timing) => {
                            pending = false;
                            let snap = channels.snap_tx.clone();
                            let finish = channels.finish.clone();
                            let place = channels.place_overlay;
                            if surface.is_none() {
                                surface = prepare(cx, channels.place_overlay).await;
                            }
                            let Some((handle, host)) = surface.take() else {
                                let _ = channels
                                    .events
                                    .try_send(UiEvent::Error("无法创建截图窗口".into()));
                                continue;
                            };
                            let events = channels.events.clone();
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
                                Ok(Some(view)) => overlay = Some(view),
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
                        UiEvent::OpenSettings | UiEvent::Error(_) | UiEvent::CaptureFailed(_) => {
                            if matches!(event, UiEvent::CaptureFailed(_)) {
                                pending = false;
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
