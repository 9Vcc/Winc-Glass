//! 改动文件系统的操作：结果与 `std::fs` 一致。

use std::path::PathBuf;

use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("winc-backend-change-{}", std::process::id()))
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn folders_and_files_are_created_renamed_copied_and_removed() {
    let dir = scratch("basic");
    assert!(create_dir(dir.join("a/b")).is_err(), "上级目录不存在");
    create_dir_all(dir.join("a/b")).unwrap();
    create_dir_all(dir.join("a/b")).unwrap();
    create_dir(dir.join("a/c")).unwrap();

    let file = dir.join("a/b/note.txt");
    create_new(&file, b"one").unwrap();
    // 已有条目时不覆盖，内容不变。
    let error = create_new(&file, b"two").unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(&file).unwrap(), b"one");

    write(&file, "three").unwrap();
    let moved = dir.join("a/c/moved.txt");
    rename(&file, &moved).unwrap();
    assert!(!file.exists());
    assert_eq!(copy(&moved, &file).unwrap(), 5);
    assert_eq!(std::fs::read(&file).unwrap(), b"three");
    remove_file(&moved).unwrap();
    assert!(!moved.exists() && remove_file(&moved).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
