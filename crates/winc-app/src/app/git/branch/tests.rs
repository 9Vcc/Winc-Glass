//! 分支操作的测试：提交视图「⋯」里的拉取、分支菜单里的拉取和推送、被占用的分支不能签出到
//! 新工作树。

use super::*;

impl App {}

#[test]
fn split_upstream_picks_the_longest_remote_prefix() {
    let remotes = ["origin".into(), "my/fork".into()];
    assert_eq!(
        split_upstream("my/fork/feat", &remotes),
        Some(("my/fork", "feat"))
    );
    assert_eq!(
        split_upstream("origin/dev", &remotes),
        Some(("origin", "dev"))
    );
    assert_eq!(split_upstream("other/dev", &remotes), None);
}
