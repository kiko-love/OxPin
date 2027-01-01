//! Local selection inspector. A worker owns analysis and image conversion,
//! the UI thread only receives immutable, already cropped frames.
use crate::{UiEvent, image_from_rgba};
use async_channel::Sender;
use gpui_kit::{
    assets::IconName as Glyph,
    component::{
        ActiveTheme, Icon, Selectable, Sizable, StyledExt, TitleBar,
        button::{Button, ButtonVariants},
        h_flex,
        input::{Input, InputState, Textarea, TextareaState},
        spinner::Spinner,
        v_flex,
    },
    *,
};
use oxpin_capture::CaptureFrame;
use oxpin_config::Config;
use oxpin_ocr::layout::{Area, Block};
use oxpin_output::{privacy, sheet::Sheet};
use std::{collections::BTreeSet, sync::Arc};
mod assistant;
mod model_view;
mod view;
use assistant::Assistant;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Text,
    Table,
    Privacy,
    Translate,
    Chat,
    Models,
    Actions,
}

struct Reading {
    blocks: Vec<Block>,
    table: Sheet,
    risks: Vec<(usize, &'static str)>,
}
fn analyze(frame: &CaptureFrame) -> Result<Reading, String> {
    let blocks = oxpin_ocr::layout::locate(&frame.rgba, frame.width, frame.height)?;
    let risks = blocks
        .iter()
        .enumerate()
        .filter_map(|(i, b)| privacy::sensitive(&b.text).map(|kind| (i, kind)))
        .collect();
    let table = Sheet::detect(frame, &blocks);
    Ok(Reading {
        blocks,
        table,
        risks,
    })
}

pub(super) async fn open(
    frame: CaptureFrame,
    page: Page,
    at: Option<[i32; 2]>,
    config: Config,
    tx: Sender<UiEvent>,
    cx: &mut AsyncApp,
) -> Result<(), String> {
    if frame.rgba.len() > 96 * 1024 * 1024 {
        return Err("选区过大，请分段提取".into());
    }
    let frame = Arc::new(frame);
    let raw = frame.clone();
    let original = cx
        .background_executor()
        .spawn(async move { image_from_rgba((*raw).clone()) })
        .await;
    let request = cx.update(|cx| {
        let mut title = TitleBar::title_bar_options();
        title.title = Some("OxPin · 选区助手".into());
        let opts = WindowOptions {
            titlebar: Some(title),
            show: false,
            focus: false,
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(940.), px(612.)),
                cx,
            ))),
            window_min_size: Some(size(px(730.), px(504.))),
            ..TitleBar::window_options()
        };
        gpui_kit::open_window(opts, cx, move |w, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                w.focus(&focus, cx);
                let mut s = Desk {
                    page,
                    at,
                    ai: Assistant::new(w, cx),
                    frame,
                    original,
                    focus,
                    config,
                    tx,
                    blocks: vec![],
                    risks: vec![],
                    picked: BTreeSet::new(),
                    hidden: BTreeSet::new(),
                    drawn: vec![],
                    start: None,
                    table: Sheet::default(),
                    cell: None,
                    hover: None,
                    field: cx.new(|cx| InputState::new(w, cx).placeholder("选中单元格后编辑")),
                    text: cx.new(|cx| {
                        TextareaState::new(w, cx)
                            .rows(9)
                            .placeholder("从左侧点选文字，可继续编辑")
                    }),
                    status: "正在本地分析文字和版面…".into(),
                    busy: true,
                    zoom: 1.,
                };
                if page == Page::Models {
                    s.busy = false;
                    s.status = "模型信息仅保存在本机".into();
                    s.ai.only_settings = true;
                } else {
                    s.read(w, cx);
                }
                if let Some(problem) = &s.ai.problem {
                    s.status = problem.clone()
                }
                s
            })
        })
    });
    let (handle, desk) = request.await.map_err(|e| e.to_string())?;
    handle
        .update(cx, |_, w, cx| {
            if let Some(id) = crate::native_id(w) {
                oxpin_system::floating::show(id, true)
            }
            w.activate_window();
            w.focus(&desk.read(cx).focus.clone(), cx);
            w.refresh();
        })
        .map_err(|e| e.to_string())
}

