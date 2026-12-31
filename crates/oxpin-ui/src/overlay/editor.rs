use super::geometry::Drag;
use super::*;
use gpui_kit::component::input::TextareaState;
use oxpin_capture::Screen;
use std::cell::Cell;
thread_local! {static LAST:Cell<Option<SnapRect>>=const{Cell::new(None)};}

#[derive(Default)]
pub(super) struct Edit {
    pub drag: Option<Drag>,
    pub selected: Option<usize>,
    pub space: bool,
    pub cursor: Option<[i32; 2]>,
    pub release: Option<[i32; 2]>,
    pub draft: Option<Draft>,
    pub precise: bool,
    pub dimensions: String,
    pub undo: Vec<Vec<Annotation>>,
    pub redo: Vec<Vec<Annotation>>,
    pub next: u64,
    pub bitmap: Option<Arc<RenderImage>>,
    pub paint: Option<Task<()>>,
    pub picking: bool,
    pub desktop: Screen,
    pub displays: Vec<Screen>,
    pub events: Option<async_channel::Sender<crate::UiEvent>>,
    pub pin_editor: bool,
}
pub(super) struct Draft {
    pub at: [f32; 2],
    pub input: Entity<TextareaState>,
    pub index: Option<usize>,
    pub style: Style,
}
pub(super) fn physical(p: Point<Pixels>, scale: f32) -> [i32; 2] {
    [f32::from(p.x), f32::from(p.y)].map(|v| (v * scale).round() as i32)
}
pub(crate) fn render_image(frame: BgraFrame) -> Arc<RenderImage> {
    let image = image::RgbaImage::from_raw(frame.width, frame.height, frame.pixels)
        .expect("BGRA frame dimensions");
    Arc::new(RenderImage::new(vec![image::Frame::new(image)]))
}
impl OverlayWindow {
    pub(super) fn selected_rect(&self, s: f32) -> Option<SnapRect> {
        let (x, y, w, h) = self.selection?.to_physical(s, self.size.0, self.size.1);
        Some(SnapRect {
            x,
            y,
            w: w as i32,
            h: h as i32,
        })
    }
    fn checkpoint(&mut self) {
        if self.edit.undo.len() >= 48 {
            self.edit.undo.remove(0);
        }
        self.edit.undo.push(self.items());
        self.edit.redo.clear()
    }
    pub(super) fn items(&self) -> Vec<Annotation> {
        self.strokes.iter().map(|s| s.item.clone()).collect()
    }
    pub(super) fn rebuild(&mut self, s: f32) {
        if let Some(r) = self.selection {
            for a in &mut self.strokes {
                a.painted = canvas::build(&a.item, r, s);
            }
        }
    }
    pub(crate) fn restore_items(&mut self, items: Vec<Annotation>, s: f32, cx: &mut Context<Self>) {
        if let Some(r) = self.selection {
            self.strokes = items
                .into_iter()
                .map(|item| Stroke {
                    painted: canvas::build(&item, r, s),
                    item,
                })
                .collect();
            self.edit.selected = None;
            self.changed(s, cx);
        }
    }
    pub(super) fn history(&mut self, redo: bool, s: f32, cx: &mut Context<Self>) {
        if self.edit.drag.is_some() {
            return;
        }
        if self.active.take().is_some() {
            cx.notify();
            return;
        }
        let current = self.items();
        let prev = if redo {
            self.edit.redo.pop()
        } else {
            self.edit.undo.pop()
        };
        if let Some(items) = prev {
            if redo {
                self.edit.undo.push(current)
            } else {
                self.edit.redo.push(current)
            }
            self.restore_items(items, s, cx)
        }
    }
    pub(super) fn changed(&mut self, s: f32, cx: &mut Context<Self>) {
        self.refresh_undo(cx);
        self.edit.paint = None;
        if let Some(old) = self.edit.bitmap.take() {
            cx.drop_image(old, None)
        }
        cx.notify();
        if !self.strokes.iter().any(|s| needs_raster(s.item.tool)) {
            return;
        }
        let Some(r) = self.selected_rect(s) else {
            return;
        };
        let items = self.items();
        let raw = self.image.clone();
        let size = self.size;
        // Filtering and font rendering never run on the message pump. Dropping the
        // task invalidates the result when an edit supersedes it.
        self.edit.paint = Some(cx.spawn(async move |this, cx| {
            let image = cx
                .background_executor()
                .spawn(async move {
                    let mut crop = CaptureFrame::crop_bgra(
                        raw.as_bytes(0)?,
                        size,
                        r.x,
                        r.y,
                        r.w as u32,
                        r.h as u32,
                    )?;
                    oxpin_annotate::compose(&mut crop.rgba, crop.width, crop.height, &items);
                    Some(crate::image_from_rgba(crop))
                })
                .await;
            let _ = this.update(cx, |ov, cx| {
                ov.edit.bitmap = image;
                cx.notify()
            });
        }));
    }
    pub(super) fn apply_style(&mut self, style: Style, s: f32, cx: &mut Context<Self>) {
        if let Some(i) = self.edit.selected.filter(|i| *i < self.strokes.len()) {
            self.checkpoint();
            self.strokes[i].item.style = style;
            self.rebuild(s);
            self.changed(s, cx)
        }
    }
    fn push_item(&mut self, mut item: Annotation, s: f32, cx: &mut Context<Self>) {
        if let Some(r) = self.selection {
            self.checkpoint();
            self.edit.next += 1;
            item.id = self.edit.next;
            self.strokes.push(Stroke {
                painted: canvas::build(&item, r, s),
                item,
            });
            self.changed(s, cx)
        }
    }
    fn delete_item(&mut self, i: usize, s: f32, cx: &mut Context<Self>) {
        if i < self.strokes.len() {
            self.checkpoint();
            self.strokes.remove(i);
            self.edit.selected = None;
            self.changed(s, cx)
        }
    }
    fn shift_history(&mut self, dx: f32, dy: f32) {
        if dx == 0. && dy == 0. {
            return;
        }
        for a in self
            .edit
            .undo
            .iter_mut()
            .chain(&mut self.edit.redo)
            .flatten()
        {
            for p in &mut a.points {
                p[0] += dx;
                p[1] += dy;
            }
        }
    }
    pub(super) fn change_selection(
        &mut self,
        rect: SnapRect,
        s: f32,
        anchor: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(old) = self.selected_rect(s) {
            if old == rect {
                return;
            }
            if anchor {
                let offset = [(old.x - rect.x) as f32, (old.y - rect.y) as f32];
                // History is fixed during a drag. Translate it once on mouse-up.
                if self.edit.drag.is_none() {
                    self.shift_history(offset[0], offset[1]);
                }
                for a in self.strokes.iter_mut().map(|a| &mut a.item) {
                    for p in &mut a.points {
                        p[0] += offset[0];
                        p[1] += offset[1];
                    }
                }
            }
            self.selection = Some(rect.rect(s));
            self.rebuild(s);
            if let Some(old) = self.edit.bitmap.take() {
                cx.drop_image(old, None)
            }
            self.edit.paint = None;
            if self.edit.drag.is_none() {
                self.changed(s, cx)
            } else {
                cx.notify()
            }
        }
    }
    fn start_draft(
        &mut self,
        at: [f32; 2],
        style: Style,
        index: Option<usize>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = index
            .map(|i| self.strokes[i].item.label.clone())
            .unwrap_or_default();
        let input = cx.new(|cx| TextareaState::new(w, cx).rows(2).default_value(value));
        input.update(cx, |s, cx| s.focus(w, cx));
        self.edit.draft = Some(Draft {
            input,
            at,
            style,
            index,
        });
        cx.notify()
    }
    pub(super) fn commit_text(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.edit.draft.take() else {
            return;
        };
        let label = draft
            .input
            .read(cx)
            .value()
            .trim()
            .chars()
            .take(4096)
            .collect::<String>();
        w.focus(&self.focus, cx);
        if !label.is_empty() {
            if let Some(i) = draft.index {
                self.checkpoint();
                self.strokes[i].item.label = label;
                self.changed(w.scale_factor(), cx)
            } else {
                self.push_item(
                    Annotation {
                        id: 0,
                        tool: Tool::Text,
                        label,
                        points: vec![draft.at],
                        style: draft.style,
                    },
                    w.scale_factor(),
                    cx,
                )
            }
        }
        cx.notify()
    }
    pub(super) fn down(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.ocr.is_some() {
            self.dismiss_text(w, cx);
            return;
        }
        if self.edit.draft.is_some() {
            self.commit_text(w, cx);
            return;
        }
        self.previous_frame = None;
        w.focus(&self.focus, cx);
        let s = w.scale_factor();
        let at = physical(e.position, s);
        self.edit.cursor = Some(at);
        if self.edit.picking {
            self.copy_color(w, cx);
            return;
        }
        self.edit.precise = false;
        if let (Some(r), Some(t)) = (self.selected_rect(s), self.tools.as_ref()) {
            let (tool, style) = t.read(cx).brush(cx);
            let pt = [(at[0] - r.x) as f32, (at[1] - r.y) as f32];
            let hit = self
                .strokes
                .iter()
                .rposition(|stroke| stroke.item.hit(pt, 4. * s));
            let edge = if self.edit.space {
                Some([0; 2])
            } else {
                r.edge(at, (6. * s) as i32)
            };
            if let Some(edge) = edge.filter(|_| !self.edit.pin_editor) {
                self.edit.drag = Some(Drag::Frame { at, rect: r, edge });
                cx.notify();
                return;
            }
            if r.contains(at) {
                if e.click_count == 2 && !self.quick_text {
                    if let Some(i) = hit.filter(|&i| self.strokes[i].item.tool == Tool::Text) {
                        let item = &self.strokes[i].item;
                        self.start_draft(item.points[0], item.style, Some(i), w, cx)
                    } else {
                        self.finish(FinishAction::Copy, w)
                    }
                    return;
                }
                self.edit.selected = None;
                match tool {
                    Tool::Select => {
                        if let Some(index) = hit {
                            self.edit.selected = Some(index);
                            let original = self.strokes[index].item.clone();
                            let endpoint = if original.points.len() == 2 {
                                original
                                    .points
                                    .iter()
                                    .position(|p| (pt[0] - p[0]).hypot(pt[1] - p[1]) <= 8. * s)
                            } else {
                                None
                            };
                            self.edit.drag = Some(Drag::Item {
                                index,
                                at,
                                original,
                                endpoint,
                            });
                        } else if !self.edit.pin_editor {
                            self.edit.drag = Some(Drag::Frame {
                                at,
                                rect: r,
                                edge: [0; 2],
                            });
                        }
                    }
                    Tool::Text => self.start_draft(pt, style, None, w, cx),
                    Tool::Eraser => {
                        if let Some(i) = hit {
                            self.delete_item(i, s, cx)
                        }
                    }
                    Tool::Number => {
                        let n = self
                            .strokes
                            .iter()
                            .filter(|item| item.item.tool == Tool::Number)
                            .filter_map(|a| a.item.label.parse::<usize>().ok())
                            .max()
                            .unwrap_or(0)
                            + 1;
                        self.push_item(
                            Annotation {
                                id: 0,
                                label: n.to_string(),
                                points: vec![pt],
                                tool,
                                style,
                            },
                            s,
                            cx,
                        )
                    }
                    _ => {
                        self.active = Some(Annotation {
                            id: 0,
                            label: String::new(),
                            tool,
                            style,
                            points: vec![pt],
                        })
                    }
                }
                self.refresh_undo(cx);
                cx.notify();
                return;
            }
            // A stray click must not erase work. A right click backs out explicitly.
            if !self.strokes.is_empty() || self.edit.pin_editor {
                return;
            }
        }
        self.pending_click = None;
        self.request_snap(e.position, s);
        self.origin = Some((e.position.x.into(), e.position.y.into()));
        self.selection = None;
        self.active = None;
        self.edit.selected = None;
        cx.notify()
    }
    pub(super) fn drag_to(&mut self, pos: Point<Pixels>, s: f32, cx: &mut Context<Self>) -> bool {
        let Some(drag) = &self.edit.drag else {
            return false;
        };
        let current = physical(pos, s);
        match drag {
            Drag::Frame { rect, edge, at } => {
                let d = [current[0] - at[0], current[1] - at[1]];
                let sizing = *edge != [0; 2];
                let next = if sizing {
                    rect.resize(*edge, d, self.size)
                } else {
                    rect.moved(d, self.size)
                };
                self.change_selection(next, s, sizing, cx)
            }
            Drag::Item {
                index,
                original,
                at,
                endpoint,
            } => {
                let i = *index;
                let dx = (current[0] - at[0]) as f32;
                let dy = (current[1] - at[1]) as f32;
                for (j, (p, init)) in self.strokes[i]
                    .item
                    .points
                    .iter_mut()
                    .zip(&original.points)
                    .enumerate()
                {
                    if endpoint.is_none_or(|k| k == j) {
                        *p = [init[0] + dx, init[1] + dy]
                    }
                }
                if let Some(r) = self.selection {
                    self.strokes[i].painted = canvas::build(&self.strokes[i].item, r, s);
                }
                if let Some(old) = self.edit.bitmap.take() {
                    cx.drop_image(old, None)
                }
                self.edit.paint = None;
                cx.notify();
            }
        }
        true
    }
    pub(super) fn finish_drag(
        &mut self,
        pos: Point<Pixels>,
        s: f32,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.drag_to(pos, s, cx) {
            return false;
        }
        let drag = self.edit.drag.take();
        if let Some(Drag::Frame { rect, edge, .. }) = &drag
            && *edge != [0; 2]
            && let Some(end) = self.selected_rect(s)
        {
            self.shift_history((rect.x - end.x) as f32, (rect.y - end.y) as f32);
        }
        if let Some(Drag::Item {
            original, index, ..
        }) = drag
            && original.points != self.strokes[index].item.points
        {
            let mut before = self.items();
            before[index] = original;
            if self.edit.undo.len() == 48 {
                self.edit.undo.remove(0);
            }
            self.edit.undo.push(before);
            self.edit.redo.clear()
        }
        self.changed(s, cx);
        true
    }
    pub(super) fn end_stroke(&mut self, s: f32, cx: &mut Context<Self>) {
        if let Some(item) = self.active.take()
            && item.points.len() >= 2
        {
            self.push_item(item, s, cx)
        }
    }
    pub(super) fn remember(&self, s: f32) {
        if !self.edit.pin_editor
            && let Some(r) = self.selected_rect(s)
        {
            LAST.set(Some(r.desktop(self.edit.desktop)))
        }
    }
    pub(super) fn recall(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(last) = LAST.get() {
            let r = last.from_desktop(self.edit.desktop).fit(self.size);
            let s = w.scale_factor();
            if self.selection.is_none() {
                self.install_tools(w, cx);
                self.select(r.rect(s), s, cx)
            } else {
                self.change_selection(r, s, false, cx)
            }
            cx.notify()
        }
    }
    pub(super) fn install_tools(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.tools.is_none() {
            let owner = cx.weak_entity();
            self.tools = Some(cx.new(|cx| Tools::new(owner, w, cx)))
        }
    }
    pub(super) fn context_back(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.edit.drag.is_some() {
            return;
        }
        if self.active.take().is_some() || self.origin.take().is_some() {
            self.refresh_undo(cx);
        } else if self.ocr.is_some() {
            self.dismiss_text(w, cx)
        } else if self.edit.draft.take().is_some() || self.edit.precise || self.edit.picking {
            self.edit.picking = false;
            self.edit.precise = false;
            w.focus(&self.focus, cx)
        } else if self.edit.selected.take().is_some() {
            self.refresh_undo(cx)
        } else if !self.strokes.is_empty() {
            self.history(false, w.scale_factor(), cx)
        } else if self.selection.is_some() && !self.edit.pin_editor {
            self.selection = None;
            self.edit = Edit {
                events: self.edit.events.take(),
                desktop: self.edit.desktop,
                displays: std::mem::take(&mut self.edit.displays),
                ..Default::default()
            };
            self.request_snap(w.mouse_position(), w.scale_factor())
        } else {
            // The right button is already up. Retire the visible surface
            // before GPUI releases the textures and the next window is prepared.
            if let Some(id) = crate::native_id(w) {
                oxpin_system::floating::show(id, false);
            }
            w.remove_window()
        }
        cx.notify()
    }
    pub(super) fn nudge(&mut self, key: &Keystroke, s: f32, cx: &mut Context<Self>) {
        let Some(r) = self.selected_rect(s) else {
            return;
        };
        let delta = match key.key.as_str() {
            "left" => [-1, 0],
            "right" => [1, 0],
            "up" => [0, -1],
            _ => [0, 1],
        };
        if let Some(i) = self.edit.selected {
            self.checkpoint();
            for p in &mut self.strokes[i].item.points {
                p[0] += delta[0] as f32;
                p[1] += delta[1] as f32;
            }
            self.rebuild(s);
            self.changed(s, cx)
        } else if !self.edit.pin_editor {
            let sizing = key.modifiers.control || key.modifiers.shift;
            let next = if sizing {
                r.resize(
                    delta,
                    if key.modifiers.shift {
                        delta.map(|v| -v)
                    } else {
                        delta
                    },
                    self.size,
                )
            } else {
                r.moved(delta, self.size)
            };
            self.change_selection(next, s, sizing, cx)
        }
    }
    pub(super) fn object_key(&mut self, key: &str, s: f32, cx: &mut Context<Self>) {
        let Some(i) = self.edit.selected else { return };
        if key == "delete" || key == "backspace" {
            self.delete_item(i, s, cx);
            return;
        }
        let j = match key {
            "d" => {
                let mut copy = self.strokes[i].item.clone();
                for p in &mut copy.points {
                    p[0] += 10.;
                    p[1] += 10.;
                }
                self.push_item(copy, s, cx);
                self.edit.selected = Some(self.strokes.len() - 1);
                return;
            }
            "]" => (i + 1).min(self.strokes.len() - 1),
            _ => i.saturating_sub(1),
        };
        if i == j {
            return;
        }
        self.checkpoint();
        self.strokes.swap(i, j);
        self.edit.selected = Some(j);
        self.changed(s, cx)
    }
}
fn needs_raster(tool: Tool) -> bool {
    !matches!(
        tool,
        Tool::Pen | Tool::Highlighter | Tool::Arrow | Tool::Line | Tool::Rectangle | Tool::Ellipse
    )
}
