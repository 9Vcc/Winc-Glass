//! 更新日志的测试：按版本取舍，以及图片和 HTML 的失效。

use super::*;

#[test]
fn release_notes_and_update_pages_never_point_at_upstream() {
    let cnb = crate::updates::cnb_repo();
    for locale in [
        winc_i18n::Locale::EnUs,
        winc_i18n::Locale::ZhCn,
        winc_i18n::Locale::ZhHant,
    ] {
        let github = notes_url(UpdateSource::GitHub, locale);
        assert!(
            github.starts_with(
                "https://raw.githubusercontent.com/9Vcc/Winc-Glass/winc-glass/release/notes/"
            ),
            "{github}"
        );
        let notes = notes_url(UpdateSource::Cnb, locale);
        assert!(
            notes.starts_with(&format!(
                "https://cnb.cool/{cnb}/-/git/raw/main/release/notes/"
            )),
            "{notes}"
        );
        for url in [github, notes] {
            assert!(!url.contains("DEEIX-AI"), "{url}");
            assert!(!url.contains("winc.si"), "{url}");
        }
    }
    for source in [UpdateSource::GitHub, UpdateSource::Cnb] {
        for url in [
            crate::updates::releases_page(source),
            crate::updates::downloads_page(source),
        ] {
            assert!(!url.contains("DEEIX-AI"), "{url}");
            assert!(!url.contains("winc.si"), "{url}");
        }
    }
}

/// 仓库里的更新日志必须能直接点开显示：第一个非空行就是当前版本的标题。
#[test]
fn shipped_release_notes_start_with_the_current_version() {
    let notes = [
        ("en", include_str!("../../../../release/notes/en.md")),
        ("zh-cn", include_str!("../../../../release/notes/zh-cn.md")),
    ];
    for (locale, text) in notes {
        assert!(
            select(text, &Scope::Since(None), winc_version::VERSION, "missing").is_some(),
            "{locale}: release notes do not start with the current version heading"
        );
    }
}

#[test]
fn images_and_html_are_made_inert_outside_code() {
    let made = |text: &str| inert(text);
    assert_eq!(
        made("- ![图](https://a.example/x.png)\n"),
        "- \\![图](https://a.example/x.png)\n"
    );
    assert_eq!(
        made("<img src=\"https://a.example/x\">\n"),
        "&lt;img src=\"https://a.example/x\">\n"
    );
    // 行内代码和围栏代码块中的内容不变。
    assert_eq!(
        made("输入 `- [ ` 和 `<kbd>`！\n"),
        "输入 `- [ ` 和 `<kbd>`！\n"
    );
    assert_eq!(made("``a ` <b>`` <i>\n"), "``a ` <b>`` &lt;i>\n");
    assert_eq!(
        made("```\n<b> ![x](y)\n```\n<b>\n"),
        "```\n<b> ![x](y)\n```\n&lt;b>\n"
    );
    // 没有结束的反引号是普通文字，其后的内容仍然处理。
    assert_eq!(made("a ` <b>\n"), "a ` &lt;b>\n");
    // 链接、加粗和感叹号不受影响。
    let plain = "- **加粗**、[链接](https://winc.si)，完成！\n";
    assert_eq!(made(plain), plain);
}
