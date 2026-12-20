//! 本机基础操作的测试：临时文件名的长度，目标被打开时的替换，以及关闭后删除的临时文件。

use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("winc-backend-local-{}", std::process::id()))
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// 回归（Windows）：大文件文档一直开着原文件、文件系统不支持 POSIX 式的替换时，保存曾报拒绝访问。
///
/// 先移开旧文件再换上新文件：换完以后没有留下移开的文件；新文件换不上时旧文件回到原处。
#[test]
fn files_held_open_are_replaced_by_moving_them_aside() {
    let dir = scratch("aside");
    let path = dir.join("big.txt");
    std::fs::write(&path, "old").unwrap();
    let held = std::fs::File::open(&path).unwrap();
    let temp = dir.join("big.txt.tmp");
    std::fs::write(&temp, "new").unwrap();
    replace_aside(&temp, &path).unwrap();
    drop(held);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
    assert_eq!(
        std::fs::read_dir(&dir).unwrap().count(),
        1,
        "移开的旧文件已删掉"
    );

    let missing = dir.join("missing.tmp");
    assert!(replace_aside(&missing, &path).is_err());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "new",
        "旧文件回到原处"
    );
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}
#[test]
fn decode_console_output_keeps_valid_utf8_borrowed() {
    let text = "error: 未找到 node\n";
    let decoded = decode_console_output(text.as_bytes());
    assert!(matches!(decoded, std::borrow::Cow::Borrowed(_)));
    assert_eq!(decoded, text);

    #[cfg(windows)]
    {
        // CP936 (GBK) bytes for "不是内部或外部命令"
        let gbk = b"\xb2\xbb\xca\xc7\xc4\xda\xb2\xbf\xbb\xf2\xcd\xe2\xb2\xbf\xc3\xfc\xc1\xee";
        assert_eq!(
            decode_windows_codepage(gbk, 936).as_deref(),
            Some("不是内部或外部命令")
        );
    }
}
