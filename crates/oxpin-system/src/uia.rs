//! 先定位覆盖层下的窗口，再合并原生子窗口和 UI Automation 控件层级。
//! 全程使用物理像素，不获取控件文字、不向目标应用发送输入。
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, SyncSender};
use std::time::Instant;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Accessibility::{
    AutomationElementMode_None, CUIAutomation, IUIAutomation, IUIAutomationCacheRequest,
    TreeScope_Subtree, UIA_BoundingRectanglePropertyId, UIA_ControlTypePropertyId,
    UIA_DocumentControlTypeId, UIA_GroupControlTypeId, UIA_IsOffscreenPropertyId,
    UIA_PaneControlTypeId, UIA_ProcessIdPropertyId, UIA_WindowControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CWP_SKIPINVISIBLE, CWP_SKIPTRANSPARENT, ChildWindowFromPointEx, GA_ROOT, GW_HWNDNEXT,
    GetAncestor, GetClassNameW, GetCursorPos, GetWindow, GetWindowRect, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, WindowFromPoint,
};

/// 一次吸附结果（屏幕物理像素矩形）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl SnapRect {
    fn from_win32(rect: RECT) -> Option<Self> {
        let (x, y) = (rect.left, rect.top);
        let (w, h) = (
            rect.right.checked_sub(rect.left)?,
            rect.bottom.checked_sub(rect.top)?,
        );
        (w > 0 && h > 0).then_some(Self { x, y, w, h })
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

const SEARCH_MAX_DEPTH: usize = 16;
const MAX_RECTS: i32 = 4096;

pub struct RegionDetector {
    request_tx: SyncSender<[i32; 2]>,
    result_rx: Receiver<Option<SnapRect>>,
}

impl RegionDetector {
    /// 由捕获线程在取图前采样。坐标与 UIA、GDI 一样是屏幕物理像素。
    pub fn cursor_position() -> Option<[i32; 2]> {
        let mut point = POINT::default();
        unsafe { GetCursorPos(&mut point) }.ok()?;
        Some([point.x, point.y])
    }

    /// 启动探测线程（内部完成 COM 初始化）。
    pub fn spawn() -> Self {
        let (request_tx, request_rx) = std::sync::mpsc::sync_channel::<[i32; 2]>(1);
        let (result_tx, result_rx) = std::sync::mpsc::channel::<Option<SnapRect>>();
        Self::spawn_with(request_rx, result_tx);
        Self {
            request_tx,
            result_rx,
        }
    }

    /// 以外部提供的通道启动探测线程（供宿主把结果转发到 UI 桥）。
    pub fn spawn_with(
        request_rx: Receiver<[i32; 2]>,
        result_tx: std::sync::mpsc::Sender<Option<SnapRect>>,
    ) {
        Self::run_picker(
            false,
            move || request_rx.recv().ok().map(|p| (Instant::now(), p)),
            move |_, _, regions, _| result_tx.send(regions.first().copied()).is_ok(),
        );
    }

    /// 返回从最内层控件到顶层窗口的候选区域。仅传递几何数据。
    pub fn spawn_picker(
        next: impl FnMut() -> Option<(Instant, [i32; 2])> + Send + 'static,
        publish: impl FnMut(Instant, [i32; 2], Vec<SnapRect>, bool) -> bool + Send + 'static,
    ) {
        Self::run_picker(true, next, publish);
    }

    fn run_picker(
        can_retry: bool,
        mut next: impl FnMut() -> Option<(Instant, [i32; 2])> + Send + 'static,
        mut publish: impl FnMut(Instant, [i32; 2], Vec<SnapRect>, bool) -> bool + Send + 'static,
    ) {
        std::thread::Builder::new()
            .name("oxpin-region-detector".into())
            .spawn(move || {
                // 所有 UIA 对象的创建、使用和释放都在本线程完成。
                let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
                let automation = com.then(Controls::new).flatten();
                if let Some(controls) = &automation {
                    // Initialize the same cache shape used for the first hit.
                    // Query only the desktop root. No subtree or window text.
                    // SAFETY: all references and the temporary root stay on this MTA.
                    drop(unsafe {
                        controls
                            .automation
                            .GetRootElementBuildCache(&controls.point_cache)
                    });
                }
                let metrics = std::env::var_os("OXPIN_METRICS").is_some();
                let mut snapshot = Snapshot::default();
                while let Some((session, at)) = next() {
                    let before = snapshot.key;
                    let mut connected = true;
                    let mut regions =
                        regions_at(automation.as_ref(), &mut snapshot, session, at, |initial| {
                            connected = publish(session, at, initial, false);
                            if metrics {
                                eprintln!("[oxpin] early-hit={}us", session.elapsed().as_micros());
                            }
                        });
                    if metrics && before != snapshot.key {
                        eprintln!("[oxpin] window-hit={}us", session.elapsed().as_micros());
                    }
                    if !connected {
                        break;
                    }
                    // Chromium may expose just the whole document before its first
                    // accessibility update. Do not commit that provisional click.
                    if can_retry && snapshot.wait_for_document(session, &regions) {
                        regions.clear();
                    }
                    let retry = before != snapshot.key && snapshot.refresh_at.is_some();
                    if !publish(session, at, regions, retry) {
                        break;
                    }
                }
                drop(automation);
                if com {
                    unsafe { CoUninitialize() };
                }
            })
            .expect("启动 UIA 探测线程失败");
    }

    /// 请求探测物理像素坐标处的吸附矩形（忙时丢弃，无背压堆积）。
    pub fn request(&self, phys: [i32; 2]) {
        let _ = self.request_tx.try_send(phys);
    }

    /// 取出最近一次探测结果。
    pub fn poll(&self) -> Option<Option<SnapRect>> {
        self.result_rx.try_recv().ok()
    }
}

impl SnapRect {
    fn intersect(self, parent: Self) -> Option<Self> {
        Self::from_win32(RECT {
            left: self.x.max(parent.x),
            top: self.y.max(parent.y),
            right: (self.x + self.w).min(parent.x + parent.w),
            bottom: (self.y + self.h).min(parent.y + parent.h),
        })
    }
    fn area(self) -> i64 {
        i64::from(self.w) * i64::from(self.h)
    }
}

fn visible_bounds(hwnd: HWND) -> Option<SnapRect> {
    let mut rect = RECT::default();
    let mut cloaked = 0u32;
    // SAFETY: DWM 接收对应类型的缓冲区与字节数。窗口销毁时回退或跳过。
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return None;
        }
        let _ = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
        if cloaked != 0 {
            return None;
        }
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut rect).cast(),
            size_of::<RECT>() as u32,
        )
        .is_err()
        {
            GetWindowRect(hwnd, &mut rect).ok()?;
        }
    }
    SnapRect::from_win32(rect)
}

