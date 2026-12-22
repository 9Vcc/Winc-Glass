//! shell 集成的注入：不改用户的配置文件，只换几个环境变量或参数，让 shell 先读 winc 的脚本，
//! 脚本里再读取用户自己的配置。
//!
//! zsh 换 `ZDOTDIR`，bash 用 `--rcfile`，fish 把 winc 的目录加到 `XDG_DATA_DIRS`。脚本编进辅助
//! 进程，启动前内容不一致时重写；写不进去或不认识的 shell 不注入，只是没有命令块。每个 shell
//! 另获一个随机数（`WINC_NONCE`，脚本读取后即删除），报告命令行时附带。

use std::io;

/// 为经 `ssh` 在远端主机上启动的 shell 准备注入：`args` 的最后一项（在远端运行的命令）里有
/// [`winc_pty::scripts::REMOTE_NONCE`] 时，把最后一处换成新生成的随机数并返回它。
///
/// 脚本已由 winc 经它自己的连接写到远端；命令里没有该记号（没有启用集成、脚本没有写好）时
/// 不注入，返回 `None`。
pub fn inject_remote(program: &[u8], args: &mut [Vec<u8>]) -> Option<String> {
    let name = program
        .rsplit(|&b| b == b'/' || b == b'\\')
        .next()
        .unwrap_or(program);
    if !name.eq_ignore_ascii_case(b"ssh") && !name.eq_ignore_ascii_case(b"ssh.exe") {
        return None;
    }
    set_remote_nonce(args.last_mut()?)
}

/// 把在远端运行的命令 `command` 中的随机数换成新生成的并返回它，见 [`inject_remote`]。
pub fn set_remote_nonce(command: &mut Vec<u8>) -> Option<String> {
    let mark = winc_pty::scripts::REMOTE_NONCE.as_bytes();
    let at = command.windows(mark.len()).rposition(|part| part == mark)?;
    let nonce = match nonce() {
        Ok(nonce) => nonce,
        Err(error) => {
            eprintln!("winc-pty: 无法生成 shell 集成的随机数：{error}");
            return None;
        }
    };
    command.splice(at..at + mark.len(), nonce.bytes());
    Some(nonce)
}

/// 生成 128 位的随机数，写成 32 个十六进制数字的字符串。
fn nonce() -> io::Result<String> {
    let bytes = random_bytes()?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

#[allow(unsafe_code)] // 只能通过系统接口取得系统随机数
fn random_bytes() -> io::Result<[u8; 16]> {
    use windows_sys::Win32::Security::Cryptography::{
        BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
    };
    let mut bytes = [0; 16];
    // SAFETY: 缓冲区是本地数组，长度与实际一致；算法句柄为空时要求传入此标志，由系统选择算法。
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            bytes.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status != 0 {
        return Err(io::Error::other(format!("BCryptGenRandom: {status:#x}")));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests;
