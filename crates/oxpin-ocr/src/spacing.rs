use image::GrayImage;

// Only restore missing separators when the pixels contain a real gap.
// CTC frequently drops a space at a script boundary. Character weights
// estimate its location, while the source image decides whether it exists.
pub(crate) fn restore_spacing(src: &GrayImage, text: String) -> String {
    let cjk = |c: char| matches!(c, '\u{3400}'..='\u{9fff}');
    if !text.chars().any(cjk) || !text.chars().any(|c| c.is_ascii_alphanumeric()) {
        return text;
    }
    let weight = |c: char| -> f32 {
        match c {
            ' ' => 0.33,
            'i' | 'l' | 'I' | 't' | 'j' | '.' | ':' | ',' | '!' => 0.3,
            'w' | 'm' | 'W' | 'M' | '@' => 0.9,
            'A'..='Z' => 0.68,
            _ if c.is_ascii() => 0.56,
            _ => 1.,
        }
    };
    let total = text.chars().map(weight).sum::<f32>();
    let mut columns = vec![false; src.width() as usize];
    let (mut top, mut bottom) = (src.height(), 0);
    let paper = src[(0, 0)][0];
    for (x, y, p) in src.enumerate_pixels() {
        if p[0].abs_diff(paper) > 38 {
            columns[x as usize] = true;
            top = top.min(y);
            bottom = bottom.max(y + 1);
        }
    }
    let height = bottom.saturating_sub(top);
    if height < 8 {
        return text;
    }
    let Some(left) = columns.iter().position(|&v| v) else {
        return text;
    };
    let right = columns.iter().rposition(|&v| v).unwrap_or(left);
    let mut output = String::new();
    let mut x = 0.;
    let mut prev = ' ';
    let mut consumed = left;
    for c in text.chars() {
        let switch = (cjk(prev) && c.is_ascii_alphanumeric())
            || ((prev.is_ascii_alphanumeric() || matches!(prev, '%' | ')')) && cjk(c));
        let word = (prev.is_ascii_alphabetic() && c.is_ascii_digit())
            || (prev.is_ascii_digit() && c.is_ascii_alphabetic())
            || (prev.is_ascii_alphanumeric() && c == '(');
        if switch || word {
            let center = left as f32 + x / total * (right - left) as f32;
            let near = height as f32 * 0.55;
            let min_gap = height as f32 * if switch { 0.26 } else { 0.34 };
            let mut gap = 0;
            for (i, &ink) in columns.iter().enumerate().take(right + 1).skip(consumed) {
                if ink {
                    if gap as f32 >= min_gap
                        && ((i as f32 - gap as f32 * 0.5) - center).abs() <= near
                    {
                        output.push(' ');
                        consumed = i;
                        break;
                    }
                    gap = 0;
                } else {
                    gap += 1
                }
            }
        }
        output.push(c);
        prev = c;
        x += weight(c);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spacing_requires_a_visible_gap_and_preserves_identifiers() {
        let mut img = GrayImage::new(70, 20);
        for y in 2..18 {
            for x in 2..68 {
                img[(x, y)][0] = 255
            }
        }
        let raw = "工单ID00123".to_owned();
        assert_eq!(restore_spacing(&img, raw.clone()), raw);
        for y in 2..18 {
            for x in 22..28 {
                img[(x, y)][0] = 0
            }
        }
        assert_eq!(restore_spacing(&img, raw), "工单 ID00123");
        assert_eq!(restore_spacing(&img, "ID00123".to_owned()), "ID00123");
        assert_eq!(restore_spacing(&img, "0128.60".to_owned()), "0128.60");
    }
}