fn window_at(point: POINT) -> Option<(HWND, SnapRect)> {
    let skip = crate::window_topmost::OVERLAY.load(Ordering::Acquire);
    // 仅跳过冻结层。设置窗口和它背后的应用仍然可以被选中。
    let mut hwnd = unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) };
    for _ in 0..128 {
        if hwnd.is_invalid() {
            break;
        }
        if hwnd.0 as isize != skip
            && let Some(rect) = visible_bounds(hwnd)
            && rect.contains(point.x, point.y)
        {
            return Some((hwnd, rect));
        }
        hwnd = unsafe { GetWindow(hwnd, GW_HWNDNEXT) }.ok()?;
    }
    None
}

// Leaf HWND controls already expose their final physical rectangle. Querying
// their complete UIA ancestor tree first can delay a cold click substantially.
fn native_leaf(class: &str) -> bool {
    let kind = class
        .strip_prefix("WindowsForms10.")
        .and_then(|s| s.split('.').next())
        .unwrap_or(class);
    ["Button", "Edit", "Static"]
        .iter()
        .any(|item| kind.eq_ignore_ascii_case(item))
}

fn native_children(
    mut hwnd: HWND,
    mut parent: SnapRect,
    point: POINT,
    regions: &mut Vec<SnapRect>,
) -> bool {
    let root = hwnd;
    for _ in 0..SEARCH_MAX_DEPTH {
        let mut local = point;
        let mut rect = RECT::default();
        // 每个父窗口的客户区原点不同，重新从屏幕坐标换算。
        if !unsafe { ScreenToClient(hwnd, &mut local) }.as_bool() {
            break;
        }
        let child =
            unsafe { ChildWindowFromPointEx(hwnd, local, CWP_SKIPINVISIBLE | CWP_SKIPTRANSPARENT) };
        if child.is_invalid()
            || child == hwnd
            || unsafe { GetWindowRect(child, &mut rect) }.is_err()
        {
            break;
        }
        let Some(bounds) = SnapRect::from_win32(rect).and_then(|r| r.intersect(parent)) else {
            break;
        };
        if !bounds.contains(point.x, point.y) {
            break;
        }
        regions.push(bounds);
        hwnd = child;
        parent = bounds;
    }
    if hwnd == root {
        return false;
    }
    let mut class = [0u16; 128];
    // SAFETY: the provided buffer is valid for this synchronous query.
    let n = unsafe { GetClassNameW(hwnd, &mut class) } as usize;
    native_leaf(&String::from_utf16_lossy(&class[..n]))
}

