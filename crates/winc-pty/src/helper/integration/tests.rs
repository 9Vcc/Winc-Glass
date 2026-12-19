//! `integration` 的测试：写入脚本时统一换行符、识别进入默认 shell 的 `wsl.exe`、`WSLENV` 的合并，
//! 以及发行版内的启动脚本（以同名脚本代替 `wslpath` 和 shell）。

use super::*;

fn args(list: &[&str]) -> Vec<Vec<u8>> {
    list.iter().map(|arg| arg.as_bytes().to_vec()).collect()
}

#[test]
fn only_plain_entry_into_the_default_shell_is_injected() {
    let wsl = br"C:\Windows\System32\wsl.exe";
    assert!(opens_default_wsl_shell(wsl, &[]));
    assert!(opens_default_wsl_shell(
        wsl,
        &args(&["-d", "Ubuntu", "--cd", "/home/me"])
    ));
    assert!(opens_default_wsl_shell(
        b"WSL.EXE",
        &args(&["--user", "me"])
    ));
    assert!(!opens_default_wsl_shell(wsl, &args(&["--exec", "htop"])));
    assert!(!opens_default_wsl_shell(wsl, &args(&["-d"])));
    assert!(!opens_default_wsl_shell(wsl, &args(&["--", "ls"])));
    assert!(!opens_default_wsl_shell(b"cmd.exe", &[]));
}

#[test]
fn a_remote_shell_gets_a_fresh_nonce_in_its_command() {
    let command = |text: &str| vec![b"-t".to_vec(), b"host".to_vec(), text.as_bytes().to_vec()];
    // 只换最后一处：目录名里恰好有这个记号时不动它。
    let mut args = command("cd '/a @WINC_NONCE@' && exec sh -c 'x' winc @WINC_NONCE@ 1");
    let nonce = inject_remote(b"/usr/bin/ssh", &mut args).unwrap();
    assert_eq!(nonce.len(), 32);
    let expected = format!("cd '/a @WINC_NONCE@' && exec sh -c 'x' winc {nonce} 1");
    assert_eq!(args[2], expected.as_bytes());
    assert_eq!(args[..2], command("")[..2]);
    let mut again = command("exec sh -c 'x' winc @WINC_NONCE@ 1");
    assert_ne!(inject_remote(b"ssh", &mut again).unwrap(), nonce);

    // 没有记号的命令、别的程序、没有参数：不注入，参数不变。
    let mut plain = command("cd '/a' && exec $SHELL -l");
    assert_eq!(inject_remote(b"ssh", &mut plain), None);
    assert_eq!(plain, command("cd '/a' && exec $SHELL -l"));
    let mut other = command("@WINC_NONCE@");
    assert_eq!(inject_remote(b"/bin/zsh", &mut other), None);
    assert_eq!(other, command("@WINC_NONCE@"));
    assert_eq!(inject_remote(b"ssh", &mut []), None);
    assert!(
        inject_remote(
            br"C:\Windows\System32\OpenSSH\ssh.exe",
            &mut command("@WINC_NONCE@")
        )
        .is_some()
    );
}
