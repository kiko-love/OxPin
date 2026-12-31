//! Output preview uses only composed pixels, with no access to the original desktop.
pub(super) mod scroll;
use crate::image_from_rgba;
use gpui_kit::{
    assets::IconName as Glyph,
    component::{
        ActiveTheme, Icon, Selectable, Sizable, StyledExt, TitleBar,
        button::{Button, ButtonVariants},
        h_flex, v_flex,
    },
    *,
};
use oxpin_capture::CaptureFrame;
use oxpin_config::Config;
use oxpin_output::{Document, Format, encode};
use std::{
    io::{self, Write},
    sync::Arc,
    time::Duration,
};

pub(super) async fn open(doc: Document, config: Config, cx: &mut AsyncApp) -> Result<(), String> {
    let source = doc.clone();
    let original = cx
        .background_executor()
        .spawn(async move { image_from_rgba(source.preview(2048)) })
        .await;
    let request = cx.update(|cx| {
        let mut title = TitleBar::title_bar_options();
        title.title = Some("OxPin · 导出预览".into());
        let opt = WindowOptions {
            titlebar: Some(title),
            show: false,
            focus: false,
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(844.), px(584.)),
                cx,
            ))),
            window_min_size: Some(size(px(640.), px(440.))),
            ..TitleBar::window_options()
        };
        gpui_kit::open_window(opt, cx, move |w, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                w.focus(&focus, cx);
                let mut view = Studio {
                    doc,
                    config,
                    focus,
                    original,
                    encoded: None,
                    format: Format::Png,
                    quality: 90,
                    breaks: vec![],
                    zoom: 1.,
                    compare: false,
                    measurement: None,
                    stats: String::new(),
                    status: String::new(),
                    saving: false,
                };
                view.measure(cx);
                view
            })
        })
    });
    let (handle, view) = request.await.map_err(|e| e.to_string())?;
    handle
        .update(cx, |_, w, cx| {
            if let Some(id) = crate::native_id(w) {
                oxpin_system::floating::show(id, true);
                if std::env::var_os("OXPIN_METRICS").is_some() {
                    eprintln!(
                        "[oxpin] export-view={:?}",
                        oxpin_system::floating::bounds(id)
                    );
                }
            }
            w.activate_window();
            w.focus(&view.read(cx).focus.clone(), cx);
            w.refresh();
        })
        .map_err(|e| e.to_string())
}

struct Studio {
    doc: Document,
    config: Config,
    focus: FocusHandle,
    original: Arc<RenderImage>,
    encoded: Option<Arc<RenderImage>>,
    format: Format,
    quality: u8,
    breaks: Vec<u32>,
    zoom: f32,
    compare: bool,
    measurement: Option<Task<()>>,
    stats: String,
    status: String,
    saving: bool,
}
struct Meter(usize);
impl Write for Meter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0 += buf.len();
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn simulate(
    doc: &Document,
    format: Format,
    breaks: &[u32],
) -> Result<(usize, Option<Arc<RenderImage>>), String> {
    if matches!(format, Format::Jpeg(_)) {
        let mut bytes = Vec::new();
        encode(doc, format, breaks, &mut bytes)?;
        let img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
        let img = if img.width().max(img.height()) > 2048 {
            img.thumbnail(2048, 2048)
        } else {
            img
        }
        .into_rgba8();
        let (width, height) = img.dimensions();
        Ok((
            bytes.len(),
            Some(image_from_rgba(CaptureFrame {
                width,
                height,
                rgba: img.into_raw(),
            })),
        ))
    } else {
        let mut counter = Meter(0);
        encode(doc, format, breaks, &mut counter)?;
        Ok((counter.0, None))
    }
}

fn save(doc: &Document, config: &Config, format: Format, breaks: &[u32]) -> Result<String, String> {
    let dir = config
        .save_dir
        .clone()
        .or_else(|| dirs::picture_dir().map(|dir| dir.join("OxPin")))
        .ok_or("请选择保存目录")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stem = oxpin_config::render_filename(&config.save_filename_template);
    let ext = format.extension();
    for i in 0..10000 {
        let file = if i == 0 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem} ({i}).{ext}")
        };
        let path = dir.join(&file);
        let mut out = match std::fs::File::create_new(&path) {
            Ok(f) => io::BufWriter::new(f),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        };
        let result = encode(doc, format, breaks, &mut out).and_then(|_| {
            out.flush()
                .and_then(|_| out.get_ref().sync_all())
                .map_err(|e| e.to_string())
        });
        drop(out);
        if let Err(e) = result {
            let _ = std::fs::remove_file(path);
            return Err(format!("导出失败，请检查磁盘空间 · {e}"));
        }
        return Ok(format!("已保存至 {}", path.display()));
    }
    Err("同名文件过多，请更换文件名模板".into())
}