struct Controls {
    automation: IUIAutomation,
    cache: IUIAutomationCacheRequest,
    point_cache: IUIAutomationCacheRequest,
}

impl Controls {
    fn new() -> Option<Self> {
        unsafe {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let cache = automation.CreateCacheRequest().ok()?;
            cache
                .SetAutomationElementMode(AutomationElementMode_None)
                .ok()?;
            cache.AddProperty(UIA_BoundingRectanglePropertyId).ok()?;
            cache.AddProperty(UIA_IsOffscreenPropertyId).ok()?;
            let point_cache = cache.Clone().ok()?;
            point_cache.AddProperty(UIA_ProcessIdPropertyId).ok()?;
            point_cache.AddProperty(UIA_ControlTypePropertyId).ok()?;
            cache.SetTreeScope(TreeScope_Subtree).ok()?;
            cache
                .SetTreeFilter(&automation.ControlViewCondition().ok()?)
                .ok()?;
            Some(Self {
                automation,
                cache,
                point_cache,
            })
        }
    }

    // Only the initial pointer is still on the live desktop. After the
    // overlay appears, stick to the window-scoped snapshot underneath it.
    fn point_hit(&self, hwnd: HWND, window: SnapRect, point: POINT) -> Option<SnapRect> {
        // SAFETY: all UIA references stay in the picker's MTA, and only
        // cached properties are read from the result.
        unsafe {
            if GetAncestor(WindowFromPoint(point), GA_ROOT) != hwnd {
                return None;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let hit = self
                .automation
                .ElementFromPointBuildCache(point, &self.point_cache)
                .ok()?;
            if pid == 0
                || hit.CachedProcessId().ok()? as u32 != pid
                || hit.CachedIsOffscreen().ok()?.as_bool()
                || [
                    UIA_WindowControlTypeId,
                    UIA_PaneControlTypeId,
                    UIA_GroupControlTypeId,
                    UIA_DocumentControlTypeId,
                ]
                .contains(&hit.CachedControlType().ok()?)
            {
                return None;
            }
            let rect = SnapRect::from_win32(hit.CachedBoundingRectangle().ok()?)?;
            fast_target(rect, window, point)
        }
    }

    /// 只向提供程序请求一次几何快照。不依赖父节点有边界，也不保留跨进程控件引用。
    fn rectangles(&self, hwnd: HWND, outer: SnapRect) -> windows::core::Result<Vec<SnapRect>> {
        unsafe {
            let root = self
                .automation
                .ElementFromHandleBuildCache(hwnd, &self.cache)?;
            let mut pending = vec![root];
            let mut rects = Vec::new();
            let mut remaining = MAX_RECTS;
            // Iterate locally cached children even when a parent has no bounds.
            // Never query individual providers while walking the snapshot.
            while let Some(child) = pending.pop() {
                if remaining > 0
                    && let Ok(children) = child.GetCachedChildren()
                {
                    let take = children.Length()?.min(remaining);
                    remaining -= take;
                    for i in (0..take).rev() {
                        if let Ok(next) = children.GetElement(i) {
                            pending.push(next);
                        }
                    }
                }
                if child.CachedIsOffscreen().is_ok_and(|v| v.as_bool()) {
                    continue;
                }
                if let Ok(r) = child.CachedBoundingRectangle()
                    && let Some(rect) = SnapRect::from_win32(r).and_then(|r| r.intersect(outer))
                    && rect.w >= 2
                    && rect.h >= 2
                    && rect != outer
                {
                    rects.push(rect);
                }
            }
            rects.sort_unstable_by_key(|r| (r.area(), r.x, r.y, r.w));
            rects.dedup();
            Ok(rects)
        }
    }
}

#[derive(Default)]
struct Snapshot {
    key: Option<(Instant, HWND, SnapRect)>,
    rects: Vec<SnapRect>,
    refresh_at: Option<Instant>,
    chromium: bool,
    explorer: bool,
}

fn window_class(hwnd: HWND) -> String {
    let mut class = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut class) } as usize;
    String::from_utf16_lossy(&class[..len])
}

