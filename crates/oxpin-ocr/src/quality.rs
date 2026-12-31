//! Real recognition scores, with disjoint tuning and validation text.
use crate::recognize;
use std::time::Instant;

fn distance(reference: &[char], observed: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=observed.len()).collect();
    for (i, left) in reference.iter().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, right) in observed.iter().enumerate() {
            let before = row[j + 1];
            row[j + 1] = (diag + usize::from(left != right)).min(1 + row[j].min(before));
            diag = before;
        }
    }
    row[observed.len()]
}
#[test]
fn counts_substitutions_and_missing_glyphs() {
    let chars = |s: &str| s.chars().collect::<Vec<_>>();
    assert_eq!(distance(&chars("测试中"), &chars("测式")), 2);
    assert_eq!(distance(&chars("a"), &chars("a0")), 1);
    assert_eq!(distance(&chars("€"), &chars("€")), 0);
}
#[test]
#[ignore = "Requires New-OcrSamples.ps1 and Windows Simplified Chinese OCR"]
fn labeled_text() {
    let root = std::path::PathBuf::from(std::env::var_os("OXPIN_OCR_FIXTURES").unwrap());
    let cases = std::fs::read_to_string(root.join("labels.txt")).unwrap();
    assert_eq!(cases.lines().count(), 96);
    let chars = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<Vec<_>>();
    for (batch, rows) in cases.lines().collect::<Vec<_>>().chunks(48).enumerate() {
        let (mut errors, mut count, mut exact, mut readable) = (0, 0, 0, 0);
        let mut durations = Vec::new();
        for row in rows {
            let mut fields = row.splitn(3, '|');
            let name = fields.next().unwrap();
            let _size = fields.next().unwrap();
            let label = fields.next().unwrap();
            let img = image::open(root.join(name)).unwrap().to_rgba8();
            let timer = Instant::now();
            let actual = recognize(&img, img.width(), img.height()).unwrap_or_default();
            durations.push(timer.elapsed().as_micros());
            let target = chars(label);
            let edits = distance(&target, &chars(&actual));
            eprintln!("fixture={name} errors={edits} chars={}", target.len());
            errors += edits;
            count += target.len();
            exact += usize::from(edits == 0);
            readable += usize::from(!actual.is_empty());
        }
        durations.sort_unstable();
        eprintln!(
            "batch={batch} exact={exact}/48 errors={errors}/{count} CER={:.2}% p50={}us p95={}us",
            (errors as f64 * 100.) / count as f64,
            (durations[23] + durations[24]) / 2,
            durations[45]
        );
        assert!(readable >= 44 && errors * 4 < count);
    }
}

#[test]
#[ignore = "Requires the verified mobile model and synthetic mixed text fixtures"]
fn mixed_text() {
    use super::{Apartment, RO_INIT_MULTITHREADED, RoInitialize, grayscale, mobile, windows_text};
    // SAFETY: the apartment is scoped to this synchronous test.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.unwrap();
    let _guard = Apartment;
    let root = std::path::PathBuf::from(std::env::var_os("OXPIN_OCR_MIXED").unwrap());
    let atlas = image::open(root.join("mixed.png")).unwrap().to_rgba8();
    let labels = std::fs::read_to_string(root.join("mixed.txt")).unwrap();
    let extra = std::env::var_os("OXPIN_EXTRA").is_some();
    assert_eq!(labels.lines().count(), if extra { 96 } else { 112 });
    let lang = super::engine()
        .and_then(|e| e.RecognizerLanguage()?.LanguageTag())
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    let compare = lang.starts_with("zh");
    eprintln!("windows-language={lang} compare={compare}");
    let chars = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<Vec<_>>();
    for (group, rows) in labels
        .lines()
        .collect::<Vec<_>>()
        .chunks(if extra { 32 } else { 96 })
        .enumerate()
    {
        let (mut edits, mut total, mut exact, mut accelerated, mut preserved) = (0, 0, 0, 0, 0);
        let mut times = Vec::new();
        let mut strict = 0;
        let mut digits = 0;
        for (i, row) in rows.iter().enumerate() {
            let mut fields = row.splitn(5, '|');
            let mut number = || fields.next().unwrap().parse::<u32>().unwrap();
            let (size, y, w, h) = (number(), number(), number(), number());
            let label = fields.next().unwrap().replace('~', "\n");
            let image = image::imageops::crop_imm(&atlas, 0, y, w, h).to_image();
            let clock = Instant::now();
            let gray = grayscale(&image, w, h).unwrap();
            let model = mobile::recognize(&gray);
            let used = model.is_some();
            accelerated += usize::from(used);
            let actual = model.unwrap_or_else(|| windows_text(gray.clone()).unwrap_or_default());
            let us = clock.elapsed().as_micros();
            strict += usize::from(label == actual);
            let numbers = |s: &str| {
                s.chars()
                    .filter(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
                    .collect::<String>()
            };
            digits += usize::from(numbers(&label) == numbers(&actual));

            let target = chars(&label);
            let error = distance(&target, &chars(&actual));
            let before = if compare {
                distance(&target, &chars(&windows_text(gray).unwrap_or_default())) as i32
            } else {
                -1
            };
            let line_count = actual.lines().count();
            preserved += usize::from(line_count == label.lines().count());
            let n = target.len();
            eprintln!("MIXED {group},{i},{size},{n},{before},{error},{line_count},{used},{us}");
            if i > 0 {
                times.push(us);
            }
            edits += error;
            total += n;
            exact += usize::from(error == 0);
        }
        times.sort_unstable();
        let n = rows.len();
        let p95 = times[(times.len() * 95).div_ceil(100) - 1];
        eprintln!(
            "mixed-group={group} n={n} strict={strict} digits={digits} model={accelerated} lines={preserved} exact={exact} errors={edits}/{total} p95={p95}us"
        );
        assert!(
            accelerated * 10 >= n * 9,
            "model unavailable or rejected most inputs"
        );
        assert!(
            edits * 10 < total && preserved * 10 >= n * 9,
            "mixed text recognition regression"
        );
    }
}
