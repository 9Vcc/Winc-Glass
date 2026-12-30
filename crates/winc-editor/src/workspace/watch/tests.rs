//! 目录监视的测试：只上报仓库状态文件（以及 `.git` 本身）之外的变化、变化过多时改为重扫、隐藏
//! 目录的变化被丢弃、附属工作树能看到主仓库 `.git` 的变化。

use std::fs;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::*;
use crate::test_util::scratch;

/// 等待通知送达 `want` 中的全部路径（系统发送通知有延迟，最长等 10 秒），返回累积的所有路径。
fn wait_for(watcher: &Watcher, woken: &mpsc::Receiver<()>, want: &[&Path]) -> Vec<PathBuf> {
    let mut seen = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !want.iter().all(|w| seen.iter().any(|p: &PathBuf| p == w)) {
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(
            woken.recv_timeout(left).is_ok(),
            "没等到 {want:?}，只有 {seen:?}"
        );
        seen.extend(watcher.take().paths);
    }
    seen
}

/// 监视线程一边送通知、界面线程一边改监视的目录时不会互相等待：系统监视器处理改动时要等监视线程
/// 回复，而监视线程送通知时要拿累积变化的锁，改动期间不能拿着这把锁。
#[test]
fn changing_the_git_directory_while_events_arrive_does_not_deadlock() {
    let dir = scratch("watch-deadlock");
    let (folder, git) = (dir.join("folder"), dir.join("main/.git"));
    fs::create_dir_all(&folder).unwrap();
    fs::create_dir_all(git.join("refs")).unwrap();
    let mut watcher = Watcher::start(&folder, || {}).unwrap();

    let writing = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let writer = {
        let (writing, folder) = (Arc::clone(&writing), folder.clone());
        std::thread::spawn(move || {
            let mut i = 0u32;
            while writing.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = fs::write(folder.join(format!("{}.txt", i % 8)), "x");
                i += 1;
            }
        })
    };
    let (done, finished) = mpsc::channel();
    let git_dir = git.clone();
    std::thread::spawn(move || {
        // 重启系统监视的耗时因系统而异（实测单轮从不足 1 毫秒到约 0.4 秒），轮数和时间都设上限：
        // 死锁发生在某一轮之内，表现为这个线程不再结束，与总轮数无关。
        let until = Instant::now() + Duration::from_secs(1);
        for _ in 0..30 {
            watcher.watch_git_dir(Some(&git_dir));
            watcher.watch_git_dir(None);
            if Instant::now() >= until {
                break;
            }
        }
        let _ = done.send(());
    });
    let result = finished.recv_timeout(Duration::from_secs(30));
    writing.store(false, std::sync::atomic::Ordering::Relaxed);
    let _ = writer.join();
    assert!(result.is_ok(), "改监视的目录时卡住了");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn too_many_changes_become_a_rescan() {
    let dir = scratch("overflow");
    let (sender, woken) = mpsc::channel();
    let watcher = Watcher::start(&dir, move || {
        let _ = sender.send(());
    })
    .unwrap();
    fs::write(dir.join("ready.txt"), "x").unwrap();
    wait_for(&watcher, &woken, &[&dir.join("ready.txt")]);
    // 写一个文件可能先后报几次（Windows 上新建、修改各一次）：等晚到的都收完，下面收到的唤醒才是
    // `one.txt` 引起的。
    while woken.recv_timeout(Duration::from_millis(300)).is_ok() {
        watcher.take();
    }

    // 直接向累积的集合写入超过 `MAX_PATHS` 个路径，不必真的改动数千个文件。
    {
        let mut pending = watcher.pending.lock().unwrap();
        pending
            .paths
            .extend((0..=MAX_PATHS).map(|i| dir.join(i.to_string())));
    }
    fs::write(dir.join("one.txt"), "x").unwrap();
    woken.recv_timeout(Duration::from_secs(10)).unwrap();
    let changes = watcher.take();
    assert!(changes.rescan);
    assert!(changes.paths.len() <= 1, "{}", changes.paths.len());

    // 取走后状态清空，下一批变化会重新唤醒界面线程。`one.txt` 的通知可能晚到一次（Windows 上新建、
    // 修改各一次），除此之外不留下任何内容。
    let rest = watcher.take();
    assert!(!rest.rescan);
    assert!(!rest.git);
    assert!(
        rest.paths.iter().all(|p| p.ends_with("one.txt")),
        "{:?}",
        rest.paths
    );

    let _ = fs::remove_dir_all(&dir);
}

/// 非递归监视工作区外文档的父目录时：保留该目录及其直接子项（含隐藏文件与 `.git` 内文件），
/// 过滤掉更深层子目录的事件，也不触发 Git 刷新。
#[test]
fn shallow_pending_records_only_direct_children_without_hiding_files() {
    let base = Path::new("/external/.git");
    let mut pending = Pending {
        shallow: true,
        ..Pending::default()
    };
    pending.add_paths(
        base,
        [
            base.join("config"),
            base.join(".env"),
            base.to_path_buf(),
            base.join("nested/deep.txt"),
        ],
    );
    assert!(pending.paths.contains(&base.join("config")));
    assert!(pending.paths.contains(&base.join(".env")));
    assert!(pending.paths.contains(base));
    assert!(!pending.paths.contains(&base.join("nested/deep.txt")));
    assert!(pending.git.is_none());
}
