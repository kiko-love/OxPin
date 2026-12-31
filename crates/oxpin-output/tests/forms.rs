use oxpin_capture::CaptureFrame;
use oxpin_output::sheet::Sheet;
#[test]
#[ignore = "requires generated non-private forms and the bundled recognition model"]
fn forms() {
    let dir = std::path::PathBuf::from(std::env::var_os("OXPIN_FORMS").unwrap());
    let mut complete = [0; 5];
    let mut cells = [0; 5];
    let mut found = [0; 5];
    for n in 0..200 {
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
        if n < 10 && matched < 9 {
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
        eprintln!(
            "FORMS {label} layout={} exact={} cells={} total=40",
            found[k], complete[k], cells[k]
        );
    }
    assert!(found[0] >= 38, "grid geometry");
    assert!(complete[0] >= 36, "exact grid including numbers");
}