impl Studio {
    fn measure(&mut self, cx: &mut Context<Self>) {
        self.encoded = None;
        self.stats = "正在计算大小…".into();
        let (doc, f, breaks) = (self.doc.clone(), self.format, self.breaks.clone());
        self.measurement = Some(cx.spawn(async move |view, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(140))
                .await;
            let res = cx
                .background_executor()
                .spawn(async move { simulate(&doc, f, &breaks) })
                .await;
            let _ = view.update(cx, |v, cx| {
                v.stats = match res {
                    Ok((n, img)) => {
                        v.encoded = img;
                        format!("{:.1} KB  ·  {} 字节", n as f64 / 1024., n)
                    }
                    Err(err) => err,
                };
                cx.notify();
            });
        }));
        cx.notify()
    }
    fn action(&mut self, key: &str, w: &mut Window, cx: &mut Context<Self>) {
        let (_, h) = self.doc.size();
        match key {
            "escape" => w.remove_window(),
            "plus" | "=" => self.zoom = (self.zoom * 1.5).min(12.),
            "minus" | "-" => self.zoom = (self.zoom / 1.5).max(1.),
            "fit" | "0" => self.zoom = 1.,
            "compare" | "space" => self.compare = !self.compare,
            "save" | "enter" | "copy" if !self.saving => {
                let copy = key == "copy";
                self.saving = true;
                self.status = if copy { "复制中…" } else { "导出中…" }.into();
                let (doc, f, config, breaks) = (
                    self.doc.clone(),
                    self.format,
                    self.config.clone(),
                    self.breaks.clone(),
                );
                cx.spawn(async move |view, cx| {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            if copy {
                                copy_png(&doc)
                            } else {
                                save(&doc, &config, f, &breaks)
                            }
                        })
                        .await;
                    let _ = view.update(cx, |v, cx| {
                        v.saving = false;
                        v.status = result.unwrap_or_else(|e| e);
                        cx.notify()
                    });
                })
                .detach();
            }
            "png" | "pdf" | "jpeg" | "quality+" | "quality-" | "clear" | "auto" => {
                self.compare = false;
                self.status.clear();
                match key {
                    "png" => self.format = Format::Png,
                    "pdf" => self.format = Format::Pdf,
                    "clear" => self.breaks.clear(),
                    "auto" => {
                        let step = ((self.doc.size().0 as f32 * 1.414).round() as u32).max(64);
                        self.breaks = (step..h).step_by(step as usize).collect();
                    }
                    _ => {
                        if key == "quality+" {
                            self.quality = (self.quality + 5).min(100)
                        }
                        if key == "quality-" {
                            self.quality = self.quality.saturating_sub(5).max(5)
                        }
                        self.format = Format::Jpeg(self.quality);
                    }
                }
                self.measure(cx);
            }
            _ => {}
        }
        cx.notify()
    }
    fn button(&self, id: &'static str, label: &'static str, cx: &Context<Self>) -> Button {
        let btn = Button::new(id)
            .small()
            .label(label)
            .on_click(cx.listener(move |v, _, w, cx| v.action(id, w, cx)));
        if id == "save" {
            btn.primary()
        } else {
            btn.ghost().selected(
                matches!(
                    (self.format, id),
                    (Format::Png, "png") | (Format::Jpeg(_), "jpeg") | (Format::Pdf, "pdf")
                ) || id == "compare" && self.compare,
            )
        }
    }
}

fn copy_png(doc: &Document) -> Result<String, String> {
    let f = doc.flatten()?;
    let mut cp = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    cp.set_image(arboard::ImageData {
        width: f.width as usize,
        height: f.height as usize,
        bytes: f.rgba.into(),
    })
    .map_err(|e| e.to_string())?;
    Ok("已复制原尺寸图片".into())
}

