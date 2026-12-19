//! 命令启动、取消和回收。等待期间保留组长的进程号，直到所有可能发送信号的操作结束。

use std::process::{Child, Command, ExitStatus};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use super::{RunError, pipe};

/// 程序退出后，等待其遗留的子进程释放输出管道的时长（200 毫秒，取自调参）；超时后终止进程组。
const GRACE: Duration = Duration::from_millis(200);

/// 用于取消同一任务下所有运行中程序的句柄。
///
/// 取消在程序启动之前也有效：已经取消时不再启动程序，启动途中取消的立即被终止。
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<Mutex<CancelState>>);

#[derive(Debug, Default)]
struct CancelState {
    cancelled: bool,
    groups: Vec<Arc<Group>>,
}

/// 取消、超时、输出超过上限时共用同一组进程。
#[derive(Debug)]
pub(super) struct Group {
    pub(super) pipes: pipe::PipeStop,
    pub(super) too_large: AtomicBool,
    job: winc_backend::local::ProcessJob,
}

impl Group {
    #[allow(unsafe_code)]
    pub(super) fn kill(&self) {
        self.job.terminate();
    }
}

impl Cancel {
    /// 请求取消：标记为已取消，并终止正在运行的进程组。
    pub fn cancel(&self) {
        let mut state = self.lock();
        state.cancelled = true;
        for group in &state.groups {
            group.pipes.stop();
            group.kill();
        }
    }

    /// 是否已经请求取消。
    pub fn is_cancelled(&self) -> bool {
        self.lock().cancelled
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, CancelState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// 运行结束时只注销当前命令，同一任务的其他命令仍可取消。
pub(super) struct Registration {
    pub(super) cancel: Cancel,
    pub(super) group: Arc<Group>,
}

impl Drop for Registration {
    fn drop(&mut self) {
        self.group.pipes.stop();
        self.cancel
            .lock()
            .groups
            .retain(|group| !Arc::ptr_eq(group, &self.group));
    }
}

/// 启动后立即登记，避免在设置管道和启动读取线程期间遗漏取消请求。
pub(super) fn spawn(
    command: &mut Command,
    cancel: &Cancel,
) -> Result<(Child, Registration), RunError> {
    // 已取消的任务不启动命令；启动期间的取消由登记时的检查处理。
    if cancel.is_cancelled() {
        return Err(RunError::Cancelled);
    }
    let pipes = pipe::PipeStop::new().map_err(RunError::Spawn)?;
    crate::wsl::drop_unset(command);
    let (mut child, job) =
        winc_backend::local::ProcessJob::spawn(command).map_err(RunError::Spawn)?;
    let group = Arc::new(Group {
        job,
        pipes,
        too_large: AtomicBool::new(false),
    });
    let mut state = cancel.lock();
    if state.cancelled {
        drop(state);
        group.kill();
        let _ = child.wait();
        return Err(RunError::Cancelled);
    }
    state.groups.push(group.clone());
    Ok((
        child,
        Registration {
            cancel: cancel.clone(),
            group,
        },
    ))
}

impl Registration {
    /// 先等组长退出并收完两路输出，再注销并回收。超时时由等待线程负责回收。
    pub(super) fn finish<T>(
        self,
        child: Child,
        deadline: Instant,
        stdout: Option<mpsc::Receiver<T>>,
        stderr: mpsc::Receiver<Vec<u8>>,
    ) -> (Result<ExitStatus, RunError>, Option<T>, Vec<u8>) {
        let (sender, exited) = mpsc::sync_channel(0);
        thread::spawn(move || {
            let mut child = child;
            let result = child.wait().map(|_| ());
            if let Err(error) = sender.send((child, result)) {
                let (mut child, _) = error.0;
                let _ = child.wait();
            }
        });
        let wait = deadline.saturating_duration_since(Instant::now());
        let (child, mut status, deadline) = match exited.recv_timeout(wait) {
            Ok((child, result)) => (Some(child), result.map_err(RunError::Spawn), deadline),
            Err(_) => {
                self.group.kill();
                // 普通命令超时仍要收取管道里已有的内容，例如插件已经列出的候选项。
                (None, Err(RunError::Timeout), Instant::now() + GRACE)
            }
        };
        // 输出回调可能还在处理最后一批数据。终止持有管道的子进程后，仍允许回调用完剩余时间。
        let stdout = stdout.and_then(|rx| {
            let value = self.group.collect(&rx, deadline);
            if value.is_none() {
                status = Err(RunError::Timeout);
            }
            value
        });
        // 标准错误仅用于诊断，持有写端的进程不应覆盖已经取得的退出状态。
        let diagnostics = deadline.min(Instant::now() + GRACE * 2);
        let stderr = self.group.collect(&stderr, diagnostics).unwrap_or_else(|| {
            self.group.pipes.stop();
            stderr.recv_timeout(GRACE).unwrap_or_default()
        });
        // 先注销，再回收或断开与等待线程的通道，保证它也不会提前回收组长。
        let cancel = self.cancel.clone();
        let too_large = self.group.too_large.load(Ordering::Relaxed);
        drop(self);
        let result = match child {
            Some(mut child) => status.and(child.wait().map_err(RunError::Spawn)),
            None => Err(RunError::Timeout),
        };
        let result = if cancel.is_cancelled() {
            Err(RunError::Cancelled)
        } else if too_large {
            Err(RunError::TooLarge)
        } else {
            result
        };
        (result, stdout, stderr)
    }
}

impl Group {
    /// 命令已经退出，持有管道的子进程在宽限期结束后仍未退出时终止整组。
    fn collect<T>(&self, receiver: &mpsc::Receiver<T>, deadline: Instant) -> Option<T> {
        let left = || deadline.saturating_duration_since(Instant::now());
        if let Ok(value) = receiver.recv_timeout(left().min(GRACE)) {
            return Some(value);
        }
        self.kill();
        receiver.recv_timeout(left()).ok()
    }
}
