//! 隐藏窗口的 Direct3D 读回测试。底图来自 Kit 设置页，完全不访问用户桌面。
use super::{
    Annotation, Arc, BgraFrame, CaptureTiming, Instant, OverlayWindow, SelRect, SnapRect, Stroke,
    Style, Tool, canvas, theme,
};
use crate::{SettingsDeps, SettingsWindow};
use gpui_kit::{
    App, AppContext, Context, Entity, IntoElement, MouseDownEvent, MouseUpEvent, ParentElement,
    QuitMode, Render, Styled, Window, WindowOptions, div, point, px, rgb,
};

// Windows 隐藏窗口首次读回的交换链可能大于请求尺寸，固定设置视图的布局边界。
struct SettingsFixture(Entity<SettingsWindow>);
impl Render for SettingsFixture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(rgb(0x758594))
            .child(div().w(px(906.)).h(px(634.)).child(self.0.clone()))
    }
}
use oxpin_config::{Appearance, Config};
use std::{rc::Rc, sync::RwLock};

fn hidden(cx: &App) -> WindowOptions {
    WindowOptions {
        show: false,
        focus: false,
        ..SettingsWindow::options(cx)
    }
}

fn draw(w: &mut Window, cx: &mut App) -> image::RgbaImage {
    w.refresh();
    w.draw(cx).clear(cx);
    w.render_to_image().expect("需要 D3D11 离屏渲染支持")
}

fn save(name: &str, image: &image::RgbaImage, scale: f32) {
    if let Some(dir) = std::env::var_os("OXPIN_PREVIEW_DIR") {
        let path = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&path).unwrap();
        let preview_w = if name == "ocr" { 1340. } else { 906. };
        let width = ((preview_w * scale).round() as u32).min(image.width());
        let height = ((634. * scale).round() as u32).min(image.height());
        image::imageops::crop_imm(image, 0, 0, width, height)
            .to_image()
            .save(path.join(format!("{name}.png")))
            .unwrap();
    }
}