impl Render for Studio {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (width, height) = self.doc.size();
        let vw = (f32::from(w.viewport_size().width) - 286.).max(180.);
        let vh = (f32::from(w.viewport_size().height) - 188.).max(120.);
        let scale = (vw / width as f32).min(vh / height as f32) * self.zoom;
        let (pw, ph) = (width as f32 * scale, height as f32 * scale);
        let b = |id, label| self.button(id, label, cx);
        let btns = h_flex()
            .gap_1()
            .p_1()
            .rounded_lg()
            .bg(theme.muted)
            .child(b("png", "PNG"))
            .child(b("jpeg", "JPEG"))
            .child(b("pdf", "PDF"));
        let mut side = v_flex()
            .w(px(232.))
            .p_4()
            .gap_3()
            .child(div().font_semibold().child("导出格式"))
            .child(btns)
            .child(div().text_sm().child(format!("{width} × {height} px")))
            .child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(self.stats.clone()),
            );
        match self.format {
            Format::Png => side = side.child("无损 · 保留原始像素"),
            Format::Jpeg(q) => {
                side = side
                    .child(
                        h_flex()
                            .gap_1()
                            .child(b("quality-", "−"))
                            .child(format!("质量 {q}"))
                            .child(b("quality+", "+")),
                    )
                    .child(b(
                        "compare",
                        if self.compare {
                            "切回编码结果"
                        } else {
                            "对照原图 · 空格"
                        },
                    ))
            }
            Format::Pdf => {
                side = side
                    .child(format!("{} 页 · 无损图像", self.breaks.len() + 1))
                    .child(
                        h_flex()
                            .child(b("auto", "自动分页"))
                            .child(b("clear", "清除")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child("单击预览添加分页线。单击已有线可删除。"),
                    )
            }
        }
        let shown = if self.compare {
            &self.original
        } else {
            self.encoded.as_ref().unwrap_or(&self.original)
        };
        let mut canvas = div()
            .id("export-page")
            .relative()
            .flex_none()
            .w(px(pw))
            .h(px(ph))
            .shadow_md()
            .child(img(shown.clone()).size_full().object_fit(ObjectFit::Fill));
        if self.format == Format::Pdf {
            for &y in &self.breaks {
                canvas = canvas.child(
                    div()
                        .absolute()
                        .top(px(y as f32 * scale))
                        .w_full()
                        .h(px(2.))
                        .bg(theme.primary),
                );
            }
            let offset = std::rc::Rc::new(std::cell::Cell::new(px(0.)));
            let origin = offset.clone();
            canvas = canvas.child(
                gpui_kit::canvas(
                    move |bounds, _, _| origin.set(bounds.origin.y),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
            canvas = canvas.on_click(cx.listener(move |v, e: &ClickEvent, _, cx| {
                let y = f32::from(e.position().y - offset.get()) / scale;
                if let Some(i) = v
                    .breaks
                    .iter()
                    .position(|&n| (n as f32 - y).abs() * scale < 6.)
                {
                    v.breaks.remove(i);
                } else if y.round() > 0. && y.round() < height as f32 {
                    v.breaks.push(y.round() as u32);
                    v.breaks.sort_unstable();
                }
                v.measure(cx);
            }));
        }
        let workspace = v_flex()
            .flex_1()
            .min_w_0()
            .bg(theme.muted)
            .p_3()
            .gap_2()
            .child(
                h_flex()
                    .gap_1()
                    .justify_center()
                    .child(b("minus", "−"))
                    .child(b("fit", "适合窗口"))
                    .child(b("plus", "+"))
                    .child(format!("{:.0}%", self.zoom * 100.)),
            )
            .child(
                div()
                    .id("export-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_scroll()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .min_w(px(pw))
                            .min_h(px(ph))
                            .size_full()
                            .child(canvas),
                    ),
            );
        v_flex()
            .size_full()
            .track_focus(&self.focus)
            .bg(theme.background)
            .text_color(theme.foreground)
            .on_key_down(cx.listener(|v, e: &KeyDownEvent, w, cx| {
                let key = e.keystroke.key.as_str();
                v.action(
                    match key {
                        "1" => "png",
                        "2" => "jpeg",
                        "3" => "pdf",
                        "c" if e.keystroke.modifiers.control => "copy",
                        _ => key,
                    },
                    w,
                    cx,
                );
            }))
            .child(
                TitleBar::new().child(
                    h_flex()
                        .gap_2()
                        .child(Icon::new(Glyph::FileImage).text_color(theme.primary))
                        .child(div().font_semibold().child("导出预览")),
                ),
            )
            .child(
                h_flex()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .child(workspace)
                    .child(side),
            )
            .child(
                h_flex()
                    .p_3()
                    .gap_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(self.status.clone()),
                    )
                    .child(b("copy", "复制原图"))
                    .child(b("save", "保存文件")),
            )
    }
}
