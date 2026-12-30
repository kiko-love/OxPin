//! 使用合成背景，测量更新画笔、构建场景和 D3D11 整帧读回的总耗时。
use super::{Annotation, BgraFrame, CaptureTiming, OverlayWindow, SelRect, Style, Tool, Tools};
use gpui_kit::{App, AppContext, QuitMode, WindowOptions, point, px};
use std::{sync::Arc, time::Instant};

#[test]
#[ignore = "需要 D3D11，以 release 和 offscreen 功能单独运行"]
fn continuous_annotation_frames() {
    gpui_kit::application()
        .with_quit_mode(QuitMode::Explicit)
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            let options = WindowOptions {
                show: false,
                focus: false,
                ..crate::SettingsWindow::options(cx)
            };
            let opened = gpui_kit::open_window(options, cx, move |window, cx| {
                let scale = window.scale_factor();
                let width = (f32::from(window.viewport_size().width) * scale).round() as u32;
                let height = (f32::from(window.viewport_size().height) * scale).round() as u32;
                eprintln!("surface={width}x{height}");
                let frame = BgraFrame {
                    width,
                    height,
                    pixels: [52, 46, 42, 255].repeat(width as usize * height as usize),
                };
                let (tx, _) = async_channel::bounded(1);
                cx.new(|cx| {
                    let mut ov = OverlayWindow::new(
                        frame,
                        Arc::new(|_| {}),
                        tx,
                        CaptureTiming {
                            start: Instant::now(),
                            capture: Default::default(),
                            cursor: None,
                        },
                        window,
                        cx,
                    );
                    ov.selection = Some(SelRect::from_two(
                        (100., 100.),
                        (width as f32 / scale - 100., height as f32 / scale - 180.),
                    ));
                    let owner = cx.weak_entity();
                    ov.tools = Some(cx.new(|cx| Tools::new(owner, window, cx)));
                    ov.active = Some(Annotation {
                        id: 1,
                        tool: Tool::Pen,
                        style: Style {
                            width: 5.,
                            color: [255, 122, 0, 255],
                        },
                        points: Vec::new(),
                    });
                    ov
                })
            });
            cx.spawn(async move |cx| {
                let (handle, view) = opened.await.unwrap();
                let mut times = Vec::with_capacity(120);
                // 不可见的 Windows 窗口没有常规帧回调。显式渲染并读回，确保 GPU 已完成。
                for i in 0..132 {
                    let start = Instant::now();
                    let size = handle
                        .update(cx, |_, window, cx| {
                            view.update(cx, |ov, cx| {
                                let r = ov.selection.unwrap();
                                let x = r.x0 + r.width() * (0.1 + 0.8 * i as f32 / 132.);
                                let y = r.y0 + r.height() * (0.5 + 0.25 * (i as f32 / 8.).sin());
                                ov.sample(point(px(x), px(y)), window.scale_factor(), true);
                                cx.notify();
                            });
                            window.refresh();
                            window.draw(cx).clear(cx);
                            window.render_to_image().unwrap().dimensions()
                        })
                        .unwrap();
                    assert!(size.0 >= 640 && size.1 >= 400, "离屏渲染表面过小 {size:?}");
                    if i >= 12 {
                        times.push(start.elapsed().as_micros());
                    }
                    if i == 131 {
                        times.sort_unstable();
                        eprintln!(
                            "offscreen={size:?} frames={} median={}us p95={}us max={}us",
                            times.len(),
                            (times[59] + times[60]) / 2,
                            times[113],
                            times[119]
                        );
                    }
                }
                handle.update(cx, |_, w, _| w.remove_window()).unwrap();
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
}

/// 不注册热键、不显示覆盖层、不写入文件。只返回尺寸和时间，不保留主屏内容。
#[test]
#[ignore = "读取真实主屏，需在有图形会话的 Windows 上单独运行"]
fn capture_to_hidden_frame() {
    gpui_kit::application()
        .with_quit_mode(QuitMode::Explicit)
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            cx.spawn(async move |cx| {
                let mut times = Vec::with_capacity(30);
                for i in 0..33 {
                    // 使用与主程序相同的物理尺寸校准。只允许隐藏态，绝不调用显示分支。
                    let (handle, host) = crate::prepare(cx, |hwnd, _| {
                        oxpin_system::window_topmost::place_overlay(hwnd, None)
                    })
                    .await
                    .unwrap();
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(85))
                        .await;
                    let start = Instant::now();
                    let frame = cx
                        .background_executor()
                        .spawn(async { oxpin_capture::best_backend().capture_preview().unwrap() })
                        .await;
                    let capture = start.elapsed();
                    let dims = (frame.width, frame.height);
                    let size = handle
                        .update(cx, |_, w, cx| {
                            let (tx, _) = async_channel::bounded(1);
                            let view = cx.new(|cx| {
                                OverlayWindow::new(
                                    frame,
                                    Arc::new(|_| {}),
                                    tx,
                                    CaptureTiming {
                                        start,
                                        capture,
                                        cursor: None,
                                    },
                                    w,
                                    cx,
                                )
                            });
                            host.update(cx, |s, cx| {
                                s.0 = Some(view);
                                cx.notify();
                            });
                            w.refresh();
                            w.draw(cx).clear(cx);
                            w.render_to_image().unwrap().dimensions()
                        })
                        .unwrap();
                    let elapsed = start.elapsed().as_micros();
                    handle.update(cx, |_, w, _| w.remove_window()).unwrap();
                    assert_eq!(size, dims);
                    if i == 0 {
                        eprintln!("surface={size:?} cold={elapsed}us");
                    }
                    if i >= 3 {
                        times.push(elapsed);
                    }
                }
                times.sort_unstable();
                eprintln!(
                    "capture-through-readback n={} median={}us p95={}us",
                    times.len(),
                    (times[14] + times[15]) / 2,
                    times[28]
                );
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
}
