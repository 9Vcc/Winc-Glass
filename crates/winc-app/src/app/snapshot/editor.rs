//! 编辑区的测试：编辑、多光标、折叠、格式化、导航、粘贴、滚动与缩略图、十六进制视图、
//! 需要整形的文字。

use super::*;

mod compare;
pub(super) mod cursors;
pub(super) mod editing;
mod hex;
mod loading;
pub(super) mod navigation;
pub(super) mod paste;
mod snippet;
mod text_drag;
mod vim;

/// 当前编辑文档的全文。
fn text(app: &App) -> String {
    let doc = app.editor.active().unwrap();
    doc.text_range(0, doc.text().end_pos()).unwrap()
}
