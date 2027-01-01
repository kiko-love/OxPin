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
        window_min_size: Some(gpui_kit::size(px(906.), px(634.))),
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            point(px(0.), px(0.)),
            gpui_kit::size(px(960.), px(680.)),
        ))),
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
                    apply_rules: Box::new(|_, _| Ok(())),
                    pin_hotkey: true,
                    hide_hotkey: true,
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
                                        desktop: Default::default(),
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
                        let right = (width as f32 / scale - 10.).min(896.);
                        let r = SelRect::from_two((212., 88.), (right, 410.));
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
                            // A control can extend past the right edge of a small D3D surface.
                            let mut card = region(218., 130., 674., 76.);
                            card.w = card.w.min(width as i32 - card.x);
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
                            // A provisional document result must not consume the click.
                            ov.set_snap(at, Vec::new(), cx);
                            assert!(ov.selection.is_none());
                            // A slow first UIA query must still resolve the same click.
                            ov.pending_click.as_mut().unwrap().0 -=
                                std::time::Duration::from_millis(270);
                            let mut row = region(218., 266., 674., 64.);
                            ov.set_snap(at, vec![row], cx);
                            row.w = row.w.min(width as i32 - row.x);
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
                                    position: point(px(r.x1 - 1. / scale), px(r.y1 - 1. / scale)),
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
                        save("selection", &selected, scale);
                        let (x, y, bw, bh) = r.to_physical(scale, width, height);
                        // A narrow surface pushes the toolbar into the left margin.
                        // Check the whole selection and all exposed background below
                        // and to the left, independently of the toolbar's placement.
                        let ov = view.read(cx);
                        let (tx, ty, tw, th) = super::toolbar::position(
                            r,
                            ov.selection_viewport(r, scale),
                            ov.edit.release.map(|p| p.map(|v| v as f32 / scale)),
                        );
                        let bar =
                            SelRect::from_two((tx - 12., ty - 12.), (tx + tw + 12., ty + th + 12.));
                        let mut verified = 0;
                        for (i, j, p) in source.enumerate_pixels() {
                            let inside = i >= x as u32
                                && i < x as u32 + bw
                                && j >= y as u32
                                && j < y as u32 + bh;
                            let (u, v) = (i as f32 / scale, j as f32 / scale);
                            let surrounding = u < r.x0 - 32. || v > r.y1 + 16.;
                            if inside || (surrounding && !bar.contains(u, v)) {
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
                        assert!(verified > bw * bh);
                        eprintln!("selected and surrounding pixels verified={verified}");
                        view.update(cx, |ov, cx| {
                            let local = |x: f32, y: f32| [(x - r.x0) * scale, (y - r.y0) * scale];
                            for (id, tool, points) in [
                                (
                                    0,
                                    Tool::Rectangle,
                                    vec![local(279., 142.), local(450., 195.)],
                                ),
                                (
                                    1,
                                    Tool::Arrow,
                                    vec![local(615., 226.), local(right.min(778.), 170.)],
                                ),
                            ] {
                                let item = Annotation {
                                    label: String::new(),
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

/// Drives only the view model hosted in a non-activating, hidden D3D window.
/// All coordinates in this fixture are physical pixels. No OS input is sent.
#[test]
#[ignore = "需要 Windows D3D11 离屏表面"]
fn editor_interactions() {
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = done.clone();
    gpui_kit::application()
        .with_quit_mode(QuitMode::Explicit)
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            theme::apply(Appearance::Dark, cx);
            let (export, rx) = std::sync::mpsc::channel();
            let request = gpui_kit::open_window(hidden(cx), cx, move |w, cx| {
                let s = w.scale_factor();
                let width = (f32::from(w.viewport_size().width) * s).round() as u32;
                let height = (f32::from(w.viewport_size().height) * s).round() as u32;
                let mut source =
                    image::RgbaImage::from_pixel(width, height, image::Rgba([34, 38, 48, 255]));
                if let Some(path) = std::env::var_os("OXPIN_SAMPLE_PNG") {
                    let sample = image::open(path).unwrap().to_rgba8();
                    image::imageops::overlay(&mut source, &sample, 0, 0);
                }
                let mut pixels = source.into_raw();
                for p in pixels.as_chunks_mut::<4>().0 {
                    p.swap(0, 2)
                }
                let (snap, _) = async_channel::bounded(1);
                cx.new(|cx| {
                    OverlayWindow::new(
                        BgraFrame {
                            width,
                            height,
                            pixels,
                        },
                        Arc::new(move |s| export.send(s).unwrap()),
                        snap,
                        CaptureTiming {
                            desktop: oxpin_capture::Screen {
                                x: -320,
                                y: -90,
                                w: width as i32,
                                h: height as i32,
                            },
                            start: Instant::now(),
                            capture: Default::default(),
                            cursor: None,
                        },
                        w,
                        cx,
                    )
                })
            });
            cx.spawn(async move |cx| {
                let (handle, view) = request.await.unwrap();
                handle
                    .update(cx, |_, w, cx| {
                        let s = w.scale_factor();
                        let pos = |x: i32, y: i32| point(px(x as f32 / s), px(y as f32 / s));
                        // Dragging through logical coordinates at 150% DPI can
                        // introduce a few f32 ULPs. The exported raster must
                        // still match the preview byte for byte below.
                        let check_point = |actual: [f32; 2], expected: [f32; 2]| {
                            for (a, b) in actual.into_iter().zip(expected) {
                                assert!((a - b).abs() < 0.001, "{actual:?} vs {expected:?}");
                            }
                        };
                        let click = |ov: &mut OverlayWindow,
                                     w: &mut Window,
                                     cx: &mut Context<OverlayWindow>,
                                     a: [i32; 2],
                                     b: [i32; 2]| {
                            ov.on_down(
                                &MouseDownEvent {
                                    position: pos(a[0], a[1]),
                                    ..Default::default()
                                },
                                w,
                                cx,
                            );
                            ov.on_up(
                                &MouseUpEvent {
                                    position: pos(b[0], b[1]),
                                    ..Default::default()
                                },
                                w,
                                cx,
                            );
                        };
                        let key = |ov: &mut OverlayWindow,
                                   w: &mut Window,
                                   cx: &mut Context<OverlayWindow>,
                                   k: &'static str| {
                            ov.on_key(&gpui_kit::Keystroke::parse(k).unwrap(), w, cx)
                        };
                        view.update(cx, |ov, cx| {
                            let a = [-100, 98];
                            ov.picker.requested = Some([220, 188]);
                            ov.set_snap(
                                a,
                                vec![
                                    SnapRect {
                                        x: -210,
                                        y: 40,
                                        w: 304,
                                        h: 112,
                                    },
                                    SnapRect {
                                        x: -320,
                                        y: -90,
                                        w: 880,
                                        h: 540,
                                    },
                                ],
                                cx,
                            );
                            assert_eq!(ov.picker.current().unwrap().x, 110);
                            key(ov, w, cx, "tab");
                            assert_eq!(ov.picker.current().unwrap().w, 880);
                            key(ov, w, cx, "tab");
                            ov.edit.cursor = Some([270, 187]);
                            cx.notify();
                        });
                        save("magnifier", &draw(w, cx), s);
                        view.update(cx, |ov, cx| {
                            click(ov, w, cx, [120, 80], [580, 360]);
                            key(ov, w, cx, "right");
                            key(ov, w, cx, "ctrl-down");
                            key(ov, w, cx, "shift-left");
                            let r = ov.selected_rect(s).unwrap();
                            assert_eq!((r.x, r.y, r.w, r.h), (122, 80, 460, 282));
                            ov.edit.precise = true;
                            for k in ["4", "0", "0", "x", "2", "4", "0", "enter"] {
                                key(ov, w, cx, k)
                            }
                            assert_eq!(ov.selected_rect(s).unwrap().w, 400);
                            ov.remember(s);
                            click(ov, w, cx, [130, 126], [144, 156]);
                            assert_eq!(ov.selected_rect(s).unwrap().x, 136);
                            key(ov, w, cx, "r");
                            assert_eq!(ov.selected_rect(s).unwrap().x, 122);
                            key(ov, w, cx, "a");
                            click(ov, w, cx, [220, 160], [275, 196]);
                            check_point(ov.strokes[0].item.points[0], [98., 80.]);
                            click(ov, w, cx, [122, 80], [110, 62]);
                            check_point(ov.strokes[0].item.points[0], [110., 98.]);
                            click(ov, w, cx, [0, 1], [0, 1]);
                            assert_eq!(ov.strokes.len(), 1);
                            key(ov, w, cx, "v");
                            click(ov, w, cx, [275, 196], [277, 204]);
                            check_point(ov.strokes[0].item.points[1], [167., 142.]);
                            key(ov, w, cx, "ctrl-d");
                            assert_eq!(ov.strokes.len(), 2);
                            key(ov, w, cx, "ctrl-z");
                            assert_eq!(ov.strokes.len(), 1);
                            key(ov, w, cx, "ctrl-y");
                            assert_eq!(ov.strokes.len(), 2);
                            click(ov, w, cx, [110, 62], [98, 52]);
                            key(ov, w, cx, "ctrl-z");
                            check_point(ov.strokes[0].item.points[0], [122., 108.]);
                            key(ov, w, cx, "ctrl-y");
                            check_point(ov.strokes[1].item.points[0], [132., 118.]);
                            key(ov, w, cx, "n");
                            click(ov, w, cx, [203, 123], [203, 123]);
                            assert_eq!(ov.strokes.last().unwrap().item.label, "1");
                            key(ov, w, cx, "t");
                            click(ov, w, cx, [170, 183], [170, 183]);
                            assert!(ov.edit.draft.is_some());
                            key(ov, w, cx, "escape");
                            assert!(ov.edit.draft.is_none());
                            let r = SnapRect {
                                x: 48,
                                y: 120,
                                w: 1488.min(ov.size.0 as i32 - 96),
                                h: 532.min(ov.size.1 as i32 - 165),
                            };
                            ov.select(r.rect(s), s, cx);
                            // Map the reference artwork and pixel probe to the same selection.
                            let project =
                                |[x, y]: [f32; 2]| [x * r.w as f32 / 1488., y * r.h as f32 / 532.];
                            let annotation =
                                |tool: Tool,
                                 pts: Vec<[f32; 2]>,
                                 label: &str,
                                 color: [u8; 4],
                                 width: f32| Annotation {
                                    tool,
                                    id: 0,
                                    label: label.to_owned(),
                                    points: pts.into_iter().map(project).collect(),
                                    style: Style { width, color },
                                };
                            let red = [255, 86, 79, 255];
                            ov.restore_items(
                                vec![
                                    annotation(
                                        Tool::Highlighter,
                                        vec![[110., 391.], [364., 391.]],
                                        "",
                                        [255, 191, 23, 255],
                                        8.,
                                    ),
                                    annotation(
                                        Tool::Rectangle,
                                        vec![[936., 348.], [1132., 417.]],
                                        "",
                                        red,
                                        4.,
                                    ),
                                    annotation(
                                        Tool::Arrow,
                                        vec![[795., 451.], [924., 405.]],
                                        "",
                                        red,
                                        5.,
                                    ),
                                    annotation(Tool::Number, vec![[529., 382.]], "1", red, 6.),
                                    annotation(
                                        Tool::Text,
                                        vec![[570., 363.]],
                                        "发布前再核对一次",
                                        [255, 211, 112, 255],
                                        6.,
                                    ),
                                    annotation(
                                        Tool::Redact,
                                        vec![[1205., 165.], [1250., 190.]],
                                        "",
                                        red,
                                        4.,
                                    ),
                                ],
                                s,
                                cx,
                            );
                            let [px, py] = project([1220., 172.]);
                            assert_eq!(
                                ov.pixel(r.x + px as i32, r.y + py as i32, s),
                                Some(0x161b23)
                            );
                            ov.strokes.pop();
                            ov.changed(s, cx);
                        });
                    })
                    .unwrap();
                for _ in 0..100 {
                    if cx.update(|cx| view.read(cx).edit.bitmap.is_some()) {
                        break;
                    }
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(20))
                        .await;
                }
                handle
                    .update(cx, |_, w, cx| {
                        let image = draw(w, cx);
                        if let Some(dir) = std::env::var_os("OXPIN_PREVIEW_DIR") {
                            image::imageops::crop_imm(
                                &image,
                                0,
                                0,
                                1584.min(image.width()),
                                800.min(image.height()),
                            )
                            .to_image()
                            .save(std::path::PathBuf::from(dir).join("editor.png"))
                            .unwrap();
                        }
                        let raster = view.read(cx).edit.bitmap.clone().unwrap();
                        view.update(cx, |ov, cx| ov.pin(w, cx));
                        let selection = rx.try_recv().unwrap();
                        assert_eq!(selection.action, super::FinishAction::Pin);
                        let mut out = selection.crop().unwrap();
                        oxpin_annotate::compose(
                            &mut out.rgba,
                            out.width,
                            out.height,
                            &selection.annotations,
                        );
                        for p in out.rgba.as_chunks_mut::<4>().0 {
                            p.swap(0, 2)
                        }
                        assert!(
                            out.rgba == raster.as_bytes(0).unwrap(),
                            "preview differs from exported pin"
                        );
                        eprintln!(
                            "v0.2 editor preview/export match: {} pixels",
                            out.width * out.height
                        );
                    })
                    .unwrap();
                flag.store(true, std::sync::atomic::Ordering::Release);
                cx.update(|cx| cx.quit());
            })
            .detach()
        });
    assert!(done.load(std::sync::atomic::Ordering::Acquire));
}
