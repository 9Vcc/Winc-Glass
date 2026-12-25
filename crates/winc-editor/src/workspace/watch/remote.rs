//! 远端主机上由服务进程运行的监视程序：读取它报告的变化，以及另外监视公共 Git 目录。
//!
//! 远端主机上由服务进程运行监视程序，经连接读取它的输出，连接断开时由服务进程结束。
//! 消息格式见 `winc_watch` 的说明。

use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;

use super::Pending;

/// 远端主机上的监视：释放时经它结束。
use winc_backend::remote::{Running, Stopper};

/// 已启动，尚未开始监视。
const STARTING: u8 = 0;
/// 正在监视。
const LIVE: u8 = 1;
/// 监视过，之后退出了；或已由 [`Helper`] 释放。
const EXITED: u8 = 2;
/// 未开始监视就退出了，重试也不会成功。
const FAILED: u8 = 3;
/// 超出系统允许的监视数量，重试也不会成功。
const LIMITED: u8 = 4;

/// 运行中的远端监视程序。释放时结束它。
pub(super) struct Helper {
    /// 发给远端主机上的监视的命令，由后台线程写出。
    commands: Option<mpsc::Sender<Vec<u8>>>,
    /// 远端主机上的监视：释放时经它结束。
    remote: Option<Stopper>,
    state: Arc<AtomicU8>,
}

impl Helper {
    /// 读取远端主机上的监视 `running` 的输出，把报告的路径（经 `to_local` 转换）交给 `record`。
    ///
    /// 程序开始监视时要求重新扫描一次，弥补打开目录到开始监视之间的变化；监视之后意外结束时
    /// 同样要求一次。
    ///
    /// # Errors
    ///
    /// 无法创建读写的线程时返回错误。
    pub(super) fn remote(
        running: Running,
        to_local: impl Fn(&str) -> PathBuf + Send + 'static,
        record: impl Fn(Report) + Send + 'static,
    ) -> io::Result<Helper> {
        let stopper = running.stopper();
        // 写出和关闭输入都可能等待停滞的网络，不能在界面线程上进行。线程持有输入，发送端
        // 丢弃后关闭。
        let mut input = running.input();
        let (commands, queued) = mpsc::channel::<Vec<u8>>();
        thread::Builder::new()
            .name("winc-watch 写".into())
            .spawn(move || {
                for command in queued {
                    if input.write_all(&command).is_err() {
                        return;
                    }
                }
            })?;
        Ok(Helper {
            commands: Some(commands),
            remote: Some(stopper),
            state: read(running, to_local, record)?,
        })
    }

    /// 程序是否正在监视。
    pub(super) fn live(&self) -> bool {
        self.state.load(Ordering::Relaxed) == LIVE
    }

    /// 程序是否在监视过之后退出了：连接恢复后重新启动可能成功。
    pub(super) fn exited(&self) -> bool {
        self.state.load(Ordering::Relaxed) == EXITED
    }

    /// 让程序另外监视它所在系统上的目录 `path`。
    pub(super) fn watch(&mut self, path: &str) {
        self.send(b'W', path);
    }

    /// 让程序不再监视它所在系统上的目录 `path`。
    pub(super) fn unwatch(&mut self, path: &str) {
        self.send(b'U', path);
    }

    /// 发送一条命令；程序已退出时什么也不做，退出由读线程发现。
    fn send(&mut self, kind: u8, path: &str) {
        let mut message = vec![kind];
        message.extend_from_slice(path.as_bytes());
        message.push(0);
        if let Some(commands) = &self.commands {
            let _ = commands.send(message);
        }
    }
}

impl Drop for Helper {
    /// 远端主机上的监视由服务进程结束。
    fn drop(&mut self) {
        self.state.store(EXITED, Ordering::Relaxed);
        if let Some(remote) = self.remote.take() {
            remote.stop();
        }
    }
}

/// 在后台线程上读取监视程序的输出 `stdout`，把报告的路径（经 `to_local` 转换）交给 `record`，
/// 返回程序的状态。
///
/// 程序开始监视时要求重新扫描一次，弥补打开目录到开始监视之间的变化；监视之后意外结束时同样
/// 要求一次。
fn read(
    stdout: impl io::Read + Send + 'static,
    to_local: impl Fn(&str) -> PathBuf + Send + 'static,
    record: impl Fn(Report) + Send + 'static,
) -> io::Result<Arc<AtomicU8>> {
    let state = Arc::new(AtomicU8::new(STARTING));
    let shared = Arc::clone(&state);
    thread::Builder::new()
        .name("winc-watch 读".into())
        .spawn(move || {
            for message in BufReader::new(stdout).split(0).map_while(Result::ok) {
                match parse(&message, &to_local) {
                    Some(Report::Started) => {
                        let _ = shared.compare_exchange(
                            STARTING,
                            LIVE,
                            Ordering::Relaxed,
                            Ordering::Relaxed,
                        );
                        record(Report::Rescan);
                    }
                    Some(Report::Limit) => {
                        shared.store(LIMITED, Ordering::Relaxed);
                        record(Report::Limit);
                    }
                    Some(report) => record(report),
                    None => {}
                }
            }
            // 由 `Helper` 释放时状态已经是 `EXITED`，不再报告。
            let exchange =
                |from, to| shared.compare_exchange(from, to, Ordering::Relaxed, Ordering::Relaxed);
            if exchange(LIVE, EXITED).is_ok() {
                record(Report::Rescan);
            } else {
                let _ = exchange(STARTING, FAILED);
            }
        })?;
    Ok(state)
}

/// 监视程序报告的一项内容。
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Report {
    /// 开始监视。
    Started,
    /// 路径发生变化。
    Path(PathBuf),
    /// 需要重新扫描整个目录。
    Rescan,
    /// 超出系统允许的监视数量。
    Limit,
}

/// 解析一条不含结尾 NUL 的消息；未知的消息返回 `None`。
fn parse(message: &[u8], to_local: &impl Fn(&str) -> PathBuf) -> Option<Report> {
    match message.split_first()? {
        (b'S', _) => Some(Report::Started),
        (b'P', path) => Some(Report::Path(to_local(&String::from_utf8_lossy(path)))),
        (b'R', _) => Some(Report::Rescan),
        (b'E', _) => Some(Report::Limit),
        _ => None,
    }
}

/// 把 `report` 记入 `pending`，需要唤醒界面线程时返回 `true`。
pub(super) fn apply(pending: &Mutex<Pending>, base: &Path, report: Report) -> bool {
    let mut pending = pending.lock().unwrap_or_else(PoisonError::into_inner);
    match report {
        Report::Started => {}
        Report::Path(path) => pending.add_paths(base, [path]),
        Report::Rescan => pending.rescan = true,
        Report::Limit => pending.limit = true,
    }
    pending.wake_due()
}