impl Snapshot {
    fn wait_for_document(&self, session: Instant, regions: &[SnapRect]) -> bool {
        let Some((start, _, window)) = self.key else {
            return false;
        };
        (self.chromium || self.explorer)
            && self.refresh_at.is_some()
            && start == session
            && regions.last() == Some(&window)
            && regions
                .first()
                .is_some_and(|r| r.area() > window.area() / 2)
    }
    fn load(
        &mut self,
        session: Instant,
        hwnd: HWND,
        outer: SnapRect,
        query: impl FnOnce() -> Vec<SnapRect>,
    ) {
        let key = (session, hwnd, outer);
        if self.key != Some(key) {
            self.rects = query();
            self.key = Some(key);
            let class = window_class(hwnd);
            self.chromium = class.starts_with("Chrome_WidgetWin");
            self.explorer = matches!(class.as_str(), "CabinetWClass" | "ExploreWClass");
            self.refresh_at = (self.chromium
                || self.explorer
                || class.starts_with("Qt")
                || class.starts_with("WeChat"))
            .then(|| Instant::now() + std::time::Duration::from_millis(60));
        } else if self
            .refresh_at
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.refresh_at = None;
            let fresh = query();
            if !fresh.is_empty() {
                self.rects = fresh;
            }
        }
    }
    // A newly opened Explorer can expose the containing DirectUI pane before
    // its header items. A resolved item needs no second tree enumeration.
    fn accept_explorer_hit(
        &mut self,
        session: Instant,
        window: SnapRect,
        at: [i32; 2],
        regions: &[SnapRect],
    ) {
        if self.explorer
            && self
                .key
                .is_some_and(|(id, _, bounds)| id == session && bounds == window)
            && regions
                .iter()
                .any(|r| r.contains(at[0], at[1]) && r.h <= 96 && r.area() <= window.area() / 6)
        {
            self.refresh_at = None;
        }
    }
    fn hits(&self, at: [i32; 2], regions: &mut Vec<SnapRect>) {
        regions.extend(
            self.rects
                .iter()
                .copied()
                .filter(|r| r.contains(at[0], at[1])),
        );
    }
}

