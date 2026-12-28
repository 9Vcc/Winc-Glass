//! 登录 shell 环境的测试：只取两个标记之间的内容、丢弃 shell 自身的状态变量，以及超时与
//! 缺少标记时的失败。

use super::*;

#[test]
fn only_what_is_between_the_markers_counts() {
    let output = format!(
        "Welcome!\n{MARKER}PATH=/opt/homebrew/bin:/usr/bin\0LANG=zh_CN.UTF-8\0\
             MULTI=a\nb\0PWD=/tmp\0SHLVL=2\0=broken\0{MARKER}bye\n"
    );
    let vars = parse(output.as_bytes()).unwrap();
    let get = |name: &str| {
        vars.iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.to_string_lossy().into_owned())
    };
    assert_eq!(get("PATH").as_deref(), Some("/opt/homebrew/bin:/usr/bin"));
    assert_eq!(get("LANG").as_deref(), Some("zh_CN.UTF-8"));
    // 值中含换行不会被拆错；shell 自身的状态变量被排除。
    assert_eq!(get("MULTI").as_deref(), Some("a\nb"));
    assert_eq!((get("PWD"), get("SHLVL")), (None, None));
    assert_eq!(vars.len(), 3);

    assert!(parse(b"no markers").is_none());
    assert!(
        parse(format!("{MARKER}A=1\0{MARKER}").as_bytes()).is_none(),
        "没有 PATH 不算数"
    );
}

#[test]
fn fnm_path_respects_fnm_dir_order_and_deduplicates() {
    let make_vars = |pairs: &[(&str, &str)]| -> Vars {
        pairs
            .iter()
            .map(|(k, v)| (OsString::from(k), OsString::from(v)))
            .collect()
    };
    let path_of = |vars: &Vars| -> String {
        super::super::value_of(vars, "PATH", true)
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };

    // 显式设置非空 FNM_DIR 时只查该目录，不回退到历史残留的 APPDATA\fnm。
    let mut vars = make_vars(&[
        ("Path", r"C:\Windows\System32;"),
        ("FNM_DIR", r"D:\custom-fnm"),
        ("APPDATA", r"C:\Users\alice\AppData\Roaming"),
    ]);
    let appdata_default = Path::new(r"C:\Users\alice\AppData\Roaming")
        .join("fnm")
        .join("aliases")
        .join("default");
    add_fnm_with(&mut vars, |dir| dir == appdata_default);
    assert_eq!(path_of(&vars), r"C:\Windows\System32;");

    // FNM_DIR 为空时按 APPDATA\fnm -> USERPROFILE\.fnm 查找，且不产生多余的 `;;`。
    let mut vars = make_vars(&[
        ("Path", r"C:\Windows\System32;"),
        ("FNM_DIR", ""),
        ("APPDATA", r"C:\Users\alice\AppData\Roaming"),
        ("USERPROFILE", r"C:\Users\alice"),
    ]);
    add_fnm_with(&mut vars, |dir| dir == appdata_default);
    assert_eq!(
        path_of(&vars),
        format!(r"C:\Windows\System32;{}", appdata_default.display())
    );

    // 已在 PATH 中（不同大小写、带引号与末尾斜杠）时不重复追加；PATH 为空时不带前导 `;`。
    let mut vars = make_vars(&[
        (
            "Path",
            &format!(r#""{}\""#, appdata_default.display()).to_uppercase(),
        ),
        ("APPDATA", r"C:\Users\alice\AppData\Roaming"),
    ]);
    let before = path_of(&vars);
    add_fnm_with(&mut vars, |dir| dir == appdata_default);
    assert_eq!(path_of(&vars), before);

    let mut empty_path = make_vars(&[("Path", ""), ("USERPROFILE", r"C:\Users\alice")]);
    let legacy = Path::new(r"C:\Users\alice")
        .join(".fnm")
        .join("aliases")
        .join("default");
    add_fnm_with(&mut empty_path, |dir| dir == legacy);
    assert_eq!(path_of(&empty_path), legacy.display().to_string());
}
