//! 命令行 `winc plugin new`、`winc plugin check`、`winc plugin pack` 与 `winc plugin import-vscode`
//! 的测试。

use winc_backend::fs;
use winc_preview::zip::Archive;

use super::*;
use crate::app::plugins::{MAX_OVERVIEW_BYTES, run_command};
use crate::cli::plugin::Command;

/// 执行子命令，返回退出码、标准输出与标准错误的文字。
fn run(command: &Command) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_command(command, &mut out, &mut err);
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (code, text(out), text(err))
}

#[test]
fn plugin_pack_is_reproducible_and_installs_through_the_installer() {
    let dir = search_folder("plugin-cli-pack");
    let root = dir.join("plugins");
    let folder = dir.join("work");
    fs::create_dir_all(folder.join("themes")).unwrap();
    fs::create_dir_all(folder.join("locales")).unwrap();
    let manifest = r#"{
  "id": "acme.pack", "name": "%name%", "version": "1.2.0", "winc": ">=0.2.0",
  "contributes": {"themes": ["themes/night.json"]}
}"#;
    for (file, text) in [
        ("plugin.json", manifest),
        (
            "themes/night.json",
            r#"{"name": "Night", "base": "winc-night"}"#,
        ),
        ("themes/unused.json", "{}"),
        ("locales/en-US.json", r#"{"name": "Acme Pack"}"#),
        ("locales/notes.txt", "not a locale"),
        ("README.md", "readme"),
        ("Overview.md", "intro"),
        ("LICENSE", "license"),
        ("notes.txt", "notes"),
        (".env", "secret"),
    ] {
        fs::write(folder.join(file), text.as_bytes()).unwrap();
    }

    let pack = |name: &str| {
        let output = dir.join(name);
        let command = Command::Pack {
            folder: Some(folder.clone()),
            output: Some(output.clone()),
        };
        let (code, out, err) = run(&command);
        assert_eq!((code, err.as_str()), (0, ""), "{out}");
        fs::read(output).unwrap()
    };
    let bytes = pack("first.zip");
    assert_eq!(bytes, pack("second.zip"));
    let zip = Archive::open(&bytes).unwrap();
    let names: Vec<&str> = zip.names().collect();
    assert_eq!(
        names,
        [
            "LICENSE",
            "Overview.md",
            "README.md",
            "locales/en-US.json",
            "plugin.json",
            "themes/night.json"
        ]
    );

    // 经设置页面的安装过程安装压缩包，安装后的插件读取时没有问题。
    let mut app = app_with(&dir, false);
    app.config.plugins_enabled = Some(true);
    let load = |root: &Path| Arc::new(PluginCatalog::load(root.to_path_buf(), &[], || true));
    app.receive_plugins(Some(load(&root)));
    app.prepare_plugin(dir.join("first.zip"), true);
    let installed = root.join("acme.pack");
    for name in names {
        let source = fs::read(folder.join(name)).unwrap();
        assert_eq!(fs::read(installed.join(name)).unwrap(), source, "{name}");
    }
    app.receive_plugins(Some(load(&root)));
    assert_eq!(app.plugin_row(0).unwrap().0, "Acme Pack");
    let problems = &app.settings.listed.plugin_details_page[0].problems;
    assert!(problems.is_empty(), "{problems:?}");

    // 介绍超过 64 KiB 时检查报告错误，也不打包。
    let big = vec![b'#'; MAX_OVERVIEW_BYTES as usize + 1];
    fs::write(folder.join("Overview.md"), &big).unwrap();
    let (code, out, _) = run(&Command::Check {
        folder: Some(folder.clone()),
    });
    assert_eq!(code, 1);
    let line = format!(
        "{}: {}: {}",
        folder.join("Overview.md").display(),
        t!("cmd-cli-plugin-error"),
        t!("cmd-cli-plugin-overview-too-large")
    );
    assert!(out.lines().any(|text| text == line), "{out}");
    fs::write(folder.join("Overview.md"), b"intro").unwrap();

    // 超过 1 MiB 的清单不读入，检查直接报告。
    let padded = format!("{manifest}{}", " ".repeat(1 << 20));
    fs::write(folder.join("plugin.json"), padded.as_bytes()).unwrap();
    let (code, out, _) = run(&Command::Check {
        folder: Some(folder.clone()),
    });
    assert_eq!(code, 1);
    assert!(
        out.contains(t!("settings-plugin-manifest-too-large")),
        "{out}"
    );
    fs::write(folder.join("plugin.json"), manifest.as_bytes()).unwrap();

    delete_for_test(&dir).unwrap();
}