/// 部分旧应用只提供 MSAA。仅在 UIA 未给出控件边界时尝试，外部调用不进入渲染线程。
fn accessible_hit(hwnd: HWND, at: [i32; 2], outer: SnapRect, regions: &mut Vec<SnapRect>) {
    use windows::Win32::System::{Com::IDispatch, Variant::VARIANT};
    use windows::Win32::UI::{
        Accessibility::{AccessibleObjectFromWindow, IAccessible},
        WindowsAndMessaging::OBJID_CLIENT,
    };
    use windows::core::Interface;
    let mut raw = std::ptr::null_mut();
    let start = Instant::now();
    // SAFETY: 请求 IAccessible 接口，成功后由包装类型接管返回的引用。
    unsafe {
        if AccessibleObjectFromWindow(hwnd, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut raw)
            .is_err()
            || raw.is_null()
        {
            return;
        }
        let mut current = IAccessible::from_raw(raw);
        for _ in 0..SEARCH_MAX_DEPTH {
            if start.elapsed() >= std::time::Duration::from_millis(16) {
                break;
            }
            let Ok(hit) = current.accHitTest(at[0], at[1]) else {
                break;
            };
            let next = IDispatch::try_from(&hit)
                .and_then(|v| v.cast::<IAccessible>())
                .ok();
            let id = if next.is_some() {
                0
            } else if let Ok(id) = i32::try_from(&hit) {
                id
            } else {
                break;
            };
            let element = next.as_ref().unwrap_or(&current);
            let mut r = SnapRect {
                x: 0,
                y: 0,
                w: 0,
                h: 0,
            };
            if element
                .accLocation(&mut r.x, &mut r.y, &mut r.w, &mut r.h, &VARIANT::from(id))
                .is_ok()
                && r.w >= 2
                && r.h >= 2
                && r.x.checked_add(r.w).is_some()
                && r.y.checked_add(r.h).is_some()
                && let Some(r) = r.intersect(outer)
                && r.contains(at[0], at[1])
            {
                regions.push(r);
            }
            let Some(child) = next else {
                break;
            };
            if child == current {
                break;
            }
            current = child;
        }
    }
}

fn ordered(mut regions: Vec<SnapRect>) -> Vec<SnapRect> {
    // Every rectangle already contains the pointer and is clipped to the
    // same top-level window. UIA siblings can overlap (scrollbars, headers,
    // tab strips). Preserve those alternatives for deliberate wheel selection.
    regions.sort_unstable_by_key(|r| (r.area(), r.y, r.x, r.h, r.w));
    regions.dedup();
    regions
}

fn fast_target(rect: SnapRect, window: SnapRect, point: POINT) -> Option<SnapRect> {
    let rect = rect.intersect(window)?;
    (rect.contains(point.x, point.y)
        && rect.w >= 2
        && rect.h >= 2
        && rect.area() <= window.area() / 3)
        .then_some(rect)
}

fn regions_at(
    controls: Option<&Controls>,
    snapshot: &mut Snapshot,
    session: Instant,
    at: [i32; 2],
    publish: impl FnOnce(Vec<SnapRect>),
) -> Vec<SnapRect> {
    let point = POINT { x: at[0], y: at[1] };
    let Some((hwnd, window)) = window_at(point) else {
        return vec![];
    };
    hit_window(controls, snapshot, session, hwnd, window, at, publish)
}

fn hit_window(
    controls: Option<&Controls>,
    snapshot: &mut Snapshot,
    session: Instant,
    hwnd: HWND,
    window: SnapRect,
    at: [i32; 2],
    publish: impl FnOnce(Vec<SnapRect>),
) -> Vec<SnapRect> {
    let point = POINT { x: at[0], y: at[1] };
    let mut regions = vec![window];
    if native_children(hwnd, window, point, &mut regions) {
        return ordered(regions);
    }
    // Resolve a specific control before enumerating its siblings. Complete
    // the same snapshot afterwards for mouse movement and parent cycling.
    if snapshot.key != Some((session, hwnd, window))
        && let Some(hit) = controls.and_then(|c| c.point_hit(hwnd, window, point))
    {
        let mut initial = regions.clone();
        initial.push(hit);
        let initial = ordered(initial);
        if initial.first() == Some(&hit) {
            regions.push(hit);
            publish(initial);
        }
    }
    snapshot.load(session, hwnd, window, || {
        controls
            .and_then(|c| c.rectangles(hwnd, window).ok())
            .unwrap_or_default()
    });
    snapshot.hits(at, &mut regions);
    snapshot.accept_explorer_hit(session, window, at, &regions);
    if snapshot.rects.is_empty() && controls.is_some() {
        accessible_hit(hwnd, at, window, &mut regions);
    }
    ordered(regions)
}

