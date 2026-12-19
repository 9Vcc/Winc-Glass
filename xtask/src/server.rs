//! 构建远端服务进程（`winc-server`）。
//!
//! 只构建 Windows 主机的服务进程：连接时按远端主机的系统上传对应的一个。发布时它们不放进
//! 安装包，而是作为单独的发布文件，应用按需下载（见 `release/common/servers.mjs`）。

use std::path::PathBuf;
use std::process::Command;

use crate::{root, run};

/// 各个架构的构建目标，以及程序的文件名。
///
/// 文件名的后缀是该系统上 `uname -s` 与 `uname -m` 的输出以 `-` 相连，连接时按它选取；Windows
/// 主机上是 `Windows-` 加上架构（`x86_64`、`aarch64`），与 `uname` 无关。文件名不带 `.exe`：
/// 上传到 Windows 主机时才加上。
pub const PROGRAMS: [(&str, &str); 2] = [
    ("x86_64-pc-windows-msvc", "winc-server-Windows-x86_64"),
    ("aarch64-pc-windows-msvc", "winc-server-Windows-aarch64"),
];

/// 构建好的程序所在的目录，打包脚本从这里取用。
pub fn dir() -> PathBuf {
    root().join("target/remote-server")
}

/// 返回是否要构建这个目标：`only` 为空时全部构建，否则只构建目标或文件名中含有其中一项的（如
/// `cargo xtask server x86_64`），不分大小写。
fn wanted(target: &str, name: &str, only: &[String]) -> bool {
    only.is_empty()
        || only.iter().any(|word| {
            let word = word.to_lowercase();
            target.to_lowercase().contains(&word) || name.to_lowercase().contains(&word)
        })
}

/// 构建各个架构的服务进程，放进 [`dir`]，返回该目录。
///
/// `only` 为空时构建 [`PROGRAMS`] 中的全部目标。
///
/// # Errors
///
/// 无法安装构建目标、构建失败、复制失败，或 `only` 没有选中任何目标时返回错误描述。
pub fn build(only: &[String]) -> Result<PathBuf, String> {
    let out = dir();
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut built = 0;
    for (target, name) in PROGRAMS {
        if !wanted(target, name, only) {
            continue;
        }
        run(Command::new("rustup").args(["target", "add", target]))?;
        let mut command = Command::new(env!("CARGO"));
        command
            .args(["build", "--release", "--locked", "-p", "winc-server"])
            .args(["--target", target])
            .current_dir(root());
        run(&mut command)?;
        let program = root()
            .join("target")
            .join(target)
            .join("release")
            .join("winc-server.exe");
        std::fs::copy(&program, out.join(name))
            .map_err(|e| format!("无法复制 {}：{e}", program.display()))?;
        built += 1;
    }
    if built == 0 {
        return Err("没有构建任何服务进程：没有匹配的目标".into());
    }
    Ok(out)
}
