//! 以小样本和真实协议回环覆盖大文件及远端保存时的版本冲突和并发编辑。

use super::*;
use crate::Command;

fn open_large(path: &Path) -> Document {
    let mut doc = Document::open(DocumentId(1), path.to_path_buf()).unwrap();
    let opened = winc_backend::fs::open(path, 0).unwrap();
    let (text, _) = read_large(path, opened, None, false, None).unwrap();
    doc.text = Content::Large(Box::new(text));
    doc
}



#[test]
fn local_large_auto_save_cannot_replace_another_file_or_recreate_a_deleted_one() {
    let dir = crate::test_util::scratch("local-queued-save");
    let path = dir.join("notes.txt");
    std::fs::write(&path, "old").unwrap();
    let mut doc = open_large(&path);
    doc.execute(Command::Insert("saved ".into()), 10, 4);
    let mut job = doc.begin_save().unwrap().unwrap();
    job.keep_deleted();
    let stamp = std::fs::metadata(&path).unwrap().modified().unwrap();
    std::fs::rename(&path, dir.join("previous")).unwrap();
    std::fs::write(&path, "new").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(stamp)
        .unwrap();
    assert!(doc.finish_save(job.run()).is_err());
    assert!(doc.in_conflict() && doc.is_dirty());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");

    // 确认前又被替换。同步保存同样只能认可上次冲突时见过的文件。
    std::fs::rename(&path, dir.join("second")).unwrap();
    std::fs::write(&path, "two").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(stamp)
        .unwrap();
    doc.keep_mine();
    assert!(doc.save().is_err());
    assert!(doc.in_conflict() && doc.is_dirty());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "two");

    doc.keep_mine();
    let mut job = doc.begin_save().unwrap().unwrap();
    job.keep_deleted();
    doc.finish_save(job.run()).unwrap();
    assert!(!doc.is_dirty() && doc.can_save_quietly());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "saved old");

    doc.execute(Command::Insert("again ".into()), 10, 4);
    let mut job = doc.begin_save().unwrap().unwrap();
    job.keep_deleted();
    std::fs::remove_file(&path).unwrap();
    assert!(doc.finish_save(job.run()).is_err());
    assert!(doc.deleted_on_disk() && doc.is_dirty());
    assert!(!path.exists());

    let manual = doc.begin_save().unwrap().unwrap();
    doc.finish_save(manual.run()).unwrap();
    assert!(!doc.is_dirty() && doc.can_save_quietly());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "saved again old");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn local_large_save_rechecks_the_target_before_publishing() {
    let dir = crate::test_util::scratch("local-replaced-during-save");
    let path = dir.join("notes.txt");
    for exists in [false, true] {
        if exists {
            std::fs::write(&path, "old").unwrap();
        }
        let result = write_atomic(&path, false, false, |out| {
            out.write_all(b"editor")?;
            let other = dir.join("replacement");
            std::fs::write(&other, "external")?;
            std::fs::rename(other, &path)
        });
        assert_eq!(
            result.unwrap_err().to_string(),
            t!("editor-original-changed")
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "external");
    }
    std::fs::remove_dir_all(dir).unwrap();
}


