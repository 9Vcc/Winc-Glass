//! 右键菜单和文件类型在注册表中的登记：写哪些项、怎样判断开着，不依赖具体的注册表。

use std::path::Path;

use winc_i18n::Locale;

/// 安装程序登记的、Winc 能打开的文件类型（扩展名，写法同 `installer.nsi` 的
/// `ForEachFileType`，测试核对两处一致）。
pub(super) const FILE_TYPES: &[&str] = &[
    "ADA",
    "ADB",
    "ADOC",
    "ADS",
    "ASCIIDOC",
    "ASD",
    "ASH",
    "ASL",
    "ASM",
    "ASTRO",
    "ATOM",
    "AWK",
    "AXAML",
    "BAS",
    "BASH",
    "BAZEL",
    "BB",
    "BIB",
    "BZL",
    "C",
    "CADDYFILE",
    "CC",
    "CFG",
    "CJ",
    "CJS",
    "CL",
    "CLJ",
    "CLJC",
    "CLJS",
    "CLS",
    "CMAKE",
    "CODE-WORKSPACE",
    "COMP",
    "CONF",
    "CPP",
    "CPPM",
    "CS",
    "CSPROJ",
    "CSS",
    "CSV",
    "CSX",
    "CTS",
    "CU",
    "CUE",
    "CUH",
    "CXX",
    "D",
    "DART",
    "DESKTOP",
    "DI",
    "DIFF",
    "DOCKERFILE",
    "DPK",
    "DPR",
    "DTS",
    "DTSI",
    "DTX",
    "EDN",
    "EL",
    "ELM",
    "ENV",
    "EPUB",
    "ERL",
    "ESCRIPT",
    "ETS",
    "EX",
    "EXS",
    "F",
    "F03",
    "F08",
    "F18",
    "F77",
    "F90",
    "F95",
    "FISH",
    "FOR",
    "FRAG",
    "FS",
    "FSI",
    "FSPROJ",
    "FSX",
    "FX",
    "FXH",
    "G4",
    "GAWK",
    "GD",
    "GEMSPEC",
    "GEOJSON",
    "GEOM",
    "GITIGNORE",
    "GLEAM",
    "GLSL",
    "GO",
    "GODOT",
    "GQL",
    "GRADLE",
    "GRAPHQL",
    "GRAPHQLS",
    "GROOVY",
    "H",
    "HAML",
    "HANDLEBARS",
    "HBS",
    "HCL",
    "HH",
    "HLSL",
    "HLSLI",
    "HPP",
    "HRL",
    "HS",
    "HSC",
    "HTM",
    "HTML",
    "HTTP",
    "HXX",
    "INF",
    "INI",
    "INL",
    "INO",
    "IPP",
    "IPR",
    "IXX",
    "J2",
    "JAI",
    "JAVA",
    "JBUILDER",
    "JINJA",
    "JINJA2",
    "JL",
    "JQ",
    "JS",
    "JSON",
    "JSON5",
    "JSONC",
    "JSONL",
    "JSX",
    "JUST",
    "KDL",
    "KML",
    "KSH",
    "KT",
    "KTS",
    "LEAN",
    "LESS",
    "LIQUID",
    "LISP",
    "LL",
    "LOCK",
    "LOG",
    "LPR",
    "LSP",
    "LTX",
    "LUA",
    "LUAU",
    "M",
    "MAK",
    "MARKDOWN",
    "MBT",
    "MBTI",
    "MD",
    "MDOWN",
    "MDX",
    "MERMAID",
    "MJS",
    "MK",
    "MKD",
    "MKDN",
    "ML",
    "MLI",
    "MLL",
    "MLY",
    "MM",
    "MMD",
    "MTS",
    "MUSTACHE",
    "NASM",
    "NDJSON",
    "NGINX",
    "NIM",
    "NIMBLE",
    "NIMS",
    "NIX",
    "NJK",
    "NOMAD",
    "NU",
    "NUNJUCKS",
    "NUSPEC",
    "ODIN",
    "PAS",
    "PATCH",
    "PDF",
    "PHP",
    "PHP3",
    "PHP4",
    "PHP5",
    "PHP8",
    "PHPS",
    "PHTML",
    "PL",
    "PLG",
    "PLIST",
    "PM",
    "POD",
    "PODSPEC",
    "PP",
    "PRISMA",
    "PROLOG",
    "PROPERTIES",
    "PROPS",
    "PROTO",
    "PS1",
    "PSD1",
    "PSGI",
    "PSM1",
    "PXD",
    "PY",
    "PYI",
    "PYX",
    "QML",
    "QMLTYPES",
    "R",
    "RAKE",
    "RB",
    "RBI",
    "REST",
    "RESX",
    "RKT",
    "ROCKSPEC",
    "RPROFILE",
    "RQ",
    "RS",
    "RSS",
    "RST",
    "S",
    "SASS",
    "SBT",
    "SC",
    "SCALA",
    "SCM",
    "SCSS",
    "SERVICE",
    "SH",
    "SLD",
    "SOL",
    "SPARQL",
    "SQL",
    "SS",
    "STAR",
    "STORYBOARD",
    "STY",
    "SUBLIME-PROJECT",
    "SV",
    "SVELTE",
    "SVG",
    "SVH",
    "SWIFT",
    "T",
    "TAB",
    "TARGETS",
    "TCL",
    "TESC",
    "TESE",
    "TEX",
    "TEXTILE",
    "TF",
    "TFTEST",
    "TFVARS",
    "THRIFT",
    "TK",
    "TOML",
    "TPP",
    "TRES",
    "TS",
    "TSCN",
    "TSV",
    "TSX",
    "TXT",
    "TYP",
    "V",
    "VALA",
    "VAPI",
    "VB",
    "VBPROJ",
    "VCXPROJ",
    "VERT",
    "VH",
    "VHD",
    "VHDL",
    "VIM",
    "VUE",
    "WAST",
    "WAT",
    "WEBMANIFEST",
    "WGSL",
    "WINC-PROJECT",
    "WSDL",
    "WXML",
    "WXS",
    "WXSS",
    "XAML",
    "XCSCHEME",
    "XHTML",
    "XIB",
    "XML",
    "XSD",
    "XSL",
    "XSLT",
    "YAML",
    "YML",
    "ZIG",
    "ZON",
    "ZSH",
];

