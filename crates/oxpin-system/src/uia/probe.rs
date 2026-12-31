//! 只读几何基准。显式指定 PID，绝不激活目标窗口、移动光标、读控件文字或截图。
use super::*;
use std::time::Duration;
use windows::Win32::UI::Accessibility::TreeScope_Descendants;
use windows::Win32::{
    Foundation::LPARAM,
    UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetWindowThreadProcessId},
};

unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> windows::core::BOOL {
    let list = unsafe { &mut *(data.0 as *mut Vec<(u32, HWND)>) };
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    list.push((pid, hwnd));
    true.into()
}

fn reference(uia: &Controls, hwnd: HWND, outer: SnapRect) -> windows::core::Result<Vec<SnapRect>> {
    // 独立的一次扁平查询产生候选真值，不通过被测路径获取。
    unsafe {
        let root = uia.automation.ElementFromHandle(hwnd)?;
        let req = uia.automation.CreateCacheRequest()?;
        req.AddProperty(UIA_BoundingRectanglePropertyId)?;
        req.AddProperty(UIA_IsOffscreenPropertyId)?;
        req.AddProperty(UIA_ControlTypePropertyId)?;
        let all = root.FindAllBuildCache(
            TreeScope_Descendants,
            &uia.automation.ControlViewCondition()?,
            &req,
        )?;
        let mut result = Vec::new();
        for i in 0..all.Length()?.min(1000) {
            let node = all.GetElement(i)?;
            if node.CachedIsOffscreen()?.as_bool() {
                continue;
            }
            if [
                UIA_WindowControlTypeId,
                UIA_PaneControlTypeId,
                UIA_GroupControlTypeId,
                UIA_DocumentControlTypeId,
            ]
            .contains(&node.CachedControlType()?)
            {
                continue;
            }
            let Some(r) = SnapRect::from_win32(node.CachedBoundingRectangle()?)
                .and_then(|r| r.intersect(outer))
            else {
                continue;
            };
            if r.w >= 8 && r.h >= 8 && r.area() < outer.area() / 3 && !result.contains(&r) {
                result.push(r);
            }
        }
        Ok(result)
    }
}

