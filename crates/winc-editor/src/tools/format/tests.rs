//! 格式化与修复的测试：换行符转换与 BOM、占位符与工作目录、各类失败原因的提示、超时、
//! 工具的选择与部分格式化，以及结果作为一次可撤销的修改应用。

use super::*;
use crate::test_util::scratch;

/// 不测试超时的地方给模拟工具的时间（60 秒）。
///
/// 新生成的脚本第一次运行时 macOS 要先检查一遍，空闲时约 0.5 秒，同时运行多套测试时排队会超过
/// 10 秒，因此留出足够的余量。
#[allow(dead_code)] // 只有 Unix 上的测试用到
pub(crate) const TOOL_TIMEOUT: Duration = Duration::from_secs(60);

/// 在 `dir` 里写一个模拟格式化工具的 `#!/bin/sh` 脚本。
pub(crate) fn fake_tool(dir: &Path, name: &str, body: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    winc_backend::testing::write_script(&path, &format!("#!/bin/sh\n{body}\n"));
    path
}

fn language(id: &str) -> &'static Language {
    winc_syntax::find(id).unwrap()
}

/// 创建 `PATH` 依次为 `bin` 和系统目录的 `Formatter`（模拟工具的脚本里要用 `tr`、`cat`）。
fn formatter(bin: &Path) -> Formatter {
    let path = std::env::join_paths([bin, Path::new("/usr/bin"), Path::new("/bin")]).unwrap();
    Formatter::with_vars(vec![
        (OsString::from("PATH"), path),
        (OsString::from("HOME"), OsString::from("/nowhere")),
    ])
}

#[allow(dead_code)] // 只有 Unix 上的测试用到
fn format(
    formatter: &Formatter,
    file: &Path,
    command: &str,
    text: &str,
) -> Result<String, FormatError> {
    let plan = Plan::new(language("python"), file, None, Some(command))?;
    let line_ending = LineEnding::detect(&Rope::from_str(text));
    let job = Job {
        plan,
        text: Rope::from_str(text),
        line_ending,
        timeout: TOOL_TIMEOUT,
    };
    let formatted = formatter.run(job, &Cancel::default())?;
    let mut rope = Rope::from_str(text);
    for change in &formatted.changes {
        rope.remove(change.start..change.start + change.removed.chars().count());
        rope.insert(change.start, &change.inserted);
    }
    Ok(rope.to_string())
}

#[test]
fn a_remote_formatter_never_falls_back_to_a_local_working_directory() {
    let target = crate::test_util::loopback("formatter-cwd");
    let local = scratch("formatter-cwd");
    let root = winc_backend::virtual_path(&target, &winc_backend::host_path::wire(&local));
    let file = root.join("missing").join("a.py");
    let plan = Plan::new(language("python"), &file, Some(&root), Some("./fmt")).unwrap();
    let formatter = formatter(&local);
    let build = || formatter.build_command(&plan, Path::new("fmt"), None, None, &[]);
    // 文件目录不存在时，可以使用同一主机上的上级目录。
    let (command, _) = build().unwrap();
    assert_eq!(command.get_current_dir(), Some(root.as_path()));

    // 已定位程序、尚未启动时断连，不能用本机目录运行远端命令。
    winc_backend::remote::disconnect(&target);
    assert!(matches!(build(), Err(FormatError::Failed(_))));
}

#[test]
fn rust_edition_inherits_from_the_remote_workspace_only() {
    let target = crate::test_util::loopback("formatter-edition");
    let root = scratch("formatter-edition");
    let member = root.join("member");
    std::fs::create_dir(&member).unwrap();
    std::fs::write(
        root.join("Cargo.toml"),
        "[workspace.package]\nedition = \"2024\"\n",
    )
    .unwrap();
    std::fs::write(
        member.join("Cargo.toml"),
        "[package]\nedition.workspace = true\n",
    )
    .unwrap();
    let dir = winc_backend::virtual_path(&target, &winc_backend::host_path::wire(&member));
    assert_eq!(tools::rust_edition(&dir).as_deref(), Some("2024"));
    assert_eq!(
        tools::same_host_ancestors(&dir).last(),
        Some(winc_backend::virtual_path(&target, b"/").as_path())
    );
    winc_backend::remote::disconnect(&target);
}

#[test]
fn only_prettier_presets_use_document_language_and_indentation() {
    let root = scratch("prettier");
    std::fs::write(
        root.join("package.json"),
        r#"{"devDependencies":{"prettier":"3"}}"#,
    )
    .unwrap();
    let formatter = formatter(&root);
    let args = |file: &Path, command| {
        let mut plan = Plan::new(language("json"), file, Some(&root), command).unwrap();
        plan.set_indent(Indent::Spaces(4), 2);
        let (_, args) = formatter
            .build_command(&plan, Path::new("prettier"), None, None, &[])
            .unwrap();
        args
    };
    let file = root.join("jsontext");
    let mut expected = vec![
        OsString::from("--stdin-filepath"),
        file.as_os_str().to_owned(),
    ];
    assert_eq!(
        args(&file, Some("./prettier --stdin-filepath {file}")),
        expected
    );
    expected.extend([
        OsString::from("--config-precedence=file-override"),
        OsString::from("--parser=json"),
        OsString::from("--tab-width=4"),
        OsString::from("--use-tabs=false"),
    ]);
    assert_eq!(args(&file, None), expected);
    assert_eq!(
        args(&file, Some("prettier --stdin-filepath {file}")),
        expected
    );

    // Winc 将 JSON5 归在 JSON 下，保留扩展名交由 Prettier 选择对应的解析器。
    let named = args(&root.join("a.json5"), None);
    assert!(!named.contains(&OsString::from("--parser=json")));
}

