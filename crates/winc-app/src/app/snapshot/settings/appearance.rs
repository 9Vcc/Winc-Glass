//! 外观设置的测试：字体、主题、配色和背景图。

use super::*;

/// 新建主题时用于测试的配置目录：`config.json` 放在临时目录中，主题目录在它旁边。
///
/// 外观固定为浅色：跟随系统时，系统为深色外观的机器上选用浅色主题不改变当前的配色。
fn theme_app(name: &str) -> (App, PathBuf) {
    let root = std::env::temp_dir().join(format!("winc-new-theme-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let config = root.join("config.json");
    std::fs::write(&config, "{}").unwrap();
    let mut app = blank_app(false);
    app.set_theme_choice(winc_config::ThemeChoice::Light);
    app.store.config_path = Some(config);
    (app, root)
}

/// 打开「外观」页，把 `part` 所在的一行滚到可见处后点击它。
fn click_appearance(app: &mut App, part: SettingsPart) {
    app.open_settings();
    app.settings.motion = None;
    app.settings_show_page(SettingsPage::Appearance);
    if let SettingsPart::Action(setting) = part {
        let layout = app.settings_layout();
        let row = layout.row(setting).unwrap().row;
        app.settings.scroll = (row.y - layout.body.y).clamp(0.0, layout.max_scroll());
    }
    paint(app);
    let point = settings_point(app, part);
    click(app, point);
}

#[test]
fn deleting_a_custom_theme_confirms_the_file_and_persists_the_fallback() {
    use winit::keyboard::{Key, NamedKey};

    use crate::app::input::context_menu::{MenuCommand, MenuTarget};

    let (mut app, root) = theme_app("delete");
    app.new_theme(true);
    app.set_named_theme(false, 1);
    app.new_theme(false);
    assert_ne!(app.palette, app.appearance.themes.list(false)[0].palette);
    app.run_action(winc_keymap::Action::SplitRight);
    assert!(app.editor.panes.is_split());
    app.open_settings();
    app.settings.motion = None;
    app.settings_show_page(SettingsPage::Appearance);
    paint(&mut app);
    let dir = root.join("themes");
    let file = dir.join("my-theme-2.json");
    let edited_tab = app.editor.active().unwrap().id;
    let index = app.theme_slot(false);
    let builtin = settings_point(&app, SettingsPart::NamedTheme(false, 0));
    assert_eq!(
        app.settings_part_at(builtin.0, builtin.1),
        Some(SettingsPart::NamedTheme(false, 0))
    );
    app.context_click(builtin.0, builtin.1);
    assert!(app.overlays.context_menu.is_none());
    let point = settings_point(&app, SettingsPart::NamedTheme(false, index));
    app.context_click(point.0, point.1);
    assert_eq!(
        menu_commands(&app),
        [
            (MenuCommand::EditTheme, true),
            (MenuCommand::Reveal, true),
            (MenuCommand::DeleteTheme, true),
        ]
    );
    app.run_menu_command(MenuCommand::DeleteTheme);
    let alert = app.overlays.alert.as_ref().unwrap();
    assert!(alert.buttons[0].destructive);
    assert!(alert.message.contains("我的主题 2"));
    assert!(alert.detail.contains("my-theme-2.json"));
    shoot_if_asked(&mut app, "custom-theme-delete-confirm");
    app.alert_key(&Key::Named(NamedKey::Escape), false);
    assert!(app.overlays.alert.is_none());
    assert_eq!(app.focus, Focus::Settings);
    assert!(file.is_file());
    assert_eq!(app.config.light_theme.as_deref(), Some("my-theme-2"));

    app.open_context_menu(MenuTarget::ThemeFile(false, index), point);
    app.run_menu_command(MenuCommand::DeleteTheme);
    // 等待确认时新增一个排在前面的主题，原来的下标现在指向另一个文件。
    std::fs::write(dir.join("another.json"), "{}").unwrap();
    let (themes, problems) = Themes::load(Some(&dir));
    assert!(problems.is_empty());
    app.reload_themes(Arc::new(themes));
    assert_ne!(app.theme_slot(false), index);
    app.trash = |path| std::fs::rename(path, path.with_extension("trashed"));
    app.alert_key(&Key::Named(NamedKey::Enter), false);
    assert!(file.with_extension("trashed").is_file());
    assert!(app.overlays.alert.is_none());
    assert!(app.settings.open);
    assert_eq!(app.focus, Focus::Settings);
    assert!(app.editor.documents.iter().all(|doc| doc.id != edited_tab));
    assert!(
        app.editor
            .panes
            .others
            .iter()
            .all(|pane| !pane.tabs.contains(&edited_tab))
    );
    assert!(
        app.appearance
            .themes
            .index_of(false, "my-theme-2")
            .is_none()
    );
    assert!(app.appearance.themes.index_of(false, "another").is_some());
    assert_eq!(app.config.light_theme, None);
    assert_eq!(app.theme_slot(false), 0);
    assert_eq!(*app.palette, *app.appearance.themes.list(false)[0].palette);
    assert_eq!(app.config.dark_theme.as_deref(), Some("my-theme"));

    let (saved, problems) =
        Config::parse(&std::fs::read_to_string(root.join("config.json")).unwrap());
    assert!(problems.is_empty());
    assert_eq!(saved.light_theme, None);
    assert_eq!(saved.dark_theme.as_deref(), Some("my-theme"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn deleting_a_custom_theme_for_the_other_appearance_preserves_unsaved_edits() {
    let (mut app, root) = theme_app("delete-inactive");
    app.new_theme(false);
    app.new_theme(true);
    app.run(Command::Insert("// unsaved".to_owned()));
    let id = app.editor.active().unwrap().id;
    assert!(app.editor.active().unwrap().is_dirty());
    app.set_theme_choice(winc_config::ThemeChoice::Light);
    let light = Arc::clone(&app.palette);
    app.trash = |path| std::fs::rename(path, path.with_extension("trashed"));
    let file = app.theme_file(true, app.theme_slot(true)).unwrap();
    app.delete_theme(&file);
    assert_eq!(app.config.dark_theme, None);
    assert_eq!(app.config.light_theme.as_deref(), Some("my-theme"));
    assert_eq!(app.palette, light);
    assert!(
        app.editor
            .documents
            .iter()
            .any(|doc| doc.id == id && doc.is_dirty())
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn vscode_theme_preview_cancel_save_copy_and_replace() {
    let (mut app, root) = theme_app("vscode-import");
    let path = root.join("source.jsonc");
    let write_source = |background: &str| {
        let text = r##"{"name":"Evening","type":"dark","colors":{"editor.background":"BACKGROUND","editor.foreground":"#eee","editor.selectionBackground":"#677990"},"tokenColors":[
            {"scope":"comment","settings":{"foreground":"#86a68b"}},
            {"scope":"keyword","settings":{"foreground":"#ec9aaf"}},
            {"scope":"entity.name.function","settings":{"foreground":"#f1cb83"}},
            {"scope":"string","settings":{"foreground":"#a5d6cf","fontStyle":"italic"}}
        ]}"##;
        std::fs::write(&path, text.replace("BACKGROUND", background)).unwrap();
    };
    write_source("#24334a");
    app.open_settings();
    app.settings.motion = None;
    app.settings_show_page(SettingsPage::Appearance);
    let original = app.palette.clone();
    shoot_if_asked(&mut app, "vscode-theme-import-entry");
    app.settings.theme_sources = vec![winc_theme::vscode::Source {
        name: "Evening".to_owned(),
        extension: "example.colors".to_owned(),
        path: path.clone(),
        dark: true,
    }];
    app.open_context_menu(MenuTarget::ImportTheme, (0.0, 0.0));
    assert_eq!(app.menu_label(MenuCommand::ImportTheme(0)).title, "Evening");
    app.run_menu_command(MenuCommand::ImportTheme(0));
    assert!(app.settings.theme_preview.is_some());
    assert_eq!(app.palette, original);
    assert!(!root.join("themes").exists());
    shoot_if_asked(&mut app, "vscode-theme-import-preview");
    click_appearance(&mut app, SettingsPart::Action(Setting::CancelTheme));
    assert_eq!(app.palette, original);
    assert!(!root.join("themes").exists());

    // 预览期间关闭设置，同步清除预览行状态并把选中项复位到导入入口。
    app.on_picked(Pick::ImportTheme, Some(path.clone()));
    assert!(app.settings.listed.theme_import.is_some());
    assert_eq!(app.settings.selected, Setting::ThemePreview);
    app.close_settings();
    assert_eq!(app.settings.listed.theme_import, None);
    assert_eq!(app.settings.selected, Setting::ImportTheme);
    app.open_settings();
    app.settings.motion = None;
    app.settings_show_page(SettingsPage::Appearance);

    app.set_theme_choice(winc_config::ThemeChoice::Auto);
    let before_save = std::time::Instant::now();
    let (stale, _) = winc_theme::Themes::load(Some(&root.join("themes")));
    app.on_picked(Pick::ImportTheme, Some(path.clone()));
    click_appearance(&mut app, SettingsPart::Action(Setting::SaveTheme));
    assert_eq!(app.config.dark_theme.as_deref(), Some("vscode-evening"));
    assert!(app.palette.dark, "确认后立即应用深色配色");
    app.handle_event(UserEvent::ThemesLoaded(
        before_save,
        Box::new((stale, Vec::new())),
    ));
    assert!(
        app.appearance
            .themes
            .index_of(true, "vscode-evening")
            .is_some()
    );
    let file = root.join("themes/vscode-evening.json");
    let first = std::fs::read_to_string(&file).unwrap();
    write_source("#162436");
    app.on_picked(Pick::ImportTheme, Some(path.clone()));
    assert!(app.settings_layout().row(Setting::ReplaceTheme).is_some());
    click_appearance(&mut app, SettingsPart::Action(Setting::SaveTheme));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), first);
    assert_eq!(app.config.dark_theme.as_deref(), Some("vscode-evening-2"));
    app.on_picked(Pick::ImportTheme, Some(path.clone()));
    click_appearance(&mut app, SettingsPart::Action(Setting::ReplaceTheme));
    assert_eq!(app.config.dark_theme.as_deref(), Some("vscode-evening"));
    assert_ne!(std::fs::read_to_string(&file).unwrap(), first);
    std::fs::remove_file(path).unwrap();
    let (loaded, warnings) = winc_theme::Themes::load(Some(&root.join("themes")));
    assert!(warnings.is_empty());
    let saved = &loaded.list(true)[loaded.index_of(true, "vscode-evening").unwrap()];
    assert_eq!(*saved.palette, *app.palette);
    assert_eq!(
        saved.palette.token_style(
            winc_syntax::TokenKind::String,
            winc_syntax::TokenScope::PLAIN
        ),
        winc_theme::TokenStyle {
            italic: true,
            bold: false
        }
    );
    std::fs::remove_dir_all(root).unwrap();
}

/// 窗口不透明度滑块：按下与拖动按鼠标位置调整配置和配色；拖动期间即生效，松开后写回配置。
/// 打开模糊开关的偏好默认开启，关闭后卡片底色变厚；不透明度回到 100% 时窗口恢复不透明，
/// 模糊开关不再可用。
#[test]
fn window_opacity_slider_and_blur_switch_apply_to_any_theme() {
    use crate::app::Drag;

    let (mut app, _root) = theme_app("window-opacity");
    app.window.controls = true;
    app.open_settings();
    app.settings.motion = None;
    app.settings_show_page(SettingsPage::Appearance);
    // 把窗口不透明度一行滚到可见处。
    let layout = app.settings_layout();
    let row = layout.row(Setting::WindowOpacity).unwrap().row;
    let scroll = row.y - layout.body.y + app.settings.scroll;
    app.settings.scroll = scroll.clamp(0.0, layout.max_scroll());
    paint(&mut app);

    let layout = app.settings_layout();
    let row = layout.row(Setting::WindowOpacity).unwrap();
    let parts = winc_layout::SliderParts::new(row.control);
    let y = row.control.y + row.control.h / 2.0;
    let x40 = parts.thumb_x(0.4);
    assert_eq!(
        app.settings_part_at(x40, y),
        Some(SettingsPart::Slider(Setting::WindowOpacity))
    );
    app.on_mouse_move(x40, y);
    app.on_mouse_down(MouseButton::Left);
    assert_eq!(app.pointer.drag, Drag::Slider(Setting::WindowOpacity));
    assert_eq!(app.config.ui_window_opacity, Some(40));
    assert!(app.palette.is_translucent());
    assert!((app.palette.frame_bg.a - 0.4).abs() < 1e-3);

    let x80 = parts.thumb_x(0.8);
    app.on_mouse_move(x80, y);
    assert_eq!(app.config.ui_window_opacity, Some(80));
    assert!((app.palette.frame_bg.a - 0.8).abs() < 1e-3);
    app.on_mouse_up(MouseButton::Left);
    assert_eq!(app.pointer.drag, Drag::None);
    assert!(app.settings.changed.contains(&Setting::WindowOpacity));

    // 窗口半透明且由应用绘制标题栏时模糊可用；关掉模糊后卡片保留更多底色。
    assert!(app.window_blur_available());
    assert!(app.switch_on(Setting::WindowBlur));
    assert!(app.window_blur_on());
    let blurred = app.palette.editor_bg.a;
    app.settings_toggle(Setting::WindowBlur);
    assert_eq!(app.config.ui_window_blur, Some(false));
    assert!(!app.switch_on(Setting::WindowBlur));
    assert!(!app.window_blur_on());
    assert!(app.palette.editor_bg.a > blurred);

    // 回到 100%：配色恢复不透明，模糊开关不可用，显示为关。
    app.settings_reset(Setting::WindowOpacity);
    assert!(!app.palette.is_translucent());
    assert!(!app.window_blur_available());
    assert!(!app.switch_on(Setting::WindowBlur));
}

#[test]
fn toggle_word_wrap_applies_per_pane_without_mutating_config() {
    let dir = sample_folder("pr2963-word-wrap");
    let mut app = app_with(&dir.join("short.rs"), false);
    let other = dir.join("other.rs");
    std::fs::write(&other, "fn other() {}\n").unwrap();

    // 同一文档左右分屏后，在右侧窗格开启自动换行不影响左侧窗格，也不改写全局设置。
    assert_eq!(app.config.word_wrap, None);
    assert!(!app.word_wrap_on());
    app.run_action(winc_keymap::Action::SplitRight);
    assert!(app.editor.panes.is_split());
    app.toggle_word_wrap();
    assert!(app.word_wrap_on());
    assert_eq!(app.config.word_wrap, None);
    assert_eq!(
        app.editor.active().unwrap().word_wrap_override(),
        Some(true)
    );

    let left = app.editor.panes.others[0].id;
    app.focus_pane(left);
    assert!(!app.word_wrap_on());
    assert_eq!(app.editor.active().unwrap().word_wrap_override(), None);

    // 打开其他文档不受影响。
    app.open_path(&other);
    assert!(!app.word_wrap_on());
    assert_eq!(app.editor.active().unwrap().word_wrap_override(), None);

    let _ = std::fs::remove_dir_all(&dir);
}
