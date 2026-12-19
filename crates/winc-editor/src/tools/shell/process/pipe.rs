//! 输出管道等待数据时同时等待停止信号，脱离进程组的写端不会阻止读取线程退出。

use std::io::{self, Read};
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Instant;

use std::os::windows::io::AsHandle as PipeHandle;
pub(super) use winc_backend::local::PipeStop;

pub(super) struct Pipe<R> {
    reader: R,
    group: Arc<super::Group>,
    pub(super) deadline: Option<Instant>,
}

impl<R> Pipe<R> {
    pub(super) fn new(reader: R, group: &Arc<super::Group>) -> Self {
        Self {
            reader,
            group: group.clone(),
            deadline: None,
        }
    }
}

impl<R: Read + PipeHandle> Read for Pipe<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let wait = match self.deadline {
            Some(deadline) => {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                Some(left.as_nanos().div_ceil(1_000_000).min(i32::MAX as u128) as u32)
            }
            None => None,
        };
        self.group.pipes.read(self.reader.as_handle(), buf, wait)
    }
}

impl<R: Read + PipeHandle> Pipe<R> {
    /// 分块消费输出，消费失败时终止命令，避免写端永远等待。
    pub(super) fn consume(
        mut self,
        mut sink: impl FnMut(&[u8]) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut buf = vec![0; 64 << 10];
        loop {
            match self.read(&mut buf) {
                Ok(0) => return Ok(()),
                Ok(n) => {
                    if let Err(error) = sink(&buf[..n]) {
                        if error.kind() == io::ErrorKind::FileTooLarge {
                            self.group.too_large.store(true, Ordering::Relaxed);
                        }
                        self.group.kill();
                        return Err(error);
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
    }
}

/// 两路输出分别在后台读取。未指定上限时只交给回调，不在内存中保留副本。
pub(super) fn capture(
    reader: Option<impl Read + PipeHandle + Send + 'static>,
    group: &Arc<super::Group>,
    watch: Option<super::Watch>,
    limit: Option<usize>,
) -> mpsc::Receiver<Vec<u8>> {
    let (sender, receiver) = mpsc::channel();
    if let Some(reader) = reader {
        let pipe = Pipe::new(reader, group);
        thread::spawn(move || {
            let mut out = Vec::new();
            let _ = pipe.consume(|data| {
                if let Some(limit) = limit {
                    let remaining = limit - out.len();
                    if data.len() > remaining {
                        out.extend_from_slice(&data[..remaining]);
                        return Err(io::ErrorKind::FileTooLarge.into());
                    }
                    out.extend_from_slice(data);
                }
                if let Some(watch) = &watch {
                    watch(data);
                }
                Ok(())
            });
            let _ = sender.send(out);
        });
    } else {
        let _ = sender.send(Vec::new());
    }
    receiver
}
