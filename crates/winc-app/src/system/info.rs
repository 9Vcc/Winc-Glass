//! 版本信息：Winc 的版本和架构、操作系统的名称和版本，Linux 上还有桌面环境和显示协议。
//!
//! 点击「关于」页的版本号时复制，供用户粘贴到问题反馈中。内容固定用英文，不随界面语言变化：
//! 维护者按同一种格式阅读。各平台的系统版本都取自系统接口或固定的小文件，不启动外部进程。

/// 返回复制到剪贴板的版本信息，每项一行，例如：
///
/// ```text
/// Winc 0.1.970 (arm64)
/// macOS 15.1
/// ```
///
/// `display` 是窗口所用的显示协议（`Wayland`、`X11`），只在 Linux 上写出；系统版本读取失败时写
/// `unknown`。读取一个系统接口或系统自带的小文件，耗时不随外部规模增长，可以在界面线程上调用。
pub fn report(display: Option<&str>) -> String {
    let system = os_version().unwrap_or_else(|| format!("{} unknown", std::env::consts::OS));
    let desktop = desktop(
        std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref(),
        display,
    );
    let mut report = format!("Winc {}\n{system}", crate::layout::version_label());
    if let Some(desktop) = desktop.filter(|_| false) {
        report.push_str(&format!(" ({desktop})"));
    }
    report
}

/// 返回桌面环境与显示协议的说明，例如「GNOME, Wayland」；两者都不知道时返回 `None`。
///
/// `current` 是环境变量 `XDG_CURRENT_DESKTOP` 的值，可以列出几项（如 `ubuntu:GNOME`），按
/// freedesktop.org 的约定由具体到一般排列，取最后一项。
fn desktop(current: Option<&str>, display: Option<&str>) -> Option<String> {
    let name = current
        .and_then(|value| value.rsplit(':').find(|part| !part.is_empty()))
        .map(str::trim);
    match (name, display) {
        (Some(name), Some(display)) => Some(format!("{name}, {display}")),
        (Some(name), None) => Some(name.to_owned()),
        (None, Some(display)) => Some(display.to_owned()),
        (None, None) => None,
    }
}

/// 读取 `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion` 中的版本，命名规则见
/// [`windows_name`]。注册表中的值不受程序兼容模式的影响。
fn os_version() -> Option<String> {
    use super::registry;

    let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build: u32 = registry::string(key, "CurrentBuildNumber")?.parse().ok()?;
    let release = registry::string(key, "DisplayVersion");
    let update = registry::dword(key, "UBR");
    Some(windows_name(build, release.as_deref(), update))
}

/// 返回 Windows 的名称：版本号 `build` 不小于 22000 时为 Windows 11，否则为 Windows 10，其后是
/// 发布版本 `release`（如 `23H2`）和 `build.update`。
///
/// 注册表中的 `ProductName` 在 Windows 11 上仍写 Windows 10，因此按版本号区分：Windows 11 的第一个
/// 正式版本号是 22000。
fn windows_name(build: u32, release: Option<&str>, update: Option<u32>) -> String {
    let name = if build >= 22000 {
        "Windows 11"
    } else {
        "Windows 10"
    };
    let release = release.map(|r| format!(" {r}")).unwrap_or_default();
    let update = update.map(|u| format!(".{u}")).unwrap_or_default();
    format!("{name}{release} (build {build}{update})")
}
