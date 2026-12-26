//! 在 `PATH` 中查找程序的测试：只考虑绝对路径的目录、Windows 上按 `PATHEXT` 补扩展名。

use super::*;

/// 验证设置页提交命令前的检查只看写法：相对路径、空命令和无法拆分的命令被拒绝。
#[test]
fn lsp_command_validation_only_reads_the_text() {
    // Windows 上没有盘符的路径不是绝对路径。
    let absolute = if true { "C:/opt/server" } else { "/opt/server" };
    assert_eq!(
        validate_lsp_command(&format!("{absolute} --stdio"), Path::new("/")),
        Ok(())
    );
    assert_eq!(
        validate_lsp_command("winc-missing-server", Path::new("/")),
        Ok(())
    );
    assert_eq!(
        validate_lsp_command("tools/server", Path::new("/")),
        Err(winc_i18n::t!("lsp-command-relative").to_owned())
    );
    assert_eq!(
        validate_lsp_command("\"\"", Path::new("/")),
        Err(winc_i18n::t!("lsp-command-empty").to_owned())
    );
    assert!(validate_lsp_command("'", Path::new("/")).is_err());
    // 远端主机按那里的写法判断，与本机的路径规则无关。
    let target = winc_backend::Target::new("host").unwrap();
    let remote = winc_backend::virtual_path(&target, b"/work");
    for (command, valid) in [
        ("/opt/server serve", true),
        ("~/bin/server", true),
        ("a/b", false),
    ] {
        let result = validate_lsp_command(command, &remote);
        assert_eq!(result.is_ok(), valid, "{command}");
    }
}

/// 验证 Windows 上带盘符的相对命令不被接受。
#[test]
fn drive_relative_lsp_commands_are_rejected() {
    let root = std::env::temp_dir();
    let error = Shell::with_vars(Vec::new())
        .lsp_command(&Default::default(), "python", &root, Some("C:server"))
        .unwrap_err();
    assert_eq!(error.to_string(), winc_i18n::t!("lsp-command-relative"));
}

#[test]
fn windows_plugin_path_lookup_uses_only_the_effective_file_name() {
    let root = std::env::temp_dir();
    let first = root.join("first");
    let second = root.join("second");
    let fake = [
        first.join("zls.bat"),
        first.join("zls.cmd"),
        second.join("zls.exe"),
        first.join("prettier.cmd"),
        first.join("missing.exe.cmd"),
    ];
    let lookup = |program: &str| {
        let name = winc_config::plugin::windows_program(program);
        exact_in_dirs(&name, [first.clone(), second.clone()].into_iter(), |path| {
            fake.contains(&path.to_path_buf())
        })
    };
    assert_eq!(lookup("zls"), Some(second.join("zls.exe")));
    assert_eq!(lookup("zls.cmd"), Some(first.join("zls.cmd")));
    assert_eq!(lookup("prettier.cmd"), Some(first.join("prettier.cmd")));
    assert_eq!(lookup("prettier"), None);
    assert_eq!(lookup("missing.exe"), None);
}

/// 包装程序先退出，子进程仍占用输出管道。回收它应保留包装程序的退出状态。
#[test]
fn output_is_released_when_the_windows_launcher_exits_first() {
    use std::os::windows::process::CommandExt;
    use std::time::Duration;

    let mut command = Command::new("cmd.exe");
    command.raw_arg("/d /c start /b ping.exe -n 6 127.0.0.1");
    let output = process::run(
        &mut command,
        Vec::new(),
        Duration::from_secs(2),
        &Cancel::default(),
    )
    .unwrap();
    assert!(output.status.success());

    // 不等待管道自然关闭，超时必须取消仍在等待的异步读取。
    let mut command = Command::new("ping.exe");
    command.args(["-n", "5", "127.0.0.1"]);
    let mut stream = process::Stream::spawn(&mut command).unwrap();
    let result = stream.read_records(0, 1, Duration::from_millis(150));
    assert!(
        matches!(
            result,
            Err(process::StreamError::Run(process::RunError::Timeout))
        ),
        "{result:?}"
    );
}