/// 各文件类型分组使用的文档图标（`release/windows/icons/<图标名>.ico`），写法同
/// `installer.nsi` 的 `ForEachFileType` 第二个参数，测试核对两处一致。
const ICON_GROUPS: &[(&str, &[&str])] = &[
    ("c", &["C", "CU", "CUH", "H", "INL", "INO"]),
    (
        "code",
        &[
            "ADA", "ADB", "ADS", "ASD", "ASL", "ASM", "BAS", "BB", "CJ", "CL", "CLJ", "CLJC",
            "CLJS", "CMAKE", "COMP", "CUE", "D", "DART", "DI", "DPK", "DPR", "DTS", "DTSI", "EDN",
            "EL", "ELM", "ERL", "ESCRIPT", "ETS", "EX", "EXS", "F", "F03", "F08", "F18", "F77",
            "F90", "F95", "FOR", "FRAG", "FS", "FSI", "FSX", "FX", "FXH", "G4", "GD", "GEOM",
            "GLEAM", "GLSL", "GQL", "GRADLE", "GRAPHQL", "GRAPHQLS", "GROOVY", "HCL", "HLSL",
            "HLSLI", "HRL", "HS", "HSC", "HTTP", "JAI", "JBUILDER", "JL", "JQ", "LEAN", "LISP",
            "LL", "LPR", "LSP", "M", "MBT", "MBTI", "MERMAID", "ML", "MLI", "MLL", "MLY", "MM",
            "MMD", "NASM", "NIM", "NIMBLE", "NIMS", "NIX", "NOMAD", "ODIN", "PAS", "PL", "PLG",
            "PM", "POD", "PODSPEC", "PP", "PRISMA", "PROLOG", "PROTO", "PSGI", "QML", "QMLTYPES",
            "R", "REST", "RKT", "ROCKSPEC", "RPROFILE", "RQ", "S", "SBT", "SC", "SCALA", "SCM",
            "SLD", "SOL", "SPARQL", "SS", "SV", "SVH", "T", "TCL", "TESC", "TESE", "TF", "TFTEST",
            "TFVARS", "THRIFT", "TK", "TYP", "V", "VALA", "VAPI", "VB", "VERT", "VH", "VHD",
            "VHDL", "WAST", "WAT", "WGSL", "WXS",
        ],
    ),
    (
        "config",
        &[
            "CADDYFILE",
            "CFG",
            "CONF",
            "DESKTOP",
            "DOCKERFILE",
            "ENV",
            "GODOT",
            "INF",
            "INI",
            "KDL",
            "NGINX",
            "PROPERTIES",
            "SERVICE",
            "TOML",
            "TRES",
            "TSCN",
        ],
    ),
    (
        "cpp",
        &[
            "CC", "CPP", "CPPM", "CXX", "HH", "HPP", "HXX", "IPP", "IXX", "TPP",
        ],
    ),
    ("csharp", &["CS", "CSX"]),
    ("go", &["GO"]),
    ("java", &["JAVA"]),
    ("javascript", &["CJS", "JS", "JSX", "MJS"]),
    (
        "json",
        &[
            "GEOJSON",
            "JSON",
            "JSON5",
            "JSONC",
            "JSONL",
            "NDJSON",
            "WEBMANIFEST",
        ],
    ),
    ("kotlin", &["KT", "KTS"]),
    ("lua", &["LUA", "LUAU"]),
    (
        "markdown",
        &["MARKDOWN", "MD", "MDOWN", "MDX", "MKD", "MKDN"],
    ),
    (
        "markup",
        &[
            "ASTRO",
            "ATOM",
            "AXAML",
            "BIB",
            "CLS",
            "CSPROJ",
            "DTX",
            "FSPROJ",
            "HAML",
            "HANDLEBARS",
            "HBS",
            "HTM",
            "HTML",
            "J2",
            "JINJA",
            "JINJA2",
            "KML",
            "LIQUID",
            "LTX",
            "MUSTACHE",
            "NJK",
            "NUNJUCKS",
            "NUSPEC",
            "PLIST",
            "PROPS",
            "RESX",
            "RSS",
            "STORYBOARD",
            "STY",
            "SVELTE",
            "SVG",
            "TARGETS",
            "TEX",
            "TEXTILE",
            "VBPROJ",
            "VCXPROJ",
            "WSDL",
            "WXML",
            "XAML",
            "XCSCHEME",
            "XHTML",
            "XIB",
            "XML",
            "XSD",
            "XSL",
            "XSLT",
        ],
    ),
    (
        "php",
        &["PHP", "PHP3", "PHP4", "PHP5", "PHP8", "PHPS", "PHTML"],
    ),
    (
        "project",
        &["CODE-WORKSPACE", "IPR", "SUBLIME-PROJECT", "WINC-PROJECT"],
    ),
    (
        "python",
        &["BAZEL", "BZL", "PXD", "PY", "PYI", "PYX", "STAR"],
    ),
    ("ruby", &["GEMSPEC", "RAKE", "RB", "RBI"]),
    ("rust", &["RS"]),
    (
        "script",
        &[
            "ASH", "AWK", "BASH", "FISH", "GAWK", "JUST", "KSH", "MAK", "MK", "NU", "PS1", "PSD1",
            "PSM1", "SH", "VIM", "ZSH",
        ],
    ),
    ("sql", &["SQL"]),
    ("style", &["CSS", "LESS", "SASS", "SCSS", "WXSS"]),
    ("swift", &["SWIFT"]),
    ("table", &["CSV", "TAB", "TSV"]),
    (
        "text",
        &[
            "ADOC",
            "ASCIIDOC",
            "DIFF",
            "EPUB",
            "GITIGNORE",
            "LOCK",
            "LOG",
            "PATCH",
            "PDF",
            "RST",
            "TXT",
        ],
    ),
    ("typescript", &["CTS", "MTS", "TS", "TSX"]),
    ("vue", &["VUE"]),
    ("yaml", &["YAML", "YML"]),
    ("zig", &["ZIG", "ZON"]),
];

