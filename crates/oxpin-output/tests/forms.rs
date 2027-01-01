use oxpin_capture::CaptureFrame;
use oxpin_output::sheet::Sheet;
#[test]
#[ignore = "requires synthetic forms and a configured desktop OCR engine"]
fn forms() {
    let dir = std::path::PathBuf::from(std::env::var_os("OXPIN_FORMS").unwrap());
    let mut complete = [0; 5];
    let mut cells = [0; 5];
    let mut found = [0; 5];
    let mixed_only = std::env::var_os("OXPIN_MIXED_ONLY").is_some();
    let start = std::time::Instant::now();
    for n in 0..200 {
        if mixed_only && n % 5 != 4 {
            continue;
        }
        let image = image::open(dir.join(format!("{n}.png")))
            .unwrap()
            .into_rgba8();
        let f = CaptureFrame {
            width: image.width(),
            height: image.height(),
            rgba: image.into_raw(),
        };
        let blocks = oxpin_ocr::layout::locate(&f.rgba, f.width, f.height).unwrap();
        let sheet = Sheet::detect(&f, &blocks);
        let expected = std::fs::read_to_string(dir.join(format!("{n}.txt"))).unwrap();
        let k = n % 5;
        let shape = sheet.rows.len() == 3
            && sheet.rows.iter().all(|row| row.len() == 3)
            && sheet.rows[0][1].span == if k == 3 { 2 } else { 1 };
        let matched = expected
            .lines()
            .enumerate()
            .filter(|(j, s)| {
                sheet
                    .rows
                    .get(j / 3)
                    .and_then(|r| r.get(j % 3))
                    .is_some_and(|cell| cell.value == *s)
            })
            .count();
        cells[k] += matched;
        found[k] += usize::from(shape);
        complete[k] += usize::from(shape && matched == 9);
        if n == 4 && std::env::var_os("GITHUB_ACTIONS").is_some() {
            eprintln!(
                "FORM-PREVIEW {}",
                sheet.text(true, None, None).replace('\n', " ")
            );
        }
        if (n < 10 || (k == 4 && n < 45)) && matched < 9 {
            eprintln!(
                "FORM-EXAMPLE {n} {}",
                sheet.text(true, None, None).replace('\n', " ")
            );
        }
    }
    for (k, label) in ["grid", "plain", "blank", "merged", "mixed"]
        .iter()
        .enumerate()
    {
        if mixed_only && k != 4 {
            continue;
        }
        eprintln!(
            "FORMS {label} layout={} exact={} cells={} total=40",
            found[k], complete[k], cells[k]
        );
    }
    eprintln!("Form evaluation elapsed {:?}", start.elapsed());
    if mixed_only {
        assert!(found[4] >= 38, "mixed table geometry");
        #[cfg(any(windows, target_os = "macos"))]
        assert!(complete[4] >= 38, "mixed-script cells and decimal amounts");
        #[cfg(target_os = "linux")]
        assert!(
            cells[4] >= 324,
            "at least 90% exact mixed cells including spaces"
        );
        if std::env::var_os("OXPIN_PACKAGED_READER").is_some() {
            assert!(
                complete[4] >= 38,
                "packaged reader must recognize at least 95% of whole tables"
            );
        }
        return;
    }
    assert!(complete[4] >= 38, "mixed table including all nine cells");
    assert!(found[0] >= 38, "grid geometry");
    assert!(complete[0] >= 36, "exact grid including numbers");
}