#[test]
#[ignore = "需要 OXPIN_PROBE_PID 指定可访问的窗口进程，仅输出几何汇总"]
fn real_window_geometry() {
    let ids: Vec<u32> = std::env::var("OXPIN_PROBE_PID")
        .unwrap()
        .split(',')
        .filter_map(|s| s.parse().ok())
        .collect();
    let mut list: Vec<(u32, HWND)> = Vec::new();
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).unwrap();
        EnumWindows(Some(collect), LPARAM((&raw mut list) as isize)).unwrap();
    }
    let uia = Controls::new().unwrap();
    let comparison = std::env::var_os("OXPIN_REFERENCE_RECTS").map(|path| {
        std::fs::read_to_string(path)
            .unwrap()
            .lines()
            .map(|row| {
                let [x, y, w, h]: [i32; 4] = row
                    .split_whitespace()
                    .map(|s| s.parse().unwrap())
                    .collect::<Vec<_>>()
                    .try_into()
                    .unwrap();
                SnapRect { x, y, w, h }
            })
            .collect::<Vec<_>>()
    });
    for (pid, hwnd) in list {
        if !ids.contains(&pid) {
            continue;
        }
        let Some(bounds) = visible_bounds(hwnd) else {
            continue;
        };
        if bounds.w < 180 || bounds.h < 30 {
            continue;
        }
        let mut class = [0u16; 128];
        let n = unsafe { GetClassNameW(hwnd, &mut class) };
        let class = String::from_utf16_lossy(&class[..n as usize]);
        eprintln!(
            "probe pid={pid} class={class} size={}x{}",
            bounds.w, bounds.h
        );
        let mut snapshot = Snapshot::default();
        let session = Instant::now();
        let mut early = None;
        let target = std::env::var("OXPIN_PROBE_POINT")
            .ok()
            .and_then(|p| {
                let (x, y) = p.split_once(',')?;
                let at = [x.parse().ok()?, y.parse().ok()?];
                bounds.contains(at[0], at[1]).then_some(at)
            })
            .unwrap_or([bounds.x + bounds.w / 2, bounds.y + bounds.h / 2]);
        let complete = hit_window(
            Some(&uia),
            &mut snapshot,
            session,
            hwnd,
            bounds,
            target,
            |hits| early = Some((session.elapsed().as_micros(), hits[0])),
        );
        let full_us = session.elapsed().as_micros();
        if let Some((us, hit)) = early {
            eprintln!(
                "point-first={us}us size={}x{} first-match={} in-stack={}",
                hit.w,
                hit.h,
                complete.first() == Some(&hit),
                complete.contains(&hit)
            );
        }
        eprintln!(
            "first-request={}us geometry={}",
            full_us,
            snapshot.rects.len()
        );
        if snapshot.refresh_at.is_some() {
            std::thread::sleep(Duration::from_millis(175));
            let clock = Instant::now();
            let _ = hit_window(
                Some(&uia),
                &mut snapshot,
                session,
                hwnd,
                bounds,
                [bounds.x + bounds.w / 2, bounds.y + bounds.h / 2],
                |_| {},
            );
            eprintln!(
                "refresh={}us geometry={}",
                clock.elapsed().as_micros(),
                snapshot.rects.len()
            );
        }
        let expected = reference(&uia, hwnd, bounds).unwrap_or_default();
        if let Some((_, hit)) = early {
            eprintln!(
                "point-reference={} area={}x{}",
                expected.contains(&hit),
                hit.w,
                hit.h
            );
        }
        let mut times = Vec::new();
        let mut exact = 0;
        let mut leaf = 0;
        let mut specific = 0;
        let mut other = 0;
        let mut leaf_misses = std::collections::BTreeMap::new();
        let mut depth = 0;
        let limit = if std::env::var_os("OXPIN_PROBE_ALL").is_some() {
            240
        } else {
            40
        };
        let count = expected.len().min(limit);
        for i in 0..if count == 0 { 9 } else { count } {
            let target = if let Some(ix) = (i * expected.len()).checked_div(count) {
                expected[ix]
            } else {
                SnapRect {
                    x: bounds.x + bounds.w * ((i % 3) as i32 * 2 + 1) / 6,
                    y: bounds.y + bounds.h * ((i / 3) as i32 * 2 + 1) / 6,
                    w: 1,
                    h: 1,
                }
            };
            let at = [target.x + target.w / 2, target.y + target.h / 2];
            let time = Instant::now();
            let hits = hit_window(Some(&uia), &mut snapshot, session, hwnd, bounds, at, |_| {});
            times.push(time.elapsed().as_micros());
            if hits.len() > 1 {
                specific += 1;
            }
            if comparison.as_ref().is_some_and(|all| all.contains(&target)) {
                other += 1;
            }
            if hits.contains(&target) {
                exact += 1;
            }
            if hits.first() == Some(&target) {
                leaf += 1;
            } else if let Some(inner) = hits.first() {
                *leaf_misses
                    .entry((target.w, target.h, inner.w, inner.h))
                    .or_insert(0) += 1;
            }
            depth = depth.max(hits.len());
            std::thread::sleep(Duration::from_millis(12));
        }
        if comparison.is_some() {
            eprintln!("reference matching rectangles={other}");
        }
        eprintln!(
            "first={}us rects={} misses={leaf_misses:?}",
            times[0],
            snapshot.rects.len()
        );
        times.sort_unstable();
        eprintln!(
            "controls={} samples={} leaf={leaf} exact={exact} subwindow={specific} depth={depth} median={}us p95={}us",
            expected.len(),
            times.len(),
            times[times.len() / 2],
            times[(times.len() * 95).div_ceil(100) - 1]
        );
    }
    drop(uia);
    unsafe { CoUninitialize() };
}