/// 返回扩展名 `kind`（不带点，不分大小写）所属分组的图标名；不在类型表里的类型用 `text`
/// （与 `.txt` 文件相同的文档图标）。
pub(super) fn icon_for(kind: &str) -> &'static str {
    ICON_GROUPS
        .iter()
        .find(|(_, kinds)| kinds.iter().any(|k| k.eq_ignore_ascii_case(kind)))
        .map_or("text", |(icon, _)| icon)
}

/// 右键菜单所在的各类：所有文件、文件夹、文件夹里的空白处。
pub(super) const MENU_CLASSES: [&str; 3] = ["*", "Directory", r"Directory\Background"];

/// 安装程序记下用户选择的注册表项，静默升级时沿用。
pub(super) const CHOICES: &str = r"Software\DEEIX\winc";

/// 返回类 `class` 下右键菜单的注册表项。
pub(super) fn menu_key(class: &str) -> String {
    format!(r"Software\Classes\{class}\shell\winc")
}

/// 返回类型 `kind` 的候选程序列表所在的注册表项，以及 Winc 在其中的名字。
pub(super) fn listing(kind: &str) -> (String, String) {
    let key = format!(r"Software\Classes\.{kind}\OpenWithProgids");
    (key, format!("winc.{kind}"))
}

/// 读写注册表的接口：`machine` 为真时读全机之下的项，其余都在当前用户之下。
pub(super) trait Registry {
    /// 是否有注册表项 `key`。
    fn has_key(&self, machine: bool, key: &str) -> bool;
    /// 当前用户之下的 `key` 是否有名为 `name` 的值。
    fn has_value(&self, key: &str, name: &str) -> bool;
    /// 读取当前用户之下 `key` 中名为 `name` 的字符串值；不存在或不是字符串时为 `None`。
    fn text(&self, key: &str, name: &str) -> Option<String>;
    /// 列出 `machine` 之下 `key` 的子项名。
    fn subkeys(&self, machine: bool, key: &str) -> Vec<String>;
    /// 把 `key` 下名为 `name` 的值写成字符串 `data`，项不存在时创建；`name` 为空表示默认值。
    fn set_text(&mut self, key: &str, name: &str, data: &str);
    /// 把 `key` 下名为 `name` 的值写成整数 `data`，项不存在时不创建。
    fn set_number(&mut self, key: &str, name: &str, data: u32);
    /// 删除 `key` 下名为 `name` 的值。
    fn delete_value(&mut self, key: &str, name: &str);
    /// 删除 `key` 和它的全部子项。
    fn delete_tree(&mut self, key: &str);
    /// `key` 没有值也没有子项时删除它。
    fn delete_if_empty(&mut self, key: &str);
}

