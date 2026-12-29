//! 资源管理器的右键菜单、文件类型和「默认应用」页的登记（Windows），供设置中的开关读取和修改。
//!
//! 写入的注册表项与安装程序相同（`release/windows/installer.nsi`），都在当前用户之下
//! （`HKCU`），便携版同样可用。MSI 安装的写在全机之下，没有管理员权限改不了：关掉右键菜单时
//! 在当前用户之下写 `LegacyDisable` 把它遮住，打开时去掉。

mod registry;
#[cfg(test)]
mod tests;
mod windows;

/// 设置中「系统集成」一组的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Integration {
    /// 资源管理器的右键菜单是否显示。
    pub menu: bool,
    /// Winc 是否列在各文件类型的候选程序中。
    pub types: bool,
}

/// 设置中是否列出「关联文件类型」：由安装程序装在当前用户之下时才有各类型的登记可列。
pub(crate) fn types_available() -> bool {
    windows::per_user()
}

/// 读出右键菜单和文件类型此刻的状态。
pub(crate) fn read() -> Integration {
    windows::read()
}

/// 打开或关闭右键菜单。
pub(crate) fn show_menu(on: bool) {
    windows::show_menu(on);
}

/// 把 Winc 列入各文件类型的候选程序或从中去掉；其他平台上什么也不做。
pub(crate) fn list_types(on: bool) {
    windows::list_types(on);
}

/// 修补系统为「打开方式」中选择 Winc 的扩展名生成的自动 `ProgID` 缺少的文档图标。
///
/// 系统生成的 `ProgID` 没有 `DefaultIcon`，资源管理器会显示 `winc.exe` 的程序图标；这里按扩展名
/// 补上对应的文档图标（类型表之外的用与 `.txt` 相同的图标）。启动时调用，不依赖设置页面。
pub(crate) fn repair_icons() {
    windows::repair_icons();
}

/// 把 Winc 登记为 Windows「默认应用」页中的可选应用并打开该页，其他平台上什么也不做。
///
/// # Errors
///
/// 无法取得程序的路径或无法打开设置页时返回 `io::Error`。
pub(crate) fn open_default_apps() -> std::io::Result<()> {
    #[cfg(windows)]
    return windows::open_default_apps();
    #[cfg(not(windows))]
    Ok(())
}
