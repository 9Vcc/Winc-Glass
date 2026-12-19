//! 单实例转交的测试：消息编解码与版本兼容、套接字路径、规范路径与目录权限。

use super::*;

/// 打开 `path` 的目标；`line`、`col` 从 0 起，同消息中的写法。
fn target(path: &str, line: Option<usize>, col: Option<usize>) -> Target {
    Target {
        path: PathBuf::from(path),
        pos: line.map(|line| TargetPos::point(line as i64 + 1, col.map(|col| col + 1))),
    }
}

#[test]
fn only_one_winc_waits_for_launches_and_gets_them() {
    let lock = AppLock::acquire().expect("拿到整个应用的锁");
    assert!(AppLock::acquire().is_none(), "同时只有一个 winc 拿得到");
    // 锁被持有时把目标交给持有者，对方拒绝时自己打开。
    assert!(matches!(claim(|| Handoff::Accepted), Claim::Forwarded));
    assert!(matches!(claim(|| Handoff::Refused), Claim::Own(None)));

    let (tx, rx) = std::sync::mpsc::channel();
    let listener = Listener::bind_app(move |launch, answer| {
        if answer.send(true).is_ok() {
            let _ = tx.send((launch, answer));
        }
    })
    .unwrap();
    // 没有目标也交：对方把当前窗口切到前台。激活令牌和要比较的文件随目标一起交出。
    let diff = Diff {
        left: PathBuf::from("/p/a"),
        right: PathBuf::from("/p/b"),
    };
    for (targets, diffs, token) in [
        (vec![target("/p/q", None, None)], Vec::new(), None),
        (Vec::new(), Vec::new(), None),
        (Vec::new(), Vec::new(), Some("winc-token")),
        (Vec::new(), vec![diff], Some("winc-token")),
    ] {
        let launch = Launch {
            targets,
            diffs,
            token: token.map(str::to_owned),
            ..Launch::default()
        };
        assert_eq!(forward_to_app(&launch), Handoff::Accepted);
        let (got, _) = rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
        assert_eq!(got, launch);
    }

    // 要求等待时，对方丢弃答复通道之前一直等着。
    let waiting = Launch {
        wait: true,
        ..Launch::with_targets(vec![target("/p/q", None, None)])
    };
    let caller = std::thread::spawn({
        let waiting = waiting.clone();
        move || forward_to_app(&waiting)
    });
    let (got, answer) = rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
    assert_eq!(got, waiting);
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(!caller.is_finished());
    drop(answer);
    assert_eq!(caller.join().unwrap(), Handoff::Accepted);

    drop(listener);
    assert_ne!(
        forward_to_app(&Launch::default()),
        Handoff::Accepted,
        "不再等了：新进程自己开"
    );
    drop(lock);
    // 其他测试启动外部程序时，子进程在 exec 之前短暂继承锁文件的描述符，等它释放。
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
    let mut again = AppLock::acquire();
    while again.is_none() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
        again = AppLock::acquire();
    }
    assert!(again.is_some(), "放开以后别的 winc 能拿到");
}

/// 回归：消息不限长度时会全部读进内存；管道上的长度前缀超过上限时不读消息，也不交给界面线程。
#[test]
fn oversized_pipe_messages_are_dropped() {
    let message = encode(&Launch {
        targets: vec![target(r"C:\p", None, None)],
        ..Launch::default()
    });
    let framed = |length: u64| {
        let mut bytes = length.to_le_bytes().to_vec();
        bytes.extend_from_slice(&message);
        std::io::Cursor::new(bytes)
    };
    let read = |mut bytes| imp::read_message(&mut bytes);
    assert_eq!(read(framed(message.len() as u64)).unwrap().targets.len(), 1);
    assert_eq!(read(framed(imp::MESSAGE_LIMIT + 1)), None);
    assert_eq!(read(framed(message.len() as u64 + 1)), None, "读不全");
}