#[cfg(test)]
mod probe;

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, w: i32, h: i32) -> SnapRect {
        SnapRect { x, y, w, h }
    }

    #[test]
    fn point_preview_requires_a_specific_control_at_the_pointer() {
        let window = rect(-500, 20, 600, 400);
        let point = POINT { x: -490, y: 30 };
        let target = |r| fast_target(r, window, point);
        assert_eq!(target(rect(-520, 10, 70, 90)), Some(rect(-500, 20, 50, 80)));
        assert_eq!(target(window), None);
        assert_eq!(target(rect(-490, 31, 80, 60)), None);
        assert_eq!(target(rect(-490, 28, 1, 12)), None);
        assert_eq!(target(rect(0, 0, 2, 2)), None);
    }

    #[test]
    fn only_explicit_leaf_control_classes_skip_a_cold_tree_walk() {
        for name in [
            "WindowsForms10.BUTTON.app.0.123",
            "Edit",
            "STATIC",
            "Button",
        ] {
            assert!(native_leaf(name));
        }
        for name in [
            "WindowsForms10.Window.8.app",
            "Chrome_RenderWidgetHostHWND",
            "Qt6QWindowIcon",
            "SHELLDLL_DefView",
            "SysListView32",
            "ButtonContainer",
            "",
        ] {
            assert!(!native_leaf(name));
        }
    }
    #[test]
    fn uia_cache_request_is_valid_without_accessing_the_desktop() {
        std::thread::spawn(|| {
            unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.unwrap();
            let initialized = Controls::new().is_some();
            unsafe { CoUninitialize() };
            assert!(initialized);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn crossed_controls_remain_reachable_without_duplicate_steps() {
        let viewport = rect(290, 206, 624, 432);
        let text = rect(826, 408, 80, 19);
        let rail = rect(897, 206, 17, 415);
        assert_eq!(
            ordered(vec![rail, text, viewport, rail]),
            [text, rail, viewport]
        );
        let title = rect(130, 72, 784, 38);
        let tab = rect(417, 70, 497, 35);
        assert_eq!(ordered(vec![title, tab]), [tab, title]);
    }

    #[test]
    fn nested_controls_and_siblings_without_parent_bounds() {
        let window = rect(0, 0, 800, 600);
        let panel = rect(100, 100, 650, 400);
        let button = rect(400, 250, 120, 32);
        let snapshot = Snapshot {
            rects: vec![panel, rect(0, 0, 30, 80), button, rect(101, 240, 290, 60)],
            ..Default::default()
        };
        let mut hits = vec![window, panel];
        snapshot.hits([408, 264], &mut hits);
        assert_eq!(ordered(hits), [button, panel, window]);
    }

    #[test]
    fn clipped_siblings_respect_half_open_edges() {
        let outer = rect(-100, 0, 400, 200);
        let clipped = rect(220, 100, 160, 60).intersect(outer).unwrap();
        assert_eq!(clipped, rect(220, 100, 80, 60));
        assert!(clipped.contains(290, 120));
        assert!(!rect(210, 100, 80, 32).contains(290, 120));
    }

    #[test]
    fn cold_browser_container_waits_for_controls_but_never_blocks_after_refresh() {
        let start = Instant::now();
        let outer = rect(0, 0, 1000, 700);
        let page = rect(4, 70, 992, 630);
        let mut snapshot = Snapshot {
            key: Some((start, HWND::default(), outer)),
            refresh_at: Some(start),
            chromium: true,
            ..Default::default()
        };
        assert!(snapshot.wait_for_document(start, &[page, outer]));
        assert!(!snapshot.wait_for_document(start, &[rect(45, 123, 150, 42), page, outer]));
        assert!(!snapshot.wait_for_document(start + std::time::Duration::from_secs(1), &[outer]));
        assert!(!snapshot.wait_for_document(start, &[rect(0, 0, 900, 640)]));
        snapshot.refresh_at = None;
        assert!(!snapshot.wait_for_document(start, &[page, outer]));
    }

    #[test]
    fn explorer_retries_a_container_but_not_a_header() {
        let start = Instant::now();
        let outer = rect(0, 0, 800, 640);
        let mut s = Snapshot {
            key: Some((start, HWND::default(), outer)),
            explorer: true,
            refresh_at: Some(start),
            ..Default::default()
        };
        let parent = rect(0, 100, 800, 540);
        s.accept_explorer_hit(start, outer, [280, 150], &[parent, outer]);
        assert!(s.wait_for_document(start, &[parent, outer]));
        s.accept_explorer_hit(
            start,
            outer,
            [280, 150],
            &[rect(240, 137, 270, 25), parent, outer],
        );
        assert!(s.refresh_at.is_none());
    }

    #[test]
    fn delayed_elements_refresh_once_without_discarding_previous_geometry_on_error() {
        let t = Instant::now();
        let hwnd = HWND::default();
        let outer = rect(0, 0, 800, 600);
        let mut snapshot = Snapshot::default();
        snapshot.load(t, hwnd, outer, || vec![outer]);
        snapshot.refresh_at = Some(t);
        snapshot.load(t, hwnd, outer, || vec![rect(5, 5, 30, 30)]);
        snapshot.load(t, hwnd, outer, || panic!("不应轮询 UIA"));
        assert_eq!(snapshot.rects, [rect(5, 5, 30, 30)]);
        snapshot.refresh_at = Some(t);
        snapshot.load(t, hwnd, outer, Vec::new);
        assert_eq!(snapshot.rects.len(), 1);
    }

    #[test]
    fn frozen_geometry_expires_on_new_capture_or_window_move() {
        let mut snap = Snapshot::default();
        let t = Instant::now();
        let hwnd = HWND::default();
        let outer = rect(0, 0, 800, 600);
        snap.load(t, hwnd, outer, || vec![outer]);
        snap.load(t, hwnd, outer, || panic!("重复查询"));
        snap.load(t, hwnd, rect(2, 0, 800, 600), Vec::new);
        assert!(snap.rects.is_empty());
        snap.load(
            t + std::time::Duration::from_secs(1),
            hwnd,
            rect(2, 0, 800, 600),
            || vec![outer],
        );
        assert_eq!(snap.rects, [outer]);
    }
}

#[test]
#[ignore = "只查询合成的几何边界，不访问真实窗口"]
fn synthetic_hit_timings() {
    let snapshot = Snapshot {
        rects: (0..4096)
            .map(|n| SnapRect {
                x: n % 64 * 24 - 768,
                y: n / 64 * 16 - 512,
                w: 24,
                h: 16,
            })
            .collect(),
        ..Default::default()
    };
    let mut samples = Vec::with_capacity(10_000);
    for i in 0..10_000 {
        let pt = [(i * 131) % 1536 - 768, (i * 317) % 1024 - 512];
        let start = Instant::now();
        let mut hits = vec![SnapRect {
            x: -768,
            y: -512,
            w: 1536,
            h: 1024,
        }];
        snapshot.hits(pt, &mut hits);
        let result = ordered(hits);
        samples.push(start.elapsed().as_nanos());
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].w, 24);
    }
    samples.sort_unstable();
    eprintln!(
        "synthetic hit 4096 rectangles n=10000 median={}ns p95={}ns max={}ns",
        samples[4999], samples[9499], samples[9999]
    );
}
