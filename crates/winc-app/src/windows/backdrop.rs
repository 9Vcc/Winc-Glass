//! 窗口背后的模糊（亚克力）：半透明主题下把窗口后面的桌面交给 DWM 模糊。
//!
//! 做法与 WispMusic（gpui 的 Windows 后端）一致：调用 user32 的
//! `SetWindowCompositionAttribute`，以 `WCA_ACCENT_POLICY`（`0x13`）设置
//! `ACCENT_ENABLE_ACRYLICBLURBEHIND`（4），颜色近全透明（alpha 至少为 1，为 0 时 Windows 10
//! 会发黑）；关掉时设回 `ACCENT_STATE_DISABLED`（0）。窗口自己画的半透明像素（见 `Palette` 的
//! 半透明主题与 `Renderer::set_transparent`）叠在模糊后的桌面之上，色调由主题决定。

use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{BOOL, HWND};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use winit::window::Window;

/// `WINDOWCOMPOSITIONATTRIB::WCA_ACCENT_POLICY`。
const WCA_ACCENT_POLICY: u32 = 0x13;
/// `ACCENT_STATE::ACCENT_ENABLE_ACRYLICBLURBEHIND`。
const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;
/// 亚克力颜色：全透明的黑色，alpha 设为 1（见模块文档）。
const ACRYLIC_COLOR: u32 = 0x0100_0000;

/// `ACCENT_POLICY`（user32 内部结构，未公开的头文件定义）。
#[repr(C)]
struct AccentPolicy {
    state: u32,
    flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

/// `WINDOWCOMPOSITIONATTRIBDATA`（user32 内部结构）。
#[repr(C)]
struct WindowCompositionAttributeData {
    attribute: u32,
    data: *mut core::ffi::c_void,
    size: usize,
}

/// `SetWindowCompositionAttribute` 的签名。
type SetWindowCompositionAttribute =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttributeData) -> BOOL;

/// 返回系统中 `user32.dll` 的 `SetWindowCompositionAttribute`；系统没有该接口时为 `None`。
#[allow(unsafe_code)] // GetModuleHandleW、GetProcAddress
fn function() -> Option<SetWindowCompositionAttribute> {
    static FUNCTION: OnceLock<Option<SetWindowCompositionAttribute>> = OnceLock::new();
    *FUNCTION.get_or_init(|| {
        // SAFETY: `user32.dll` 已由窗口系统加载；两个名字都以 NUL 结尾。`SetWindowCompositionAttribute`
        // 是未公开接口，签名与 Windows 10 以来各实现（含 WispMusic 的 gpui 后端）一致。
        unsafe {
            let module = GetModuleHandleW(windows_sys::w!("user32.dll"));
            if module.is_null() {
                return None;
            }
            let address = GetProcAddress(module, c"SetWindowCompositionAttribute".as_ptr().cast())?;
            Some(std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                SetWindowCompositionAttribute,
            >(address))
        }
    })
}

/// 打开或关闭窗口 `window` 背后的亚克力模糊；返回系统是否接受了设置。
///
/// 只在窗口为半透明的逐像素窗口时有意义（见 `Renderer::set_transparent`）。系统太旧、没有
/// `SetWindowCompositionAttribute` 时返回 `false`，窗口仍按逐像素透明显示，只是桌面不模糊。
#[allow(unsafe_code)] // SetWindowCompositionAttribute
pub fn set_acrylic(window: &Window, enabled: bool) -> bool {
    let Some(hwnd) = super::corners::hwnd(window) else {
        return false;
    };
    let Some(function) = function() else {
        return false;
    };
    let mut accent = AccentPolicy {
        state: if enabled {
            ACCENT_ENABLE_ACRYLICBLURBEHIND
        } else {
            0
        },
        flags: 0,
        gradient_color: if enabled { ACRYLIC_COLOR } else { 0 },
        animation_id: 0,
    };
    let mut data = WindowCompositionAttributeData {
        attribute: WCA_ACCENT_POLICY,
        data: (&raw mut accent).cast(),
        size: size_of::<AccentPolicy>(),
    };
    // SAFETY: `hwnd` 属于仍然存活的 `window`；`data` 指向调用期间有效的 `accent`，长度与结构体一致。
    unsafe { function(hwnd, &mut data) != 0 }
}
