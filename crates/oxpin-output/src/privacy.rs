//! Local-only candidate generation. Final output contains opaque pixels only.
use oxpin_capture::CaptureFrame;
use oxpin_ocr::layout::Area;
use regex::Regex;
use std::sync::LazyLock;
pub fn sensitive(text: &str) -> Option<&'static str> {
    static RULES: LazyLock<Vec<(&str, Regex)>> = LazyLock::new(|| {
        [
        ("密钥或凭据",r"(?i)(?:sk[-_][a-z0-9_-]{10,}|gh[pousr]_[a-z0-9]{12,}|bearer.{6,}|api[-_]?key|token[:=]|password[:=]|密码[:：]|eyJ[a-zA-Z0-9_-]{8,}\.)"),
        ("电子邮箱",r"(?i)[\w.+-]+@[\w.-]+\.[a-z]{2,}"),
        ("身份证号",r"(?:^|\D)[1-9]\d{5}(?:19|20)\d{9}[\dxX](?:$|\D)"),
        ("银行卡或长编号",r"(?:^|\D)\d{13,19}(?:$|\D)"),
        ("联系电话",r"(?:^|\D)(?:(?:\+?86)?1[3-9]\d{9}|\+?\d{2,4}\(\d{2,4}\)\d{6,9})(?:$|\D)"),
        ("车牌",r"[京津沪渝冀豫云辽黑湘皖鲁新苏浙赣鄂桂甘晋蒙陕吉闽贵粤青藏川宁琼][A-Za-z][A-Za-z0-9]{5,6}"),
        ("地址或姓名",r"(?:收件人|收货地址|详细地址|家庭地址|住址|姓名|昵称|联系人|配送地址)[:：]|[\p{Han}]{2,}市.{2,}(?:路|街|区|县)")
    ].into_iter().filter_map(|(tag,pattern)|Regex::new(pattern).ok().map(|r|(tag,r))).collect()
    });
    let clean: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let digits = clean.replace('-', "");
    RULES
        .iter()
        .find_map(|(kind, r)| (r.is_match(&clean) || r.is_match(&digits)).then_some(*kind))
}
pub fn mask(img: &mut CaptureFrame, areas: impl IntoIterator<Item = Area>) {
    for area in areas {
        let a = area.pad(4, img.width, img.height);
        for y in a.y..a.bottom() {
            let at = ((y * img.width + a.x) * 4) as usize;
            for p in img.rgba[at..at + a.w as usize * 4].as_chunks_mut::<4>().0 {
                p.copy_from_slice(&[24, 32, 45, 255]);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detect_common_categories_and_skip_normal_text() {
        for s in [
            "a @ example.com",
            "138-0000-1234",
            "账号 token = test",
            "11010120000101001X",
            "卡 6222 1234 5678 1234",
            "京A12345",
            "收件人：甲",
        ] {
            assert!(sensitive(s).is_some(), "{s}");
        }
        assert_eq!(sensitive("本月销售 3012.32"), None);
    }
    #[test]
    fn opaque_mask_clips_to_frame() {
        let mut f = CaptureFrame {
            width: 10,
            height: 10,
            rgba: vec![0; 400],
        };
        mask(
            &mut f,
            [Area {
                x: 9,
                y: 9,
                w: 2,
                h: 2,
            }],
        );
        assert_eq!(&f.rgba[396..], &[24, 32, 45, 255]);
        assert_eq!(&f.rgba[..4], &[0; 4]);
    }
}
