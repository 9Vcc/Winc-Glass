//! 开发自动化：生成测试样本、测量启动与内存、生成图标与语言元数据。
//!
//! ```text
//! cargo xtask samples          生成测试样本到 target/samples/
//! cargo xtask bench [次数]      构建 release，测启动、内存、滚动，对照预算（默认启动测 20 次）
//! cargo xtask icons 目录        从应用的 SVG 生成打包用的 PNG 和 ICO
//! cargo xtask file-icons [--preview 路径]
//!                              生成 17 套文档图标 SVG 及 Windows .ico
//! cargo xtask server [目标…]     构建各个架构的远端服务进程到 target/remote-server/（打包用）；
//!                              目标可以是 triple 或文件名中的一段（如 x86_64），不给时全部构建
//! cargo xtask syntax [--check] [--bless]
//!                              生成语言元数据，`--check` 只检查，`--bless` 同时重写高亮快照
//! cargo xtask vim-fixtures     用本机的 vim 9.1 执行 Vim 模式的对照用例，写入录制文件
//!     [--check] [--full]        --check 只比较不写入；--full 把全部组合录制到 target 下
//!     [--vim 路径]              默认使用 /usr/bin/vim
//! ```

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

mod bench;
mod file_icons;
#[cfg(test)]
mod file_types;
mod icons;
mod samples;
mod server;
mod syntax;
mod vim;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let result = match args.first().map(String::as_str) {
        Some("samples") => samples::samples().map(|_| true).map_err(|e| e.to_string()),
        Some("icons") if args.len() == 2 => icons::write(Path::new(&args[1])).map(|_| true),
        Some("file-icons") => file_icons_options(&args[1..])
            .and_then(|preview| file_icons::write(preview))
            .map(|()| true),
        Some("server") => server::build(&args[1..]).map(|dir| {
            println!("{}", dir.display());
            true
        }),
        Some("vim-fixtures") => vim::fixtures(&args[1..]),
        Some("syntax") => syntax::run(&args[1..]),
        Some("bench") if args.get(1).is_some_and(|s| s == "--startup") => {
            bench::startup(&args[2..]).map(|()| true)
        }
        Some("bench") => {
            // 至少测一次，否则没有样本可排序、无法取出中位数。
            let runs = args
                .get(1)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(20)
                .max(1);
            bench::bench(runs)
        }
        _ => {
            eprintln!(
                "用法：cargo xtask samples | bench [次数] | icons 目录 | file-icons [--preview 路径] | server [目标…] | syntax [--check] [--bless] | vim-fixtures [--check] [--full] [--vim 路径]"
            );
            return ExitCode::from(2);
        }
    };

    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("xtask：{e}");
            ExitCode::FAILURE
        }
    }
}

/// 解析 `file-icons` 的 `--preview 路径` 参数。
fn file_icons_options(args: &[String]) -> Result<Option<&Path>, String> {
    match args {
        [] => Ok(None),
        [flag, path] if flag == "--preview" => Ok(Some(Path::new(path))),
        _ => Err("file-icons 只接受可选的 --preview 路径".to_owned()),
    }
}

/// 返回 workspace 根目录。
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask 在 workspace 根目录下")
        .to_path_buf()
}

/// 构建 release 版的主程序 `winc-app` 和终端模块的辅助进程 `winc-pty`。
///
/// `targets` 为空时构建本机架构，否则构建列出的各个目标（如 `aarch64-pc-windows-msvc`）。构建带
/// `--locked`，依赖版本与 `Cargo.lock` 一致。
///
/// # Errors
///
/// `cargo build` 启动失败或退出状态非零时返回错误描述。
fn build_release(targets: &[&str]) -> Result<(), String> {
    let status = Command::new(env!("CARGO"))
        .args([
            "build",
            "--release",
            "--locked",
            "-p",
            "winc",
            "-p",
            "winc-pty",
        ])
        .args(targets.iter().flat_map(|t| ["--target", t]))
        .current_dir(root())
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("release 构建失败".into());
    }
    Ok(())
}

/// 执行命令并等待进程结束。
///
/// # Errors
///
/// 命令无法启动或退出状态非零时返回错误描述。
fn run(command: &mut Command) -> Result<(), String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let status = command
        .status()
        .map_err(|e| format!("无法运行 {name}：{e}"))?;
    if !status.success() {
        return Err(format!("{name} 失败（{status}）"));
    }
    Ok(())
}
