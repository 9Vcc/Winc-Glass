//! 右键菜单和文件类型登记的测试：用内存里的注册表代替系统的。

use std::collections::BTreeMap;
use std::path::Path;

use winc_i18n::Locale;

use super::registry::*;

/// 内存里的注册表：（是否全机之下，注册表项）到各个值；数字写成十进制的文字。
#[derive(Default)]
struct Fake(BTreeMap<(bool, String), BTreeMap<String, String>>);

impl Fake {
    /// 返回当前用户之下 `key` 中名为 `name` 的值。
    fn value(&self, key: &str, name: &str) -> Option<&str> {
        let values = self.0.get(&(false, key.to_owned()))?;
        values.get(name).map(String::as_str)
    }

    /// 在全机之下登记右键菜单，如同 MSI 安装的那样。
    fn with_machine_menu(mut self) -> Fake {
        for class in MENU_CLASSES {
            let key = format!(r"{}\command", menu_key(class));
            self.0.entry((true, key)).or_default();
        }
        self
    }
}

impl Registry for Fake {
    fn has_key(&self, machine: bool, key: &str) -> bool {
        self.0.contains_key(&(machine, key.to_owned()))
    }

    fn has_value(&self, key: &str, name: &str) -> bool {
        self.value(key, name).is_some()
    }

    fn text(&self, key: &str, name: &str) -> Option<String> {
        self.value(key, name).map(str::to_owned)
    }