#[test]
#[ignore = "需要 Windows D3D11，使用 --features offscreen 单独运行"]
fn render_offscreen() {
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let finished = done.clone();
    gpui_kit::application()
        .with_quit_mode(QuitMode::Explicit)
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            gpui_kit::component::set_locale("zh-CN");
            theme::apply(Appearance::Dark, cx);
            let settings = gpui_kit::open_window(hidden(cx), cx, |w, cx| {
                let deps = Rc::new(SettingsDeps {
                    register: Box::new(|_| Ok(())),
                    text_hotkey: Some("Ctrl+Alt+T"),
                    autostart_enabled: || Ok(false),
                    autostart_set: |_| Ok(()),
                });
                let cfg = Config {
                    hotkey_capture: "Ctrl+Alt+O".to_owned(),
                    appearance: Appearance::Dark,
                    ..Default::default()
                };
                let (tx, _) = async_channel::unbounded();
                let page =
                    cx.new(|cx| SettingsWindow::new(Arc::new(RwLock::new(cfg)), deps, tx, w, cx));
                cx.new(|_| SettingsFixture(page))
            });
            cx.spawn(async move |cx| {
                let (settings, _) = settings.await.unwrap();
                let source = settings
                    .update(cx, |_, w, cx| {
                        let scale = w.scale_factor();
                        save("settings-dark", &draw(w, cx), scale);
                        theme::apply(Appearance::Light, cx);
                        let source = draw(w, cx);
                        save("settings", &source, scale);
                        source
                    })
                    .unwrap();
                let (width, height) = source.dimensions();
                let mut pixels = source.clone().into_raw();
                for p in pixels.as_chunks_mut::<4>().0 {
                    p.swap(0, 2);
                }
                let (export, rx) = std::sync::mpsc::channel();
                let shot = cx
                    .update(|cx| {
                        gpui_kit::open_window(hidden(cx), cx, move |w, cx| {
                            let (tx, _) = async_channel::bounded(1);
                            cx.new(|cx| {
                                OverlayWindow::new(
                                    BgraFrame {
                                        width,
                                        height,
                                        pixels,
                                    },
                                    Arc::new(move |selection| {
                                        export.send(selection).unwrap();
                                    }),
                                    tx,
                                    CaptureTiming {
                                        start: Instant::now(),
                                        capture: Default::default(),
                                        cursor: None,
                                    },
                                    w,
                                    cx,
                                )
                            })
                        })
                    })
                    .await
                    .unwrap();
                let (handle, view) = shot;
                handle
                    .update(cx, |_, w, cx| {
                        let scale = w.scale_factor();
                        let freeze = draw(w, cx);
                        assert_eq!(freeze.dimensions(), source.dimensions());
                        let mismatch = freeze
                            .pixels()
                            .zip(source.pixels())
                            .filter(|(p, q)| p != q)
                            .count();
                        eprintln!("frozen pixels={} mismatched={mismatch}", width * height);
                        assert_eq!(mismatch, 0);
                        let region = |x: f32, y: f32, w: f32, h: f32| SnapRect {
                            x: (x * scale).round() as i32,
                            y: (y * scale).round() as i32,
                            w: (w * scale).round() as i32,
                            h: (h * scale).round() as i32,
                        };
                        view.update(cx, |ov, cx| {
                            let at = [(540. * scale) as i32, (170. * scale) as i32];
                            ov.picker.requested = Some(at);
                            ov.set_snap(
                                at,
                                vec![
                                    region(218., 130., 674., 76.),
                                    region(204., 33., 702., 600.),
                                    region(0., 0., 906., 634.),
                                ],
                                cx,
                            );
                        });
                        let hover = draw(w, cx);
                        save("snap", &hover, scale);
                        assert_ne!(hover, freeze);
                        let r = SelRect::from_two((212., 88.), (896., 410.));
                        view.update(cx, |ov, cx| {
                            // 只调用视图内部状态转换，不发送系统输入。
                            let target = point(px(540.), px(170.));
                            ov.on_down(
                                &MouseDownEvent {
                                    position: target,
                                    ..Default::default()
                                },
                                w,
                                cx,
                            );
                            ov.on_up(
                                &MouseUpEvent {
                                    position: target,
                                    ..Default::default()
                                },
                                w,
                                cx,
                            );
                            let card = region(218., 130., 674., 76.);
                            assert_eq!(
                                ov.selection.unwrap().to_physical(scale, width, height),
                                (card.x, card.y, card.w as u32, card.h as u32)
                            );
                            // 在选区外快速点击，验证延迟到达的吸附结果也能选中控件。
                            let next = point(px(350.), px(307.));
                            ov.on_down(
                                &MouseDownEvent {
                                    position: next,
                                    ..Default::default()
                                },
                                w,
                                cx,
                            );
                            ov.on_up(
                                &MouseUpEvent {
                                    position: next,
                                    ..Default::default()
                                },
                                w,
                                cx,
                            );
                            assert!(ov.selection.is_none());
                            let at = ov.picker.requested.unwrap();
                            let row = region(218., 266., 674., 64.);
                            ov.set_snap(at, vec![row], cx);
                            assert_eq!(ov.selection, Some(row.rect(scale)));
                            ov.on_down(
                                &MouseDownEvent {
                                    position: point(px(r.x0), px(r.y0)),
                                    ..Default::default()
                                },
                                w,
                                cx,
                            );
                            ov.on_up(
                                &MouseUpEvent {
                                    position: point(px(r.x1), px(r.y1)),
                                    ..Default::default()
                                },
                                w,
                                cx,
                            );
                            assert_eq!(
                                ov.selection.unwrap().to_physical(scale, width, height),
                                r.to_physical(scale, width, height)
                            );
                        });
                        let selected = draw(w, cx);
                        let (x, y, bw, bh) = r.to_physical(scale, width, height);
                        let mut verified = 0;
                        for (i, j, p) in source.enumerate_pixels() {
                            let inside = i >= x as u32
                                && i < x as u32 + bw
                                && j >= y as u32
                                && j < y as u32 + bh;
                            if inside || i < (180. * scale) as u32 || j > (520. * scale) as u32 {
                                assert_eq!(
                                    selected.get_pixel(i, j),
                                    p,
                                    "框选时颜色变化 ({i}, {j})"
                                );
                                verified += 1;
                            }
                            if j < (90. * scale) as u32
                                || j > (212. * scale) as u32
                                || i < (210. * scale) as u32
                            {
                                assert_eq!(hover.get_pixel(i, j), p, "吸附时颜色变化 ({i}, {j})");
                            }
                        }
                        eprintln!("selected and surrounding pixels verified={verified}");
                        view.update(cx, |ov, cx| {
                            let local = |x: f32, y: f32| [(x - r.x0) * scale, (y - r.y0) * scale];
                            for (id, tool, points) in [
                                (
                                    0,
                                    Tool::Rectangle,
                                    vec![local(279., 142.), local(450., 195.)],
                                ),
                                (1, Tool::Arrow, vec![local(615., 226.), local(778., 170.)]),
                            ] {
                                let item = Annotation {
                                    id,
                                    tool,
                                    style: Style {
                                        width: 4. * scale,
                                        color: [255, 77, 79, 255],
                                    },
                                    points,
                                };
                                ov.strokes.push(Stroke {
                                    painted: canvas::build(&item, r, scale),
                                    item,
                                });
                            }
                            ov.refresh_undo(cx);
                            cx.notify();
                        });
                        save("markup", &draw(w, cx), scale);
                        if std::env::var_os("OXPIN_TEST_OCR").is_some() {
                            view.update(cx, |ov, cx| ov.read_text(false, w, cx));
                        }
                    })
                    .unwrap();
                if std::env::var_os("OXPIN_TEST_OCR").is_some() {
                    for _ in 0..120 {
                        let reading = view.read_with(cx, |ov, _| {
                            matches!(ov.ocr, Some(super::ocr::Panel::Reading { .. }))
                        });
                        if !reading {
                            break;
                        }
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(50))
                            .await;
                    }
                    handle
                        .update(cx, |_, w, cx| {
                            let scale = w.scale_factor();
                            save("ocr", &draw(w, cx), scale);
                            view.update(cx, |ov, cx| {
                                match &ov.ocr {
                                    Some(super::ocr::Panel::Ready(text)) => {
                                        let value = text.read(cx).value();
                                        eprintln!(
                                            "OCR panel received {} characters",
                                            value.chars().count()
                                        );
                                        assert!(value.chars().count() > 8);
                                    }
                                    Some(super::ocr::Panel::Error(e)) => {
                                        panic!("离屏 OCR 失败 {e}")
                                    }
                                    _ => panic!("离屏 OCR 超时"),
                                }
                                ov.dismiss_text(w, cx);
                            });
                        })
                        .unwrap();
                }
                handle
                    .update(cx, |_, w, cx| {
                        let (x, y, bw, bh) = view.read(cx).selection.unwrap().to_physical(
                            w.scale_factor(),
                            width,
                            height,
                        );
                        view.update(cx, |ov, _| {
                            ov.strokes.clear();
                            ov.finish(super::FinishAction::Copy, w);
                        });
                        let crop = rx.try_recv().unwrap().crop().unwrap();
                        let expected =
                            image::imageops::crop_imm(&source, x as u32, y as u32, bw, bh)
                                .to_image();
                        assert_eq!(crop.rgba.len(), expected.as_raw().len());
                        assert!(crop.rgba == *expected.as_raw(), "导出不应包含边框或蒙层");
                        eprintln!("exported pixels={} exact", bw * bh);
                    })
                    .unwrap();
                settings.update(cx, |_, w, _| w.remove_window()).unwrap();
                finished.store(true, std::sync::atomic::Ordering::Release);
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    assert!(done.load(std::sync::atomic::Ordering::Acquire));
}
