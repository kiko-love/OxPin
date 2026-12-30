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