/// 右键菜单上显示的文字和要运行的程序。
pub(super) struct Menu<'a> {
    /// 程序的路径。
    pub exe: &'a Path,
    /// 文件上的那一项的文字。
    pub file: &'a str,
    /// 文件夹上的那一项的文字。
    pub folder: &'a str,
}

/// 返回右键菜单上文件和文件夹两项的文字，同安装程序的 `OpenFileVerb`、`OpenFolderVerb`：
/// 中文有译文，其他语言用英文，安装程序也按系统的语言选。
pub(super) fn menu_labels(locale: Locale) -> (&'static str, &'static str) {
    match locale {
        Locale::ZhCn => ("通过 Winc 打开", "在 Winc 中打开"),
        Locale::EnUs => ("Open with Winc", "Open in Winc"),
    }
}

/// 右键菜单是否显示：当前用户或全机之下登记了它，并且没有被遮住。
pub(super) fn menu_on(registry: &impl Registry) -> bool {
    let key = menu_key(MENU_CLASSES[0]);
    let command = format!(r"{key}\command");
    let added = registry.has_key(false, &command) || registry.has_key(true, &command);
    added && !registry.has_value(&key, "LegacyDisable")
}

/// 打开或关闭右键菜单，`record` 为真时记下这一选择（安装程序静默升级时沿用）。
///
/// 全机之下已经登记时不重复登记，关闭时只遮住它。
pub(super) fn set_menu(registry: &mut impl Registry, menu: Option<&Menu<'_>>, record: bool) {
    let machine = registry.has_key(true, &format!(r"{}\command", menu_key(MENU_CLASSES[0])));
    for class in MENU_CLASSES {
        let key = menu_key(class);
        match menu {
            Some(_) if machine => registry.delete_value(&key, "LegacyDisable"),
            Some(menu) => {
                let (label, target) = match class {
                    "*" => (menu.file, "%1"),
                    _ => (menu.folder, "%V"),
                };
                let exe = menu.exe.display();
                registry.delete_value(&key, "LegacyDisable");
                registry.set_text(&key, "", label);
                registry.set_text(&key, "Icon", &format!("{exe},0"));
                let command = format!(r#""{exe}" "{target}""#);
                registry.set_text(&format!(r"{key}\command"), "", &command);
            }
            None if machine => registry.set_text(&key, "LegacyDisable", ""),
            None => registry.delete_tree(&key),
        }
    }
    if record {
        registry.set_number(CHOICES, "ContextMenu", u32::from(menu.is_some()));
    }
}

/// Winc 是否列在各文件类型的候选程序中。
pub(super) fn types_on(registry: &impl Registry) -> bool {
    FILE_TYPES.iter().any(|kind| {
        let (key, name) = listing(kind);
        registry.has_value(&key, &name)
    })
}

/// 把 Winc 列入各文件类型的候选程序，或从中去掉，并记下这一选择。
pub(super) fn set_types(registry: &mut impl Registry, on: bool) {
    for kind in FILE_TYPES {
        let (key, name) = listing(kind);
        if on {
            registry.set_text(&key, &name, "");
        } else {
            registry.delete_value(&key, &name);
            registry.delete_if_empty(&key);
            registry.delete_if_empty(&format!(r"Software\Classes\.{kind}"));
        }
    }
    registry.set_number(CHOICES, "FileTypes", u32::from(on));
}

/// 「默认应用」页读取的能力描述所在的注册表项。
pub(super) const CAPABILITIES: &str = r"Software\DEEIX\winc\Capabilities";

/// 各应用登记能力描述位置的注册表项，值名是 Windows 设置中的应用名。
const REGISTERED_APPLICATIONS: &str = r"Software\RegisteredApplications";

/// 没有对应类型的 `ProgID` 时，各文件类型共用的 `ProgID`。
const SHARED_CLASS: &str = "winc.file";

/// 返回「默认应用」页中 Winc 的说明文字，其他语言用英文。
pub(super) fn capability_description(locale: Locale) -> &'static str {
    match locale {
        Locale::ZhCn => "更轻、更快、更舒适的桌面编辑器",
        Locale::EnUs => "A lighter, faster, more comfortable desktop editor",
    }
}

