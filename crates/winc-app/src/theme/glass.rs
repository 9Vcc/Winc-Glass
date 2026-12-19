//! 「琉璃」：半透明主题原型。
//!
//! 窗框和两张卡片带透明度：Windows 上窗口以逐像素透明呈现，桌面从窗框、状态栏和卡片后透出；
//! 其余平台上窗口不透明，颜色只与下层的不透明底色混合。文字与语法色沿用「Winc 夜航」，浮层
//! 保持不透明，菜单和对话框里的字不被背后的内容干扰。
//!
//! 透明度作为主题颜色的一部分保存在 `frame`、`card` 里（`#RRGGBBAA`），自定义主题写成同样的
//! 半透明颜色也会进入透明窗口呈现。

use super::winc::WINC_NIGHT_TOKENS;
use super::*;

/// 带透明度的颜色：`rgb` 配上不透明度 `alpha / 255`，与主题文件里的 `#RRGGBBAA` 对应。
const fn rgba(rgb: u32, alpha: u8) -> Color {
    Color::hex(rgb).alpha(alpha as f32 / 255.0)
}

/// 「琉璃」：半透明深色主题。窗框约四成、卡片约八成不透明，桌面从窗框和卡片后透出。
pub static GLASS: Palette = Palette::build(GLASS_TOKENS);

pub(super) const GLASS_TOKENS: Tokens = Tokens {
    frame: rgba(0x0A0C11, 110),
    card: rgba(0x15181F, 200),
    popup: Color::hex(0x23272E),
    ..WINC_NIGHT_TOKENS
};
