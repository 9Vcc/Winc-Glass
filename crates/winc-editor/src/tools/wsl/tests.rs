//! `wsl` 的测试：识别发行版中的路径、两种路径写法之间的换算、进入发行版的命令，以及保存时保持
//! 文件权限的脚本。

use super::*;

/// 回归：`WSLENV` 只保留命令上设置了的变量，列出而未设置的变量（如普通命令的 `GIT_INDEX_FILE`）
/// 不传入发行版，否则在发行版内取空字符串；只从发行版传回的项保留，已有的顺序不变。
#[test]
fn only_variables_set_on_the_command_are_forwarded() {
    let forwarded = |command: &mut Command| {
        drop_unset(command);
        let list = command
            .get_envs()
            .find(|(name, _)| *name == "WSLENV")
            .and_then(|(_, value)| value)
            .unwrap();
        list.to_string_lossy().into_owned()
    };
    let mut command = Command::new("wsl.exe");
    command
        .env_clear()
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "/a")
        .env("WSLENV", format!("{GIT_ENV}:{ASKPASS_ENV}"));
    command.env_remove("LC_ALL");
    assert_eq!(
        forwarded(&mut command),
        "GIT_TERMINAL_PROMPT:GIT_ASKPASS/pu:SSH_ASKPASS_PROMPT/w"
    );

    // 部分提交设置了临时暂存区：仍然传递。
    command.env("GIT_INDEX_FILE", "/tmp/my index");
    command.env("WSLENV", GIT_ENV);
    assert_eq!(
        forwarded(&mut command),
        "GIT_TERMINAL_PROMPT:GIT_INDEX_FILE"
    );

    // 没有 `WSLENV` 的命令不受影响。
    let mut command = Command::new("git");
    drop_unset(&mut command);
    assert!(command.get_envs().all(|(name, _)| name != "WSLENV"));
}

#[test]
fn windows_converts_paths_inside_a_distribution() {
    let root = Path::new(r"\\wsl.localhost\Ubuntu\repo");
    assert_eq!(
        resolve(root, "/home/me/repo/.git"),
        PathBuf::from(r"\\wsl.localhost\Ubuntu\home\me\repo\.git")
    );
    assert_eq!(resolve(root, ".git"), root.join(".git"));
    let other = Path::new(r"\\wsl.localhost\Ubuntu\repo.worktrees\feat");
    assert_eq!(git_arg(root, other), "/repo.worktrees/feat");
    assert_eq!(
        from_terminal(root, PathBuf::from("/home/me/a.rs")),
        PathBuf::from(r"\\wsl.localhost\Ubuntu\home\me\a.rs")
    );
    assert_eq!(
        from_terminal(root, PathBuf::from("a.rs")),
        PathBuf::from("a.rs")
    );
    let local = Path::new(r"C:\repo");
    assert_eq!(
        from_terminal(local, PathBuf::from("/a")),
        PathBuf::from("/a")
    );
    assert!(same_system(root, other));
    assert!(same_system(root, Path::new(r"\\WSL$\ubuntu\srv")));
    assert!(!same_system(
        root,
        Path::new(r"\\wsl.localhost\Debian\repo")
    ));
    assert!(!same_system(root, local));
    assert!(same_system(local, Path::new(r"D:\work")));
    let temp = temp_dir(root);
    assert_eq!(temp, PathBuf::from(r"\\wsl.localhost\Ubuntu\tmp"));
    assert_eq!(
        locate_here(&temp).map(|place| place.path).as_deref(),
        Some("/tmp")
    );
}
