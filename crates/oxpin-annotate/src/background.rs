//! Estimate the pixels under a line of text without repainting its bounding box.
//! OCR boxes include a narrow margin. Their opposite edges give a per-column
//! color guide. Only pixels consistent with the foreground are reconstructed.
type Color = [u8; 3];

fn distance(a: Color, b: Color) -> u32 {
    (0..3).map(|k| u32::from(a[k].abs_diff(b[k]))).sum()
}

fn between(a: Color, b: Color, n: usize, d: usize) -> Color {
    std::array::from_fn(|k| ((a[k] as usize * (d - n) + b[k] as usize * n + d / 2) / d) as u8)
}

fn median(a: Color, b: Color, c: Color) -> Color {
    std::array::from_fn(|k| c[k].clamp(a[k].min(b[k]), a[k].max(b[k])))
}

pub(crate) fn restore(dst: &mut [u8], stride: u32, rect: [u32; 4]) -> Option<Color> {
    let [x, y, w, h] = rect.map(|n| n as usize);
    let offset = |i: usize, j: usize| ((y + j) * stride as usize + x + i) * 4;
    let read = |i, j| {
        let p = offset(i, j);
        [dst[p], dst[p + 1], dst[p + 2]]
    };
    // Avoid unbounded scratch buffers on malformed OCR results.
    if w < 5 || h < 6 || w.checked_mul(h)? > 2_000_000 {
        return None;
    }
    let edge = |i: usize, j| {
        median(
            read(i.saturating_sub(1), j),
            read(i, j),
            read((i + 1).min(w - 1), j),
        )
    };
    let guides: Vec<_> = (0..w).map(|i| (edge(i, 0), edge(i, h - 1))).collect();
    let background = |i: usize, j| between(guides[i].0, guides[i].1, j, h - 1);

    // Use the most contrasting part of the stroke distribution. A lone
    // decorative pixel or border should not choose the whole line's color.
    let mut samples = Vec::with_capacity((w * h / 8).min(16384));
    let step = (w * h / 16384).max(1);
    for index in (w..w * (h - 1)).step_by(step) {
        let (i, j) = (index % w, index / w);
        let c = read(i, j);
        let d = distance(c, background(i, j));
        if d >= 75 {
            samples.push((d, c))
        }
    }
    if samples.len() < 3 {
        return None;
    }
    let n = (samples.len() / 4).max(3);
    samples.select_nth_unstable_by(n - 1, |a, b| b.0.cmp(&a.0));
    let ink = std::array::from_fn(|k| {
        samples[..n]
            .select_nth_unstable_by_key(n / 2, |p| p.1[k])
            .1
            .1[k]
    });

    // Suppress texture by comparing both the direction and the strength
    // of a color change. Thin antialiased edges must touch a strong stroke.
    let mut changes: Vec<_> = (1..w)
        .map(|i| distance(read(i - 1, 0), read(i, 0)))
        .collect();
    let mid = changes.len() / 2;
    let noise = (*changes.select_nth_unstable(mid).1 * 2).clamp(5, 28);
    let mut mask = vec![0u8; w * h];
    let mut count = 0;
    for j in 1..h - 1 {
        for i in 1..w - 1 {
            let c = read(i, j);
            let bg = background(i, j);
            let contrast = distance(bg, ink);
            let d = distance(c, bg);
            if d < noise || contrast < 52 || d + distance(c, ink) > contrast + 64 {
                continue;
            }
            let strong = d >= 48 && d * 5 >= contrast;
            mask[j * w + i] = if strong { 2 } else { 1 };
            count += usize::from(strong);
        }
    }
    if count < 3 || count * 10 > w * h * 7 {
        return None;
    }
    for j in 1..h - 1 {
        for i in 1..w - 1 {
            let p = j * w + i;
            if mask[p] == 1
                && ![p - w, p, p + w]
                    .iter()
                    .any(|&a| mask[a - 1..=a + 1].contains(&2))
            {
                mask[p] = 0;
            }
        }
    }
    // Interpolate between the nearest intact pixels across each stroke.
    // Favor short spans whose endpoints agree after subtracting the gradient.
    for j in 1..h - 1 {
        for i in 1..w - 1 {
            let p = j * w + i;
            if mask[p] == 0 {
                continue;
            }
            let mut best = background(i, j);
            let mut score = usize::MAX;
            for (dx, dy) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
                let seek = |sign: isize| {
                    for n in 1..=16 {
                        let u = i.checked_add_signed(n * dx * sign)?;
                        let v = j.checked_add_signed(n * dy * sign)?;
                        if u >= w || v >= h {
                            return None;
                        }
                        if mask[v * w + u] == 0 {
                            let o = offset(u, v);
                            return Some((
                                n as usize,
                                [dst[o], dst[o + 1], dst[o + 2]],
                                background(u, v),
                            ));
                        }
                    }
                    None
                };
                if let (Some((a, left, lbg)), Some((b, right, rbg))) = (seek(-1), seek(1)) {
                    let mut cost = 6 * (a + b);
                    for k in 0..3 {
                        cost += (i32::from(left[k]) - i32::from(lbg[k]) - i32::from(right[k])
                            + i32::from(rbg[k]))
                        .unsigned_abs() as usize;
                    }
                    if cost < score {
                        score = cost;
                        best = between(left, right, a, a + b);
                    }
                }
            }
            let off = offset(i, j);
            dst[off..off + 3].copy_from_slice(&best);
        }
    }
    Some(ink)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restore_only_the_strokes_on_gradient_and_texture() {
        for texture in [false, true] {
            let mut original = Vec::new();
            for y in 0..36 {
                for x in 0..224 {
                    let grain = if texture {
                        ((x * 3 + y * 7) % 9) as u8
                    } else {
                        0
                    };
                    original.extend_from_slice(&[
                        72 + (x / 2) as u8 + grain,
                        120 + y as u8 + grain,
                        222 - grain,
                        193,
                    ]);
                }
            }
            let mut rgba = original.clone();
            for y in 7..26 {
                for x in 5..211 {
                    if x % 12 < 3 || y == 15 {
                        let o = (y * 224 + x) * 4;
                        rgba[o..o + 3].copy_from_slice(&[18, 21, 46]);
                    }
                }
            }
            assert_eq!(restore(&mut rgba, 224, [3, 3, 218, 28]), Some([18, 21, 46]));
            let mut changed = 0;
            for (a, b) in original
                .as_chunks::<4>()
                .0
                .iter()
                .zip(rgba.as_chunks::<4>().0)
            {
                assert_eq!(a[3], b[3]);
                if a != b {
                    changed += 1
                }
                for k in 0..3 {
                    assert!(a[k].abs_diff(b[k]) <= if texture { 10 } else { 1 });
                }
            }
            assert!(changed < 1300);
        }
    }
    #[test]
    fn avoid_guessing_color_on_a_blank_region() {
        let mut pixels = [185u8; 6400];
        assert!(restore(&mut pixels, 80, [0, 0, 80, 20]).is_none());
        assert_eq!(pixels, [185u8; 6400]);
    }
}