/// 在当前用户之下把 Winc 登记为 Windows 的「默认应用」页中可选的应用，不改变任何默认程序。
///
/// 每个文件类型指向 `winc.<类型>`（安装程序在当前用户或全机之下登记了它的打开命令时），否则
/// 指向共用的 `winc.file`，后者以 `exe` 为打开命令、以 txt 的文档图标为图标（图标文件不在时用
/// 程序自身的图标），重复登记时更新路径。
pub(super) fn register_default_apps(registry: &mut impl Registry, exe: &Path, description: &str) {
    let associations = format!(r"{CAPABILITIES}\FileAssociations");
    registry.set_text(CAPABILITIES, "ApplicationName", "Winc");
    registry.set_text(CAPABILITIES, "ApplicationDescription", description);
    let mut shared = false;
    for kind in FILE_TYPES {
        let class = format!("winc.{kind}");
        let command = format!(r"Software\Classes\{class}\shell\open\command");
        let own = registry.has_key(false, &command) || registry.has_key(true, &command);
        shared |= !own;
        let class = if own { class.as_str() } else { SHARED_CLASS };
        registry.set_text(&associations, &format!(".{}", kind.to_lowercase()), class);
    }
    if shared {
        let key = format!(r"Software\Classes\{SHARED_CLASS}");
        registry.set_text(&key, "", "Winc File");
        registry.set_text(
            &format!(r"{key}\DefaultIcon"),
            "",
            &document_icon(exe, "text"),
        );
        let exe = exe.display();
        let command = format!(r#""{exe}" "%1""#);
        registry.set_text(&format!(r"{key}\shell\open\command"), "", &command);
    }
    registry.set_text(REGISTERED_APPLICATIONS, "Winc", CAPABILITIES);
}

/// 系统为「打开方式」里选中的程序按扩展名生成的自动 `ProgID` 的名字后缀。
const AUTO_FILE_SUFFIX: &str = "_auto_file";

/// 修补自动 `ProgID`（`<扩展名>_auto_file`）缺少的文档图标。
///
/// 用户通过「打开方式」把某类文件交给 `winc.exe` 时，系统只在这些 `ProgID` 下写打开命令、不写
/// `DefaultIcon`，资源管理器会退回使用 `winc.exe` 的程序图标。打开命令指向 `exe` 的项补上文档
/// 图标：类型表里的扩展名用它分组的图标，其余（没有专用图标的类型）用与 `.txt` 相同的图标。
/// 已有的自定义图标和别的程序的项不动。有改动时返回 `true`，调用方据此通知资源管理器刷新图标。
#[allow(
    clippy::disallowed_methods,
    reason = "只访问本机：程序同目录的图标文件"
)]
pub(super) fn repair_auto_file_icons(registry: &mut impl Registry, exe: &Path) -> bool {
    let Some(dir) = exe.parent() else {
        return false;
    };
    let icons = dir.join("icons");
    let mut changed = false;
    for name in registry.subkeys(false, r"Software\Classes") {
        let Some(stem) = auto_file_stem(&name) else {
            continue;
        };
        let key = format!(r"Software\Classes\{name}");
        let Some(command) = registry.text(&format!(r"{key}\shell\open\command"), "") else {
            continue;
        };
        if !command_exe(&command).is_some_and(|path| same_exe(path, exe)) {
            continue;
        }
        let kind = stem.strip_prefix('.').unwrap_or(stem);
        let mut path = icons.join(format!("{}.ico", icon_for(kind)));
        if !path.is_file() {
            path = icons.join("text.ico");
            if !path.is_file() {
                continue;
            }
        }
        let desired = path.display().to_string();
        let target = format!(r"{key}\DefaultIcon");
        match registry.text(&target, "").as_deref() {
            None | Some("") => {}
            Some(existing) if existing == desired => continue,
            Some(existing) if is_program_icon(existing, exe) => {}
            Some(_) => continue,
        }
        registry.set_text(&target, "", &desired);
        changed = true;
    }
    changed
}

