//! AppKit can clip a spanning panel to one Space. A tile is just a viewport
//! onto our single GPUI editor. It owns no copy of the pixels or edit history.
use super::*;
use oxpin_capture::Screen;

struct Tile {
    view: WeakEntity<OverlayWindow>,
    screen: Screen,
    _closed: Subscription,
}

impl Render for Tile {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div().relative().size_full().overflow_hidden();
        if let Some(view) = self.view.upgrade() {
            let desktop = view.read(cx).edit.desktop;
            let scale = oxpin_capture::capture_density();
            let [x, y] = desktop.local([self.screen.x, self.screen.y]);
            root = root.child(
                div()
                    .absolute()
                    .left(px(-(x as f32) / scale))
                    .top(px(-(y as f32) / scale))
                    .w(px(desktop.w as f32 / scale))
                    .h(px(desktop.h as f32 / scale))
                    .child(view),
            );
        }
        root
    }
}

pub(super) fn attach(window: &Window, cx: &mut Context<OverlayWindow>) {
    let Some(owner) = crate::native_id(window) else {
        return;
    };
    let parent = window.window_handle();
    cx.spawn(async move |this, cx| {
        let Ok(screens) = this.read_with(cx, |view, _| {
            let desk = view.edit.desktop;
            view.edit
                .displays
                .iter()
                .copied()
                .filter(|s| desk.contains([s.x, s.y]))
                .collect::<Vec<_>>()
        }) else {
            return;
        };
        if screens.len() < 2 {
            return;
        }
        for screen in screens {
            let view = this.clone();
            let Some(request) = cx.update(|cx| {
                let display = cx.primary_display()?;
                let options = overlay_window_options(display.bounds());
                Some(gpui_kit::open_window(options, cx, move |w, cx| {
                    let tile = w.window_handle();
                    let closed = cx.on_window_closed(move |cx, id| {
                        if parent.window_id() == id {
                            cx.defer(move |cx| {
                                let _ = tile.update(cx, |_, w, _| w.remove_window());
                            });
                        }
                    });
                    if let Some(surface) = crate::native_id(w) {
                        oxpin_system::mirror_overlay(
                            owner,
                            surface,
                            [screen.x, screen.y, screen.w, screen.h],
                        );
                    }
                    cx.new(|_| Tile {
                        view,
                        screen,
                        _closed: closed,
                    })
                }))
            }) else {
                return;
            };
            let Ok((handle, _)) = request.await else {
                continue;
            };
            if this.upgrade().is_none() {
                let _ = handle.update(cx, |_, w, _| w.remove_window());
                return;
            }
        }
    })
    .detach();
}
