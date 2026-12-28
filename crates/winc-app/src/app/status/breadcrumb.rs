//! 状态栏的路径：点击目录可逐级浏览，点击文件名可查看大纲。

use std::borrow::Cow;
use std::cell::RefCell;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use cpui_render::{Color, Snapshot};
use winc_editor::{EntryKind, keypath, list_dir};
use winc_i18n::t;

use crate::icons;

use super::*;

/// 目录菜单最多列出的项数（项，取自调参）。
///
/// 目录内的项过多（例如 `node_modules`）时，菜单难以浏览，构建开销也随之增大；超出的部分
/// 以一条说明文字代替。
const FOLDER_MENU_MAX: usize = 300;

/// 菜单项文字起点到菜单项左边缘的距离（逻辑像素，取自调参）。
///
/// 菜单项左侧是打勾标记所在的列。弹出菜单时，位置向左偏移此距离，使打勾项的文字大致对准
/// 被点击的路径段。
pub(in crate::app) const MENU_TITLE_INSET: f32 = 21.0;

/// 目录菜单里图标的大小（逻辑像素）。
#[allow(dead_code)]
const FOLDER_ICON: f32 = 16.0;

/// 目录菜单里的图标：和文件树、改动列表同一套（目录、各类文件的记号），不用系统的
/// 文件图标，菜单和侧栏看起来是一个应用。
///
/// 子菜单在菜单跟踪期间才读，那时拿不到渲染器，所以弹出菜单前把每种记号用白色画一张，读子菜单
/// 时按文件类型的颜色染色。图标只有一种颜色加不同的透明度，染色与直接用那个颜色画效果相同。
#[allow(dead_code)]
struct FolderIcons {
    /// 深色配色：文件类型的颜色按它取。
    dark: bool,
    /// 目录图标的颜色。
    folder_color: Color,
    folder: Snapshot,
    files: Vec<(icons::FileGlyph, Snapshot)>,
}

thread_local! {
    /// 弹出目录菜单前画好的图标，菜单关闭后清掉。
    static FOLDER_ICONS: RefCell<Option<FolderIcons>> = const { RefCell::new(None) };
}

/// 把白色画的 `image`（预乘的 ARGB）染成 `color`。
#[allow(dead_code)]
fn tint(image: &Snapshot, color: Color) -> Snapshot {
    let channel = |c: f32, a: u32| ((c.clamp(0.0, 1.0) * a as f32).round() as u32).min(a);
    let pixels = image
        .pixels
        .iter()
        .map(|&px| {
            let a = px >> 24;
            (a << 24) | channel(color.r, a) << 16 | channel(color.g, a) << 8 | channel(color.b, a)
        })
        .collect();
    Snapshot {
        pixels,
        width: image.width,
        height: image.height,
    }
}

/// 目录菜单里 `name` 这一项的图标；菜单没有画好图标时为 `None`。
#[allow(dead_code)]
fn folder_icon(name: &str, is_dir: bool) -> Option<Snapshot> {
    FOLDER_ICONS.with_borrow(|icons| {
        let icons = icons.as_ref()?;
        if is_dir {
            return Some(tint(&icons.folder, icons.folder_color));
        }
        let (glyph, [dark, light]) = winc_theme::file_kind(name);
        let image = &icons.files.iter().find(|(g, _)| *g == glyph)?.1;
        Some(tint(
            image,
            Color::hex(if icons.dark { dark } else { light }),
        ))
    })
}

/// 状态栏路径中的一段。
pub struct Crumb<'a> {
    /// 这一段显示的名称。
    pub name: Cow<'a, str>,
    /// 这一段对应的目录或文件。
    ///
    /// 只有标题的标签和未命名文件为 `None`，不参与路径点击。
    pub path: Option<&'a Path>,
}

impl AsRef<str> for Crumb<'_> {
    fn as_ref(&self) -> &str {
        &self.name
    }
}

