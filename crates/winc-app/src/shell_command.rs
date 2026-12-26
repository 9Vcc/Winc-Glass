//! 命令行入口：让 `winc .` 在终端里可用。
//!
//! Windows 安装包和 deb 包已经把 `winc` 加入 `PATH`。macOS 的程序位于 `.app` 内，AppImage 没有固定
//! 路径，由用户执行命令后创建符号链接（[`placement`]）。启动时不自动安装：写入系统目录必须由用户
//! 发起。
//!
//! 从终端启动时，窗口进程转到后台（[`detach`]），命令立即返回；macOS 的应用包由 `LaunchServices`
//! 启动。转到后台之前报告读不了的目标（[`report_unreadable`]），错误仍然回到终端。

#![allow(
    clippy::disallowed_methods,
    reason = "只访问本机：在本机安装命令行入口"
)]

use crate::cli::Args;

/// 符号链接的位置和它指向的程序。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Placement {
    /// 符号链接的路径。
    pub link: std::path::PathBuf,
    /// 链接指向的程序。
    pub target: std::path::PathBuf,
}

/// 安装或卸载的结果。Windows 上没有要安装的，除 `Failed` 外不会用到。
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum Outcome {
    /// 已创建链接。
    Installed,
    /// 已移除链接。
    Uninstalled,
    /// 卸载时没有链接。
    NotInstalled,
    /// 链接位置上是其他程序，没有改动。
    Occupied,
    /// 没有写入权限，需要授权。
    Denied,
    /// 其他失败，带系统的错误说明。
    Failed(String),
}

/// 需要授权的安装或卸载结束时送回主线程的结果。
#[derive(Debug)]
pub(crate) struct Done {
    /// 操作的链接。
    pub placement: Placement,
    /// 结果；用户取消授权时为 `None`。
    pub outcome: Option<Outcome>,
}

/// 返回当前运行方式下要创建的链接；Windows 上无需安装，返回 `None`。
pub(crate) fn placement() -> Option<Placement> {
    None
}

/// 返回当前的可执行文件，供再次启动和传给 git 等外部程序。
pub(crate) fn current_program() -> std::io::Result<std::path::PathBuf> {
    std::env::current_exe()
}

/// 非 Unix 平台的 [`placement`] 恒为 `None`，不会调用此函数。
pub(crate) fn install(_: &Placement) -> Outcome {
    Outcome::Failed(String::new())
}

/// 非 Unix 平台的 [`placement`] 恒为 `None`，不会调用此函数。
pub(crate) fn uninstall(_: &Placement) -> Outcome {
    Outcome::Failed(String::new())
}

/// 通过符号链接启动时切换到程序的真实路径，参数和标准输入输出不变。
///
/// macOS 报告的可执行文件路径不解析符号链接，程序要由真实路径定位应用包和同目录的组件。切换失败时
/// 继续运行。
pub(crate) fn enter_real_path() {}

/// 把读不了的目标从 `args` 中移除并报告到标准错误，返回是否有这样的目标。
///
/// 不存在的文件不算错误：打开时新建。`--wait` 与从终端读取的 `-` 留在前台，由后续流程报告；
/// 经管道读取的 `-` 会转到后台，因此提前报告。
pub(crate) fn report_unreadable(args: &mut Args) -> bool {
    use std::io::IsTerminal;
    report_unreadable_with(args, std::io::stdin().is_terminal())
}

fn report_unreadable_with(args: &mut Args, stdin_is_terminal: bool) -> bool {
    if stays_in_foreground(args, stdin_is_terminal) {
        return false;
    }
    let count = args.targets.len();
    args.targets
        .retain(|target| match unreadable(&target.path) {
            Some(error) => {
                let path = target.path.display().to_string();
                let message = winc_i18n::t!("cmd-cli-open-failed", path = path, error = error);
                eprintln!("winc: {message}");
                false
            }
            None => true,
        });
    args.targets.len() != count
}

/// 返回目标 `path` 读不了的原因；可以打开或尚不存在时返回 `None`。以分隔符结尾的路径指目录，
/// 不存在时同样是错误（见 [`crate::cli::names_folder`]）。
///
/// 只尝试打开目录和普通文件：打开没有写入端的命名管道会一直阻塞。
fn unreadable(path: &std::path::Path) -> Option<String> {
    // 远端的路径连接之后才能访问，由打开的流程报告。
    if winc_backend::is_remote(path) {
        return None;
    }
    let result = std::fs::metadata(path).and_then(|meta| {
        if meta.is_dir() {
            std::fs::read_dir(path).map(|_| ())
        } else if meta.is_file() {
            std::fs::File::open(path).map(|_| ())
        } else {
            Ok(())
        }
    });
    let error = result.err()?;
    if error.kind() != std::io::ErrorKind::NotFound {
        return Some(error.to_string());
    }
    crate::cli::names_folder(path).then(|| winc_i18n::t!("cmd-cli-no-such-folder").to_owned())
}

/// 从终端启动时，用同样的参数在后台启动窗口进程；已启动时返回真，调用方应当退出。
///
/// Windows 上仅在由启动脚本启动（[`Args::launcher`]）时转移，新进程的参数不带该标记。`--wait`
/// 和从终端读取的 `-` 必须留在前台，开发构建留在前台以便查看输出。`tokens` 交给后台的窗口进程。
pub(crate) fn detach(args: &Args, tokens: &crate::instance::LaunchTokens) -> bool {
    {
        use std::io::IsTerminal;
        use std::os::windows::process::CommandExt;
        // Windows 上没有激活令牌。
        let _ = tokens;
        use std::process::{Command, Stdio};
        // 图形界面程序由启动脚本（批处理文件或 shell 脚本）调用时，脚本等待程序退出，命令不会
        // 返回；只有经过启动脚本时才转移。
        if cfg!(debug_assertions)
            || !args.launcher
            || stays_in_foreground(args, std::io::stdin().is_terminal())
        {
            return false;
        }
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        // 先离开命令行的控制台，新进程因此接不上它：关闭终端时系统会结束接在控制台上的进程。
        crate::windows::detach_console();
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        let child = Command::new(exe)
            .args(crate::cli::without_launcher_flag(
                std::env::args_os().skip(1),
            ))
            .stdin(if args.stdin {
                Stdio::inherit()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
            .spawn();
        match child {
            Ok(child) => {
                crate::windows::allow_foreground(child.id());
                true
            }
            Err(_) => false,
        }
    }
}

/// 这次启动是否必须留在前台（`--wait`，或从终端交互读取 `-`）。
fn stays_in_foreground(args: &Args, stdin_is_terminal: bool) -> bool {
    args.wait || (args.stdin && stdin_is_terminal)
}