#[test]
fn file_after_a_switch_is_still_read_from_disk() {
    assert!(Plan::reads_file_from_disk("gofmt -s {file}"));
    assert!(Plan::reads_file_from_disk("cat -- {file}"));
    assert!(Plan::reads_file_from_disk("prettier --write {file}"));
    assert!(Plan::reads_file_from_disk(
        "clang-format -style=file {file}"
    ));
    assert!(!Plan::reads_file_from_disk(
        "prettier --stdin-filepath {file}"
    ));
}

#[test]
fn results_apply_as_one_undo_step_and_follow_the_text() {
    use crate::{Command, DocumentId};

    let old = "fn a() {\n  call(x)\n}\n";
    let new = "fn a() {\n    call(x);\n}\n";
    let mut doc = Document::from_text(DocumentId(1), old);
    doc.set_language("a.rs");
    doc.detected_indent = winc_core::indent::detect(doc.text());
    doc.selection = Selection::new(old.find("call").unwrap(), old.find("(x)").unwrap());
    let sent = doc.format_source().unwrap();

    let top = doc.apply_formatted(&sent, diff::line_changes(old, new), old.find('}').unwrap());
    assert_eq!(top, new.find('}'), "窗口第一行跟着一起换算");
    assert_eq!(doc.text_range(0, usize::MAX).unwrap(), new);
    assert_eq!(
        doc.selection,
        Selection::new(new.find("call").unwrap(), new.find("(x)").unwrap())
    );
    assert_eq!(
        doc.indent(),
        winc_core::Indent::Spaces(4),
        "缩进跟着重新识别"
    );

    doc.execute(Command::Undo, 10, 4);
    assert_eq!(doc.text_range(0, usize::MAX).unwrap(), old, "⌘Z 一次就还原");
    assert!(!doc.is_dirty());

    // 送去格式化之后文档又被修改：不改动。
    let sent = doc.format_source().unwrap();
    doc.execute(Command::Insert("y".into()), 10, 4);
    let typed = doc.text_range(0, usize::MAX).unwrap();
    assert_eq!(
        doc.apply_formatted(&sent, diff::line_changes(old, new), 0),
        None
    );
    assert_eq!(doc.text_range(0, usize::MAX).unwrap(), typed);

    // 只读文档不提供格式化的内容。
    doc.readonly = true;
    assert!(doc.format_source().is_err());
}

#[test]
fn fixers_are_only_picked_when_the_project_uses_them() {
    let dir = scratch("fix-auto");
    let file = dir.join("a.py");
    let fix = |file: &Path| Plan::for_task(Task::Fix, language("python"), file, None, None);

    // 项目里没有迹象：修复工具不像格式化工具那样装了就使用。
    let Err(FormatError::Unset(message)) = fix(&file) else {
        panic!("没有迹象时不该选中");
    };
    assert_eq!(
        message,
        "项目未配置 Python 的修复工具（Ruff），可在设置中指定"
    );

    std::fs::write(
        dir.join("pyproject.toml"),
        "[tool.ruff]\nline-length = 100\n",
    )
    .unwrap();
    let plan = fix(&file).unwrap();
    assert_eq!(plan.auto, Some(("Ruff", Some("pyproject.toml".to_owned()))));
    assert_eq!(plan.task(), Task::Fix);
    assert_eq!(plan.args[..3], ["ruff", "check", "--fix"]);
    // 格式化仍使用 `ruff format`。
    let plan = Plan::new(language("python"), &file, None, None).unwrap();
    assert_eq!(plan.args[..2], ["ruff", "format"]);

    let Err(FormatError::Unset(message)) =
        Plan::for_task(Task::Fix, language("go"), &dir.join("a.go"), None, None)
    else {
        panic!("Go 没有修复工具的预设");
    };
    assert_eq!(message, "Go 无可自动使用的修复工具，请在设置中指定命令");

    std::fs::write(dir.join("eslint.config.mjs"), "export default [];\n").unwrap();
    let plan = Plan::for_task(
        Task::Fix,
        language("typescript"),
        &dir.join("a.ts"),
        None,
        None,
    )
    .unwrap();
    assert_eq!(
        plan.auto,
        Some(("ESLint", Some("eslint.config.mjs".to_owned())))
    );
}

#[test]
fn json_budget_counts_all_selections_and_detects_bad_input() {
    use crate::DocumentId;
    use winc_core::transform::{JsonError, JsonLayout};

    let mut doc = Document::from_text(DocumentId(1), "[ 1 ]\n[ \"中\" ]\n[1,]");
    doc.set_selections(vec![Selection::new(0, 5), Selection::new(6, 13)], 1);
    assert_eq!(doc.json_output_bytes(JsonLayout::Compact), Ok(10));
    doc.add_selection(Selection::new(14, 18));
    assert_eq!(
        doc.json_output_bytes(JsonLayout::Compact),
        Err(JsonError::Invalid(17))
    );
}