/// 目录菜单中的一项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderEntry {
    /// 一个文件或子目录。
    Item {
        /// 显示名。
        name: String,
        /// 完整路径。
        path: PathBuf,
        /// 是文件还是目录。
        kind: EntryKind,
        /// 是否为当前文件，或当前文件的某一级上层目录。
        checked: bool,
    },
    /// 目录与文件之间的分隔线。
    Separator,
    /// 灰色的说明文字：空目录、读取失败，或项数过多未全部列出。
    Note(String),
}

/// 后台为目录菜单读好的目录及其菜单项，等界面线程取走。
pub(in crate::app) type Listed = std::sync::Arc<std::sync::Mutex<Vec<(PathBuf, Vec<FolderEntry>)>>>;

/// 返回目录 `dir` 在目录菜单中的菜单项。
///
/// 隐藏规则和排序与文件树相同，目录与文件之间加一条分隔线。读取失败、空目录，
/// 以及项数超过 [`FOLDER_MENU_MAX`] 时，以 [`FolderEntry::Note`] 说明。`current` 为当前文件的路径，
/// 用于标记打勾的项。
pub fn folder_entries(dir: &Path, current: &Path) -> Vec<FolderEntry> {
    let children = match list_dir(dir) {
        Ok(children) => children,
        Err(e) => {
            let note = t!("workspace-breadcrumb-read-failed", error = e.to_string());
            return vec![FolderEntry::Note(note)];
        }
    };
    if children.is_empty() {
        return vec![FolderEntry::Note(
            t!("workspace-breadcrumb-empty").to_owned(),
        )];
    }

    let shown = &children[..children.len().min(FOLDER_MENU_MAX)];
    let mut entries = Vec::with_capacity(shown.len() + 3);
    for (i, child) in shown.iter().enumerate() {
        if i > 0 && child.kind == EntryKind::File && shown[i - 1].kind == EntryKind::Dir {
            entries.push(FolderEntry::Separator);
        }
        entries.push(FolderEntry::Item {
            name: child.name.clone(),
            path: child.path.clone(),
            kind: child.kind,
            checked: current.starts_with(&child.path),
        });
    }
    if children.len() > shown.len() {
        entries.push(FolderEntry::Separator);
        let rest = children.len() - shown.len();
        entries.push(FolderEntry::Note(t!(
            "workspace-breadcrumb-more",
            count = rest
        )));
    }
    entries
}

impl App {
    /// 返回状态栏路径所对应的文件。差异标签优先使用右侧文件，其次使用左侧文件，插件页面使用它
    /// 所示的文件。
    ///
    /// 插件页面的文件在已打开的目录之外，并且插件设置了标题时返回 `None`，状态栏显示标题。
    fn crumb_path(&self) -> Option<&Path> {
        let doc = self.editor.active()?;
        let diff = doc.diff.as_deref();
        (doc.path.as_deref())
            .or_else(|| diff?.new.path.as_deref().or(diff?.old.path.as_deref()))
            .or_else(|| {
                let file = self.plugin_page_file(doc.id)?;
                // 插件没有设置标题时，标签标题是文件名。
                let titled = doc.name() != winc_editor::display_name(file);
                (!titled || self.editor.folder_of(file).is_some()).then_some(file)
            })
    }

    /// 返回当前文件在状态栏上显示的路径段；没有活动文档时返回空列表。
    ///
    /// 工作区内从所属文件夹开始，工作区外的本机路径从主目录（`~`）或文件系统根开始。
    /// 未命名的文件只有名字一段。
    pub(crate) fn crumbs(&self) -> Vec<Crumb<'_>> {
        let Some(doc) = self.editor.active() else {
            return Vec::new();
        };
        let Some(path) = self.crumb_path() else {
            return vec![Crumb {
                name: doc.name(),
                path: None,
            }];
        };

        // 远端虚拟路径可能落在本机的根目录下，不得把虚拟前缀当成本机目录展示。
        let remote = winc_backend::is_remote(path);
        let folder = self
            .editor
            .folder_of(path)
            .filter(|root| !remote || winc_backend::is_remote(root));
        if folder.is_none() && (remote || !path.is_absolute()) {
            return vec![Crumb {
                name: Cow::Owned(winc_editor::display_path(path, None)),
                path: Some(path),
            }];
        }
        let home = if folder.is_none() {
            crate::app::workspace::picker::home_dir()
        } else {
            None
        };
        let start = folder.or(home.as_deref());