    fn subkeys(&self, machine: bool, key: &str) -> Vec<String> {
        let prefix = format!(r"{key}\");
        let mut names: Vec<String> = self
            .0
            .keys()
            .filter(|(m, k)| *m == machine && k.starts_with(&prefix))
            .map(|(_, k)| &k[prefix.len()..])
            .map(|rest| rest.split('\\').next().unwrap_or(rest))
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    fn set_text(&mut self, key: &str, name: &str, data: &str) {
        let values = self.0.entry((false, key.to_owned())).or_default();
        values.insert(name.to_owned(), data.to_owned());
    }

    fn set_number(&mut self, key: &str, name: &str, data: u32) {
        if let Some(values) = self.0.get_mut(&(false, key.to_owned())) {
            values.insert(name.to_owned(), data.to_string());
        }
    }

    fn delete_value(&mut self, key: &str, name: &str) {
        if let Some(values) = self.0.get_mut(&(false, key.to_owned())) {
            values.remove(name);
        }
    }

    fn delete_tree(&mut self, key: &str) {
        let under = format!(r"{key}\");
        self.0
            .retain(|(machine, k), _| *machine || !(k == key || k.starts_with(&under)));
    }

    fn delete_if_empty(&mut self, key: &str) {
        let under = format!(r"{key}\");
        let children = self.0.keys().any(|(m, k)| !*m && k.starts_with(&under));
        let entry = (false, key.to_owned());
        if !children && self.0.get(&entry).is_some_and(BTreeMap::is_empty) {
            self.0.remove(&entry);
        }
    }
}

/// 测试用的菜单：程序在带空格的目录里，文字是中文的。
fn menu() -> Menu<'static> {
    let (file, folder) = menu_labels(Locale::ZhCn);
    Menu {
        exe: Path::new(r"C:\Program Files\Winc\winc.exe"),
        file,
        folder,
    }
}

#[test]
fn a_machine_wide_menu_is_hidden_rather_than_removed() {
    let mut registry = Fake::default().with_machine_menu();
    assert!(menu_on(&registry));

    // 全机之下的登记改不了：在当前用户之下遮住它，不另写一份。
    set_menu(&mut registry, None, false);
    assert!(!menu_on(&registry));
    for class in MENU_CLASSES {
        let key = menu_key(class);
        assert_eq!(registry.value(&key, "LegacyDisable"), Some(""));
        assert!(registry.has_key(true, &format!(r"{key}\command")));
        assert!(!registry.has_key(false, &format!(r"{key}\command")));
    }

    set_menu(&mut registry, Some(&menu()), false);
    assert!(menu_on(&registry));
    for class in MENU_CLASSES {
        let key = menu_key(class);
        assert_eq!(registry.value(&key, "LegacyDisable"), None);
        assert_eq!(registry.value(&key, ""), None);
    }
}

#[test]
fn listing_the_file_types_keeps_other_programs_entries() {
    let mut registry = Fake::default();
    registry.0.entry((false, CHOICES.to_owned())).or_default();
    let json = r"Software\Classes\.JSON\OpenWithProgids";
    registry.set_text(json, "other.json", "");
    assert!(!types_on(&registry));

    set_types(&mut registry, true);
    assert!(types_on(&registry));
    for kind in FILE_TYPES {
        let (key, name) = listing(kind);
        assert_eq!(registry.value(&key, &name), Some(""), "{kind}");
    }
    assert_eq!(registry.value(CHOICES, "FileTypes"), Some("1"));

    // 去掉：只删 Winc 的那一项，别的程序的留着；空了的项一并去掉。
    set_types(&mut registry, false);
    assert!(!types_on(&registry));
    assert_eq!(registry.value(json, "other.json"), Some(""));
    assert_eq!(registry.value(json, "winc.JSON"), None);
    assert!(!registry.has_key(false, r"Software\Classes\.MD\OpenWithProgids"));
    assert!(!registry.has_key(false, r"Software\Classes\.MD"));
    // 记为关：安装程序默认会列入，升级时据此保持关着。
    assert_eq!(registry.value(CHOICES, "FileTypes"), Some("0"));
}

#[test]
fn registering_default_apps_writes_no_default_program() {
    let mut registry = Fake::default();
    let exe = Path::new(r"C:\Portable\winc.exe");
    register_default_apps(&mut registry, exe, capability_description(Locale::EnUs));

    // 默认程序记在 `Software\Classes\.<扩展名>` 下，登记不能写到那里。
    assert!(
        registry
            .0
            .keys()
            .all(|(_, key)| !key.starts_with(r"Software\Classes\."))
    );
    let files = format!(r"{CAPABILITIES}\FileAssociations");
    assert_eq!(registry.value(&files, ".txt"), Some("winc.file"));
    let command = registry.value(r"Software\Classes\winc.file\shell\open\command", "");
    assert_eq!(command, Some(r#""C:\Portable\winc.exe" "%1""#));
    // 旁边的 icons 目录没有图标文件时退回程序自身的图标。
    let icon = registry.value(r"Software\Classes\winc.file\DefaultIcon", "");
    assert_eq!(icon, Some(r"C:\Portable\winc.exe,0"));
}

/// 临时目录里放有文档图标的 `winc.exe`（文件本身不需要存在）。
struct Icons {
    _dir: tempfile::TempDir,
    exe: std::path::PathBuf,
}

impl Icons {
    fn new() -> Icons {
        let dir = tempfile::tempdir().expect("temp dir");
        let icons = dir.path().join("icons");
        std::fs::create_dir_all(&icons).expect("icons dir");
        for icon in ["text", "rust", "markdown"] {
            std::fs::write(icons.join(format!("{icon}.ico")), b"ico").expect("icon file");
        }
        let exe = dir.path().join("winc.exe");
        Icons { _dir: dir, exe }
    }

    fn icon(&self, name: &str) -> String {
        self.exe
            .parent()
            .expect("exe dir")
            .join("icons")
            .join(format!("{name}.ico"))
            .display()
            .to_string()
    }
}

/// 在内存注册表中建一个系统生成的自动 `ProgID`：只有打开命令，没有图标。
fn add_auto_file(registry: &mut Fake, name: &str, command: &str) {
    registry.set_text(
        &format!(r"Software\Classes\{name}\shell\open\command"),
        "",
        command,
    );
}

#[test]
fn registering_default_apps_uses_the_text_document_icon() {
    let fixture = Icons::new();
    let mut registry = Fake::default();
    register_default_apps(
        &mut registry,
        &fixture.exe,
        capability_description(Locale::EnUs),
    );
    assert_eq!(
        registry.value(r"Software\Classes\winc.file\DefaultIcon", ""),
        Some(fixture.icon("text").as_str())
    );
}

#[test]
fn repairing_auto_file_icons_fills_in_document_icons() {
    let fixture = Icons::new();
    let exe = fixture.exe.as_path();
    let mut registry = Fake::default();
    let command = format!(r#""{}" "%1""#, exe.display());
    // 类型表里的扩展名、没有专用图标的扩展名，以及路径大小写不同的打开命令。
    add_auto_file(&mut registry, "gitignore_auto_file", &command);
    add_auto_file(&mut registry, "gitattributes_auto_file", &command);
    add_auto_file(&mut registry, "rs_auto_file", &command);
    add_auto_file(&mut registry, "MD_auto_file", &command.to_uppercase());
    // 别的程序的自动 ProgID 不动。
    add_auto_file(
        &mut registry,
        "rb_auto_file",
        r#""C:\Other\other.exe" "%1""#,
    );
    // 用户自定义过的图标不动。
    add_auto_file(&mut registry, "lrc_auto_file", &command);
    registry.set_text(
        r"Software\Classes\lrc_auto_file\DefaultIcon",
        "",
        r"C:\Icons\custom.ico",
    );
    // 之前退回程序自身图标的项改掉。
    add_auto_file(&mut registry, "log_auto_file", &command);
    registry.set_text(
        r"Software\Classes\log_auto_file\DefaultIcon",
        "",
        &format!("{},0", exe.display()),
    );

    assert!(repair_auto_file_icons(&mut registry, exe));
    let value = |name: &str| {
        registry
            .value(&format!(r"Software\Classes\{name}\DefaultIcon"), "")
            .map(str::to_owned)
    };
    // `.gitignore` 和 `.log` 属于文本分组，与 `.txt` 用同一个图标。
    assert_eq!(value("gitignore_auto_file"), Some(fixture.icon("text")));
    assert_eq!(value("log_auto_file"), Some(fixture.icon("text")));
    // 类型表之外的扩展名用与 `.txt` 相同的图标。
    assert_eq!(value("gitattributes_auto_file"), Some(fixture.icon("text")));
    // 类型表里的扩展名用它自己分组的图标。
    assert_eq!(value("rs_auto_file"), Some(fixture.icon("rust")));
    assert_eq!(value("MD_auto_file"), Some(fixture.icon("markdown")));
    // 别的程序和自定义图标不动。
    assert_eq!(value("rb_auto_file"), None);
    assert_eq!(
        value("lrc_auto_file"),
        Some(r"C:\Icons\custom.ico".to_owned())
    );
    // 再修一次没有改动。
    assert!(!repair_auto_file_icons(&mut registry, exe));
}

#[test]
fn repairing_auto_file_icons_without_icons_changes_nothing() {
    let dir = tempfile::tempdir().expect("temp dir");
    let exe = dir.path().join("winc.exe");
    let mut registry = Fake::default();
    let command = format!(r#""{}" "%1""#, exe.display());
    add_auto_file(&mut registry, "gitignore_auto_file", &command);
    assert!(!repair_auto_file_icons(&mut registry, &exe));
    assert_eq!(
        registry.value(r"Software\Classes\gitignore_auto_file\DefaultIcon", ""),
        None
    );
}

#[test]
fn registering_default_apps_uses_the_types_own_progid() {
    let mut registry = Fake::default();
    for class in ["winc.GITIGNORE", "winc.LOCK"] {
        registry.0.insert(
            (
                false,
                format!(r"Software\Classes\{class}\shell\open\command"),
            ),
            BTreeMap::new(),
        );
    }
    register_default_apps(
        &mut registry,
        Path::new(r"C:\Program Files\Winc\winc.exe"),
        capability_description(Locale::ZhCn),
    );

    let files = format!(r"{CAPABILITIES}\FileAssociations");
    assert_eq!(registry.value(&files, ".gitignore"), Some("winc.GITIGNORE"));
    assert_eq!(registry.value(&files, ".lock"), Some("winc.LOCK"));
}

#[test]
fn file_types_match_the_installer() {
    let nsi = include_str!("../../../../release/windows/installer.nsi");
    let block = nsi
        .split_once("!macro ForEachFileType Action")
        .expect("installer file type macro")
        .1;
    let block = block
        .split_once("!macroend")
        .expect("installer file type macro end")
        .0;
    let mut installer: Vec<&str> = block
        .lines()
        .filter_map(|line| line.trim().strip_prefix("!insertmacro ${Action} "))
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    let mut registered = FILE_TYPES.to_vec();
    installer.sort_unstable();
    registered.sort_unstable();
    assert_eq!(registered, installer);
}

#[test]
fn file_type_icons_match_the_installer() {
    let nsi = include_str!("../../../../release/windows/installer.nsi");
    let block = nsi
        .split_once("!macro ForEachFileType Action")
        .expect("installer file type macro")
        .1;
    let block = block
        .split_once("!macroend")
        .expect("installer file type macro end")
        .0;
    let mut pairs = 0;
    for line in block
        .lines()
        .filter_map(|line| line.trim().strip_prefix("!insertmacro ${Action} "))
    {
        let mut parts = line.split_whitespace();
        let kind = parts.next().expect("type name");
        let icon = parts.next().expect("icon name");
        assert_eq!(icon_for(kind), icon, "{kind}");
        assert_eq!(icon_for(&kind.to_lowercase()), icon, "{kind}");
        pairs += 1;
    }
    assert_eq!(pairs, FILE_TYPES.len());
    // 不在类型表里的扩展名用与 `.txt` 相同的文档图标。
    assert_eq!(icon_for("txt"), icon_for("gitattributes"));
}
