//! The screenshot portal does not expose global window positions. Infer
//! translation only when visible edges agree with window-local AT-SPI boxes.
//! Retain two edge histograms, never a second copy of the screenshot.
use super::Client;
use std::sync::{Arc, OnceLock, RwLock};

unsafe extern "C" {
    fn ox_portal_tree(out: *mut i32, capacity: i32) -> i32;
}
type Box4 = [i32; 4];
type Node = [i32; 5];
type Hit = (Box4, Vec<Box4>);
static CURRENT: RwLock<Option<Arc<Scene>>> = RwLock::new(None);
#[derive(Clone, Copy, Default)]
struct Edge {
    all: u32,
    strong: u32,
    streak: u32,
}
struct Scene {
    edges: [Vec<Edge>; 2],
    tree: OnceLock<Vec<Window>>,
}
struct Window {
    boxes: Vec<(i32, Box4)>,
}
fn contains([l, t, w, h]: Box4, [x, y]: [i32; 2]) -> bool {
    (l..l + w).contains(&x) && (t..t + h).contains(&y)
}
impl Window {
    fn hit(&self, at: [i32; 2]) -> Option<Hit> {
        let root = self.boxes[0].1;
        if !contains(root, at) {
            return None;
        }
        let mut i = self.boxes.iter().rposition(|(_, r)| contains(*r, at))?;
        let mut items = Vec::new();
        while i > 0 {
            let (parent, rect) = self.boxes[i];
            items.push(rect);
            i = parent as usize;
        }
        Some((root, items))
    }
}
fn profile(pixels: &[u8], w: usize, h: usize) -> [Vec<Edge>; 2] {
    let mut edges = [vec![Edge::default(); w + 1], vec![Edge::default(); h + 1]];
    let pix = pixels.as_chunks::<4>().0;
    // One scan line in four. Ignore the alpha channel and minor shading.
    for (axis, len, rows, step, stride) in [(0, w, h, 1, w), (1, h, w, w, 1)] {
        let counts = &mut edges[axis];
        for row in (0..rows).step_by(4) {
            let mut prev = pix[row * stride];
            for (k, total) in counts.iter_mut().enumerate().take(len).skip(1) {
                let next = pix[row * stride + k * step];
                let contrast = prev[0]
                    .abs_diff(next[0])
                    .max(prev[1].abs_diff(next[1]))
                    .max(prev[2].abs_diff(next[2]));
                total.all += 4 * u32::from(contrast >= 14);
                total.streak = if contrast >= 64 { total.streak + 4 } else { 0 };
                total.strong = total.strong.max(total.streak);
                prev = next;
            }
        }
    }
    edges
}
pub(super) fn clear() {
    if let Ok(mut state) = CURRENT.write() {
        *state = None;
    }
}
pub fn publish_portal(pixels: &[u8], w: u32, h: u32) {
    clear();
    if w == 0 || h == 0 || w > 16384 || h > 16384 || pixels.len() != 4 * w as usize * h as usize {
        return;
    }
    let edges = profile(pixels, w as usize, h as usize);
    if let Ok(mut state) = CURRENT.write() {
        *state = Some(Arc::new(Scene {
            edges,
            tree: OnceLock::new(),
        }));
    }
}
// Search only plausible window origins. The two edges of a contained
// control must both agree. Repeated or ambiguous layouts are not snapped.
fn align(edges: &[Edge], boxes: &[Box4], axis: usize) -> Option<(i32, u32)> {
    let end = edges.len() - 1;
    let span = boxes[0][axis + 2] as usize;
    if span > end || span < 32 {
        return None;
    }
    let extent = boxes[0][3 - axis] as u32;
    let mut best = (0, 0);
    let mut second = 0;
    for offset in 0..=end - span {
        let left = edges[offset].all;
        let right = edges[offset + span].all;
        if left.max(right) < extent / 5 && offset != 0 && offset + span != end {
            continue;
        }
        let mut score = 0;
        for (i, r) in boxes.iter().enumerate() {
            let a = offset + r[axis] as usize;
            let b = a + r[axis + 2] as usize;
            if b > end || b - a < 12 {
                continue;
            }
            let min = (r[3 - axis] as u32).max(24);
            let strength = |x: usize| {
                if x == 0 || x == end {
                    55
                } else {
                    (edges[x].all * 100 / min).min(100)
                }
            };
            // Client-side decorations and server shadows can both have
            // a one-pixel outline. Prefer the opposite high-contrast
            // edges of a visible child over the outer shadow.
            if i > 0
                && r[axis + 2] >= 20
                && r[axis + 2] < boxes[0][axis + 2]
                && edges[a].strong.min(edges[b].strong) * 100 >= 55 * min
            {
                score += 180;
            }
            let (a, b) = (strength(a), strength(b));
            if i == 0 {
                score = a + b;
            } else if a.min(b) >= 45 {
                score += a.min(b);
            }
        }
        if score > best.1 {
            second = best.1;
            best = (offset as i32, score);
        } else {
            second = second.max(score);
        }
    }
    (best.1 >= 140 && best.1 >= second + 15).then_some(best)
}
fn locate(edges: &[Vec<Edge>; 2], tree: &[Node]) -> Option<Window> {
    if tree.len() < 2 || tree[0][1..3] != [0, 0] {
        return None;
    }
    let mut best = None;
    let mut score = 0;
    let mut runner = 0;
    for scale in [1., 1.25, 1.5, 1.75, 2., 2.5, 3.] {
        let transform = Client {
            pid: 0,
            rect: [0; 4],
            scale: [scale; 2],
        };
        let boxes: Vec<_> = tree
            .iter()
            .map(|&[_, x, y, w, h]| transform.to_pixels([x, y, w, h]))
            .collect();
        let Some((x, sx)) = align(&edges[0], &boxes, 0) else {
            continue;
        };
        let Some((y, sy)) = align(&edges[1], &boxes, 1) else {
            continue;
        };
        let rank = sx + sy;
        if rank > score {
            runner = score;
            score = rank;
            best = Some(Window {
                boxes: tree
                    .iter()
                    .zip(boxes)
                    .map(|(node, [l, t, w, h])| (node[0], [x + l, y + t, w, h]))
                    .collect(),
            });
        } else {
            runner = runner.max(rank);
        }
    }
    if score < 425 || score < runner + 25 {
        return None;
    }
    best
}
impl Scene {
    fn resolve(&self) -> Vec<Window> {
        let mut nodes = vec![[0; 5]; 768];
        // SAFETY: Every node occupies five consecutive i32s. No pointers are retained.
        let n = unsafe { ox_portal_tree(nodes.as_mut_ptr().cast(), nodes.len() as i32) };
        nodes.truncate(n.max(0) as usize);
        let mut windows = vec![];
        let mut start = 0;
        while start < nodes.len() {
            let size = 1 + nodes[start + 1..].iter().take_while(|v| v[0] >= 0).count();
            let tree = &mut nodes[start..start + size];
            for node in tree.iter_mut().skip(1) {
                node[0] -= start as i32;
            }
            if let Some(window) = locate(&self.edges, tree) {
                windows.push(window)
            }
            start += size;
        }
        if std::env::var_os("OXPIN_METRICS").is_some() {
            eprintln!(
                "[oxpin] portal alignment nodes={} windows={}",
                nodes.len(),
                windows.len()
            );
        }
        windows
    }
}
pub(super) fn pick(at: [i32; 2]) -> Option<Hit> {
    let scene = CURRENT.read().ok()?.clone()?;
    let mut hits = scene
        .tree
        .get_or_init(|| scene.resolve())
        .iter()
        .filter_map(|w| w.hit(at));
    let first = hits.next()?;
    hits.next().is_none().then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_tree_is_registered_by_edges_and_retains_unpainted_descendant() {
        let mut pix = vec![255; 800 * 560 * 4];
        let mut fill = |x, y, w, h, c| {
            for v in y..y + h {
                pix[(v * 800 + x) * 4..(v * 800 + x + w) * 4].fill(c)
            }
        };
        fill(80usize, 60usize, 600usize, 420usize, 90);
        fill(98, 90, 550, 360, 160);
        fill(448, 360, 164, 52, 50);
        let tree = [
            [-1, 0, 0, 600, 420],
            [0, 18, 30, 550, 360],
            [1, 368, 300, 164, 52],
            [1, 30, 48, 190, 30],
        ];
        let w = locate(&profile(&pix, 800, 560), &tree).unwrap();
        assert_eq!(
            w.hit([116, 110]).unwrap().1,
            [[110, 108, 190, 30], [98, 90, 550, 360]]
        );
        assert!(w.hit([1, 4]).is_none());
        pix.fill(255);
        assert!(locate(&profile(&pix, 800, 560), &tree).is_none());
    }
}