        // 直接借用原路径的各级前缀。显示名可能经过替换，不能用它拼接菜单要打开的路径。
        let mut crumbs = Vec::new();
        for at in path.ancestors() {
            let first = Some(at) == start;
            let name = if first && folder.is_none() {
                Cow::Borrowed("~")
            } else if remote && (first || cfg!(windows)) {
                // 首段省去左侧已有的主机标记；Windows 上的虚拟路径各段还需还原转义。
                winc_editor::file_name(at).unwrap_or(Cow::Borrowed("/"))
            } else if first
                && let Some(ws) = &self.editor.workspace
                && at == ws.root.as_path()
            {
                Cow::Borrowed(ws.name.as_str())
            } else {
                at.file_name().unwrap_or(at.as_os_str()).to_string_lossy()
            };
            crumbs.push(Crumb {
                name,
                path: Some(at),
            });
            if first {
                break;
            }
        }
        crumbs.reverse();
        crumbs
    }

    /// 换标签、另存为、加入工作区都可能改变段序号对应的目标。只核对末段路径和段数，
    /// 无需为每个命中区域保存一份路径。
    pub(crate) fn crumb_key(&self, crumbs: &[Crumb<'_>]) -> Option<u64> {
        let mut key = std::hash::DefaultHasher::new();
        self.editor.active()?.id.hash(&mut key);
        crumbs.last()?.path?.as_os_str().hash(&mut key);
        crumbs.len().hash(&mut key);
        Some(key.finish())
    }

    /// 返回配置文件（JSON、YAML、TOML）中光标所在的键路径，显示在状态栏路径之后。
    ///
    /// 不是这三种语言、文件超过 `KEY_PATH_MAX` 字节，或光标不在键内时返回 `None`。结果按（文档、
    /// 版本号、光标位置）缓存，三者都不变时不重新计算；JSON 沿用上一次的扫描记录继续扫描
    /// （`KeyPathScan`）。
    pub(crate) fn key_path(&mut self) -> Option<String> {
        let doc = self.editor.active()?;
        let language = doc.highlighter.language().id;
        if !matches!(language, "json" | "jsonc" | "yaml" | "toml") {
            return None;
        }
        let rope = doc.text().rope()?;
        if rope.len_bytes() > keypath::KEY_PATH_MAX {
            return None;
        }
        let key = (doc.id, doc.revision, doc.selection.head);
        if let Some((cached, path)) = &self.key_path.cache
            && *cached == key
        {
            return path.clone();
        }
        let pos = doc.selection.head;
        let segments = if matches!(language, "json" | "jsonc") {
            let scan = match &mut self.key_path.scan {
                Some((id, scan)) if *id == doc.id => scan,
                slot => &mut slot.insert((doc.id, keypath::KeyPathScan::default())).1,
            };
            scan.json(rope, pos)
        } else {
            keypath::key_path(rope, language, pos)
        };
        let path = keypath::format(&segments);
        let path = (!path.is_empty()).then_some(path);
        self.key_path.cache = Some((key, path.clone()));
        path
    }

    /// 把光标所在的键路径复制到剪贴板（命令面板中的命令）；光标不在键内时给出提示。
    pub(in crate::app) fn copy_key_path(&mut self) {
        match self.key_path() {
            Some(path) => {
                self.set_clipboard(path.clone(), false);
                self.flash(t!("workspace-key-path-copied", path = path));
            }
            None => self.flash(t!("workspace-key-path-none")),
        }
    }

    /// 用白色画好目录菜单要的图标（见 [`FolderIcons`]）；没有渲染器时为 `None`，菜单没有图标。
    #[allow(dead_code)]
    fn folder_icons(&mut self) -> Option<FolderIcons> {
        let (dark, folder_color) = (self.palette.dark, self.palette.folder);
        let renderer = self.frame.renderer.as_mut()?;
        let s = FOLDER_ICON;
        let clip = Rect::new(0.0, 0.0, s, s);
        let white = Color::hex(0xFFFFFF);
        // 目录图标 15 × 12、文件图标 12 × 15，都放在 16 见方的正中。
        let folder = renderer.draw_transparent(s, s, |frame| {
            icons::folder(frame, (0.5, 2.0), false, white, clip);
        });
        let files = icons::FileGlyph::ALL
            .into_iter()
            .map(|glyph| {
                let image = renderer.draw_transparent(s, s, |frame| {
                    icons::file(frame, (2.0, 0.5), glyph, white, clip);
                });
                (glyph, image)
            })
            .collect();
        Some(FolderIcons {
            dark,
            folder_color,
            folder,
            files,
        })
    }

    /// 处理对路径第 `index` 段（从 0 起）的点击：弹出该段的目录菜单。
    ///
    /// 当前文件及其上层目录项打勾；子目录展开时才读内容。系统菜单的打勾项对准被点击的段，窗口中
    /// 画出的菜单附在状态栏上方。在菜单中选中文件时打开它：系统菜单经事件循环回到
    /// [`UserEvent::FolderItem`]，没有系统菜单时（macOS 以外的平台、远端的目录，以及没有窗口的
    /// 测试中）在窗口中画出同样的菜单（`PopupRow::Entry`）。
    pub(in crate::app) fn open_crumb_menu(&mut self, index: usize) {
        let Some(&(rect, _)) = self.hits.crumbs.iter().find(|&&(_, i)| i == index) else {
            return;
        };
        let crumbs = self.crumbs();
        if self.hits.crumb_key.is_none() || self.hits.crumb_key != self.crumb_key(&crumbs) {
            return;
        }
        let Some(crumb) = crumbs.get(index) else {
            return;
        };
        // 点击文件名时打开大纲，点击目录时列出目录内容。
        if index + 1 == crumbs.len() {
            self.ensure_outline_ready();
            self.open_button_menu(
                MenuButton::Crumb(index),
                crate::app::input::context_menu::MenuTarget::FileOutline,
                (rect.x - MENU_TITLE_INSET, rect.y),
            );
            let bar = self.layout.status;
            self.align_popup(rect.x, Some((bar.y, bar.bottom())));
            return;
        }
        let (Some(dir), Some(current)) = (crumb.path, crumbs.last().and_then(|file| file.path))
        else {
            return;
        };
        let current = current.to_path_buf();

        // 远端的目录在后台读取，系统菜单打开期间无法换上内容：在窗口中画出菜单。
        let mut popup = PopupMenu::new(Vec::new(), (rect.x, rect.y), false);
        popup.levels[0] = folder_level(dir);
        popup.current = Some(current);
        self.overlays.context_menu = Some(ContextMenu {
            providers: None,
            target: crate::app::input::context_menu::MenuTarget::Folder,
            log_root: None,
            entries: Vec::new(),
            branches: Vec::new(),
            stashes: Vec::new(),
            tags: Vec::new(),
            paths: Vec::new(),
            popup: Some(popup),
        });
        self.overlays.menu_button = Some(MenuButton::Crumb(index));
        // 菜单附在状态栏上方，不遮挡状态栏；文字与被点击的段左对齐。
        let bar = self.layout.status;
        self.align_popup(rect.x, Some((bar.y, bar.bottom())));
        self.load_folder_levels();
        self.set_hover(Hover::None);
        self.update_cursor_icon();
        self.request_redraw();
    }
}

/// 状态栏键路径的缓存与扫描记录。
#[derive(Default)]
pub struct KeyPath {
    /// 状态栏上键路径的缓存，键为（文档、版本号、光标位置）。
    pub(in crate::app) cache: Option<((DocumentId, u64, usize), Option<String>)>,
    /// 当前文档 JSON 键路径的扫描记录；切换文档后重新扫描。
    pub(in crate::app) scan: Option<(DocumentId, winc_editor::keypath::KeyPathScan)>,
}
