//! `integration` 的测试：远端 shell 注入时替换随机数记号。

use super::*;

fn args(list: &[&str]) -> Vec<Vec<u8>> {
    list.iter().map(|arg| arg.as_bytes().to_vec()).collect()
}

#[test]
fn container_shells_get_a_nonce_without_rewriting_other_commands() {
    let start = winc_pty::scripts::remote_command(
        true,
        "1",
        None,
        true,
        true,
        true,
        "/home/me/.winc-server/shell",
    );
    let start = format!("cd '/work' && {start}");
    let (program, launch) = (
        b"/usr/bin/docker".as_slice(),
        ["exec", "-it", "box", "sh", "-c"],
    );
    let launch = |command: &str| args(&[launch.as_slice(), &[command]].concat());
    let mut shell = launch(&start);
    let nonces = inject_remote(program, &mut shell).unwrap();
    let browser = nonces.browser.as_deref().unwrap();
    let editor = nonces.editor.as_deref().unwrap();
    assert_eq!(browser.len(), 32);
    assert_eq!(editor.len(), 32);
    assert_ne!(browser, nonces.nonce);
    assert_ne!(editor, nonces.nonce);
    assert_ne!(editor, browser);
    assert!(shell.last().unwrap().ends_with(nonces.nonce.as_bytes()));
    assert!(
        shell
            .last()
            .unwrap()
            .windows(browser.len())
            .any(|part| part == browser.as_bytes())
    );
    assert!(
        shell
            .last()
            .unwrap()
            .windows(editor.len())
            .any(|part| part == editor.as_bytes())
    );

    let mut other = launch("echo @WINC_NONCE@");
    assert_eq!(inject_remote(program, &mut other), None);
    assert_eq!(other, launch("echo @WINC_NONCE@"));
}

#[test]
fn a_remote_shell_gets_a_fresh_nonce_in_its_command() {
    let command = |text: &str| vec![b"-t".to_vec(), b"host".to_vec(), text.as_bytes().to_vec()];
    // 只换最后一处：目录名里恰好有这个记号时不动它。
    let mut args =
        command("cd '/@WINC_BROWSER_NONCE@/@WINC_NONCE@' && exec sh -c 'x' winc @WINC_NONCE@ 1");
    let nonces = inject_remote(b"/usr/bin/ssh", &mut args).unwrap();
    assert_eq!(nonces.nonce.len(), 32);
    assert_eq!(nonces.browser, None);
    let expected = format!(
        "cd '/@WINC_BROWSER_NONCE@/@WINC_NONCE@' && exec sh -c 'x' winc {} 1",
        nonces.nonce
    );
    assert_eq!(args[2], expected.as_bytes());
    assert_eq!(args[..2], command("")[..2]);
    let mut again = command("exec sh -c 'x' winc @WINC_NONCE@ 1");
    assert_ne!(
        inject_remote(b"ssh", &mut again).unwrap().nonce,
        nonces.nonce
    );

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