struct Desk {
    at: Option<[i32; 2]>,
    ai: Assistant,
    page: Page,
    frame: Arc<CaptureFrame>,
    original: Arc<RenderImage>,
    focus: FocusHandle,
    config: Config,
    tx: Sender<UiEvent>,
    blocks: Vec<Block>,
    risks: Vec<(usize, &'static str)>,
    picked: BTreeSet<usize>,
    hidden: BTreeSet<usize>,
    drawn: Vec<Area>,
    start: Option<[u32; 2]>,
    table: Sheet,
    cell: Option<(usize, usize)>,
    hover: Option<Area>,
    field: Entity<InputState>,
    text: Entity<TextareaState>,
    status: String,
    busy: bool,
    zoom: f32,
}
fn store_file(config: &Config, ext: &str, bytes: &[u8]) -> Result<String, String> {
    use std::io::Write;
    let folder = config
        .save_dir
        .clone()
        .or_else(|| dirs::picture_dir().map(|p| p.join("OxPin")))
        .ok_or("请先设置保存目录")?;
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    for i in 1..=10000 {
        let path = folder.join(format!("OxPin-{i:04}.{ext}"));
        match std::fs::File::create_new(&path) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(bytes).and_then(|_| f.sync_all()) {
                    drop(f);
                    let _ = std::fs::remove_file(&path);
                    return Err(e.to_string());
                }
                return Ok(format!("已保存至 {}", path.display()));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("文件名已占用".into())
}
fn copy_image(frame: CaptureFrame) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if oxpin_capture::is_wayland() {
        return oxpin_capture::wayland::copy(&frame);
    }
    let mut c = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    c.set_image(arboard::ImageData {
        width: frame.width as usize,
        height: frame.height as usize,
        bytes: frame.rgba.into(),
    })
    .map_err(|e| e.to_string())
}
impl Desk {
    fn read(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let raw = self.frame.clone();
        let task = cx.background_executor().spawn(async move { analyze(&raw) });
        cx.spawn_in(w, async move |this, cx| {
            let data = task.await;
            let _ = this.update_in(cx, |s, w, cx| {
                s.busy = false;
                match data {
                    Ok(data) => {
                        s.blocks = data.blocks;
                        s.risks = data.risks;
                        s.table = data.table;
                        s.ai.recommend(&s.blocks, w, cx);
                        s.hidden = s.risks.iter().map(|x| x.0).collect();
                        s.refresh_text(w, cx);
                        s.status = if s.blocks.is_empty() {
                            "未识别到文字，可直接框选遮盖或选择图片问答".into()
                        } else {
                            format!(
                                "已定位 {} 个文字块   ·   {} 处隐私候选",
                                s.blocks.len(),
                                s.risks.len()
                            )
                        };
                    }
                    Err(e) => s.status = e,
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn refresh_text(&self, w: &mut Window, cx: &mut Context<Self>) {
        let value = self
            .blocks
            .iter()
            .enumerate()
            .filter(|(i, _)| self.picked.is_empty() || self.picked.contains(i))
            .map(|(_, b)| b.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        self.text.update(cx, |s, cx| s.set_value(value, w, cx));
    }
    fn select_cell(&mut self, i: usize, j: usize, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(c) = self.table.rows.get(i).and_then(|r| r.get(j)) {
            self.cell = Some((i, j));
            self.field
                .update(cx, |f, cx| f.set_value(c.value.clone(), w, cx));
            w.focus(&self.focus, cx);
        }
        cx.notify()
    }
    fn masks(&self) -> Vec<Area> {
        self.hidden
            .iter()
            .filter_map(|i| self.blocks.get(*i).map(|b| b.area))
            .chain(self.drawn.iter().copied())
            .collect()
    }
    fn copy(&mut self, text: String, cx: &mut Context<Self>) {
        if text.trim().is_empty() {
            self.status = "没有可复制的内容".into();
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.status = "已复制到剪贴板".into();
    }
    fn unavailable(&self, id: &str) -> bool {
        let masks_empty = self.drawn.is_empty() && self.hidden.is_empty();
        match id {
            "apply" | "row" | "column" => self.cell.is_none(),
            "merge" | "split" => !self.cell.is_some_and(|(i, j)| {
                self.table.rows.get(i).is_some_and(|row| {
                    row.get(j).is_some_and(|cell| {
                        if id == "merge" {
                            cell.span > 0 && j + cell.span < row.len()
                        } else {
                            cell.span > 1
                        }
                    })
                })
            }),
            "tsv" | "md" | "xlsx" | "review" => self.busy || self.table.rows.is_empty(),
            "undo-mask" => self.drawn.is_empty(),
            "suggest" => self.risks.is_empty(),
            "clear-mask" | "mask-copy" | "mask-save" | "sanitize" => self.busy || masks_empty,
            "model-remove" | "forget" => self.ai.profile.is_none(),
            "action-remove" => self.ai.action_index.is_none(),
            "send" | "test" => self.ai.job.is_some(),
            _ => false,
        }
    }
    fn action(&mut self, id: &'static str, w: &mut Window, cx: &mut Context<Self>) {
        if self.ai.pending.is_some() && !matches!(id, "approve" | "cancel") {
            return;
        }
        if self.unavailable(id) && matches!(id, "merge" | "split" | "row" | "column" | "apply") {
            return;
        }
        let page = match id {
            "words" => Some(Page::Text),
            "table" => Some(Page::Table),
            "privacy" => Some(Page::Privacy),
            "translate" => Some(Page::Translate),
            "chat" => Some(Page::Chat),
            "models" => Some(Page::Models),
            "actions" => Some(Page::Actions),
            _ => None,
        };
        if let Some(page) = page {
            if self.ai.job.is_some() {
                return;
            }
            // Keep drafts in their fields. Only reset transient canvas state.
            self.page = page;
            self.hover = None;
            self.start = None;
            self.ai.compare = false;
            if !self.busy && self.ai.problem.is_none() {
                self.status = match page {
                    Page::Models => "模型配置保存在本机".into(),
                    Page::Actions => "动作仅在你选择并确认后运行".into(),
                    Page::Table => "悬停单元格可对照原图".into(),
                    Page::Privacy => "分享前请核对遮盖范围".into(),
                    Page::Translate if self.ai.rendered.is_some() => {
                        "按住空格查看原图，Ctrl+C 复制译图".into()
                    }
                    _ => format!(
                        "已定位 {} 个文字块   ·   {} 处隐私候选",
                        self.blocks.len(),
                        self.risks.len()
                    ),
                };
            }
            w.focus(&self.focus, cx);
            cx.notify();
            return;
        }
        let cell = self.cell;
        match id {
            "minus" => self.zoom = (self.zoom / 1.25).max(0.4),
            "plus" => self.zoom = (self.zoom * 1.25).min(8.),
            "fit" => self.zoom = 1.,
            "all" => {
                self.picked.clear();
                self.refresh_text(w, cx);
            }
            "copy" => self.copy(self.text.read(cx).value().to_string(), cx),
            "pin-text" => {
                let v = self.text.read(cx).value();
                if let Some((width, height, rgba)) = oxpin_annotate::text_frame(&v) {
                    let _ = self.tx.try_send(UiEvent::Pin(CaptureFrame {
                        width,
                        height,
                        rgba,
                    }));
                } else {
                    self.status = "文字过长或为空，无法生成贴图".into()
                }
            }
            "apply" | "merge" | "split" => {
                if let Some((i, j)) = cell {
                    self.table.rows[i][j].value = self.field.read(cx).value().to_string();
                    match id {
                        "merge" => self.table.merge(i, j),
                        "split" => self.table.split(i, j),
                        _ => {}
                    }
                    self.select_cell(i, j, w, cx);
                    self.status = "已应用单元格改动".into();
                } else {
                    self.status = "请先选择单元格".into()
                }
            }
            "tsv" | "md" | "row" | "column" => {
                let row = cell.filter(|_| id == "row").map(|v| v.0);
                let col = cell.filter(|_| id == "column").map(|v| v.1);
                self.copy(self.table.text(id == "md", row, col), cx)
            }
            "xlsx" if !self.busy && !self.table.rows.is_empty() => {
                let table = self.table.clone();
                let config = self.config.clone();
                self.work(cx, move || {
                    let bytes = table.excel().map_err(|e| e.to_string())?;
                    store_file(&config, "xlsx", &bytes)
                })
            }
            "suggest" => {
                self.hidden = self.risks.iter().map(|v| v.0).collect();
            }
            "undo-mask" => {
                self.drawn.pop();
            }
            "clear-mask" => {
                self.drawn.clear();
                self.hidden.clear();
            }
            "mask-copy" | "mask-save" | "sanitize" if !self.busy => {
                let areas = self.masks();
                if areas.is_empty() {
                    self.status = "请先选择或手动框选遮盖区域".into();
                } else {
                    let tx = self.tx.clone();
                    let raw = self.frame.clone();
                    self.work(cx, move || {
                        let mut frame = (*raw).clone();
                        privacy::mask(&mut frame, areas);
                        match id {
                            "mask-copy" => copy_image(frame)?,
                            "mask-save" => tx
                                .try_send(UiEvent::Preview(frame))
                                .map_err(|_| "无法打开导出")?,
                            _ => tx
                                .try_send(UiEvent::Inspect(frame, Page::Text))
                                .map_err(|_| "无法打开遮盖副本")?,
                        }
                        Ok(if id == "mask-copy" {
                            "已复制遮盖后的图片"
                        } else {
                            "已生成独立遮盖副本"
                        }
                        .into())
                    })
                }
            }
            _ => {
                if let Err(e) = self.ai_action(id, w, cx) {
                    self.status = e;
                }
            }
        }
        cx.notify();
    }
    fn work(
        &mut self,
        cx: &mut Context<Self>,
        op: impl FnOnce() -> Result<String, String> + Send + 'static,
    ) {
        self.busy = true;
        let task = cx.background_executor().spawn(async move { op() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                s.status = result.unwrap_or_else(|e| e);
                s.busy = false;
                cx.notify()
            });
        })
        .detach();
    }
}