/// 返回 `name`（如 `gitignore_auto_file`）去掉了 `_auto_file` 后缀的扩展名部分（不分大小写）。
fn auto_file_stem(name: &str) -> Option<&str> {
    let len = name.len().checked_sub(AUTO_FILE_SUFFIX.len())?;
    (len > 0 && name.is_char_boundary(len) && name[len..].eq_ignore_ascii_case(AUTO_FILE_SUFFIX))
        .then(|| &name[..len])
}

/// 返回 `exe` 同目录下的文档图标路径：`icons/<icon>.ico` 存在时用它，否则退回 `exe` 自身的
/// 图标。
#[allow(
    clippy::disallowed_methods,
    reason = "只访问本机：程序同目录的图标文件"
)]
fn document_icon(exe: &Path, icon: &str) -> String {
    let path = exe
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join("icons")
        .join(format!("{icon}.ico"));
    if path.is_file() {
        path.display().to_string()
    } else {
        format!("{},0", exe.display())
    }
}

/// 从打开命令（如 `"C:\Program Files\Winc\winc.exe" "%1"`）中取出程序路径。
fn command_exe(command: &str) -> Option<&str> {
    let command = command.trim();
    match command.strip_prefix('"') {
        Some(rest) => rest.split_once('"').map(|(path, _)| path),
        None => command.split_whitespace().next(),
    }
}

/// 路径 `candidate` 是否指向程序 `exe`（Windows 路径不分大小写，分隔符和 `\\?\` 前缀写法不同
/// 也算同一个）。
fn same_exe(candidate: &str, exe: &Path) -> bool {
    normalized_path(Path::new(candidate.trim().trim_matches('"'))) == normalized_path(exe)
}

/// 规范路径以便比较：统一反斜杠、去掉 `\\?\` 前缀和末尾分隔符，转为小写。
fn normalized_path(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', r"\");
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    text.trim_end_matches('\\').to_ascii_lowercase()
}

/// `value` 是否就是程序 `exe` 自身的图标（`exe,0` 或 `"exe",0`）。
fn is_program_icon(value: &str, exe: &Path) -> bool {
    let Some((path, index)) = value.rsplit_once(',') else {
        return false;
    };
    index.trim() == "0" && same_exe(path, exe)
}
