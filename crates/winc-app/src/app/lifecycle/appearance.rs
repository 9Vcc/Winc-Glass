//! 外观：界面缩放、字体、字号和主题。

use super::*;

/// 窗口的外观主题列表与背景图状态。
pub(crate) struct AppearanceState {
    /// 配置中的主题选择；`Auto` 时跟随系统外观。
    pub theme_choice: ThemeChoice,
    /// 同一进程内各窗口共享的主题列表。
    pub(crate) themes: Arc<Themes>,
    /// 最近一次在本窗口修改主题文件后重新读取目录的时刻。
    pub(crate) themes_edited_at: Option<Instant>,
    /// 窗口背景图的状态。
    pub(crate) wallpaper: super::wallpaper::WallpaperState,
}

/// 独立设置窗口在 100% 缩放下的最小尺寸（逻辑像素）。
pub(super) fn settings_window_min(zoom: f32) -> (f64, f64) {
    let zoom = f64::from(zoom);
    ((660.0 * zoom).round(), (480.0 * zoom).round())
}

/// 返回按窗口不透明度和模糊设置调整后的配色。
///
/// 窗口不透明度为 100% 或配置了背景图片时原样返回基础配色；其余情况窗框和卡片按不透明度
/// 和是否模糊减薄（见 [`Palette::with_window_opacity`]）。
pub(super) fn window_palette(config: &Config, base: Arc<Palette>) -> Arc<Palette> {
    let opacity = config.ui_window_opacity.unwrap_or(Config::WINDOW_OPACITY);
    if opacity >= 100 || config.has_background_image() {
        return base;
    }
    let blurred = config.ui_window_blur != Some(false);
    Arc::new(base.with_window_opacity(f32::from(opacity) / 100.0, blurred))
}

impl App {
    /// 返回界面缩放倍数（配置中的 `ui.zoom` 除以 100，未设置时为 1）。
    pub(crate) fn zoom(&self) -> f32 {
        f32::from(self.config.ui_zoom.unwrap_or(100)) / 100.0
    }

    /// 把界面缩放倍数交给渲染器和红绿灯；新窗口建好时与缩放改变时调用。
    pub(in crate::app) fn sync_zoom(&mut self) {
        let zoom = self.zoom();
        if let Some(renderer) = &mut self.frame.renderer {
            renderer.set_zoom(zoom);
        }
        self.measure_fonts();
        self.ime.last_area = None;
    }

    /// 按配置应用界面缩放：整个窗口按新的倍数绘制，窗口的物理尺寸不变。
    ///
    /// 布局按新的逻辑尺寸重新计算，红绿灯随顶栏的高度重新摆放；编辑区首行不变，滚动位置只限制
    /// 回有效范围。
    pub(in crate::app) fn apply_zoom(&mut self) {
        self.sync_zoom();
        if self.is_settings_window()
            && let Some(window) = &self.window.handle
        {
            let (min_w, min_h) = settings_window_min(self.zoom());
            window.set_min_inner_size(Some(winit::dpi::LogicalSize::new(min_w, min_h)));
        }
        self.place_traffic_lights();
        self.relayout();
        self.clamp_scroll();
        self.request_redraw();
    }

    /// 按当前字号与渲染缩放比例重新测量字体度量；字号、字体或缩放比例变化后调用。
    pub(in crate::app) fn measure_fonts(&mut self) {
        let scale = self
            .frame
            .renderer
            .as_ref()
            .map_or(1.0, |renderer| renderer.scale());
        self.metrics = TextMetrics::of(&self.frame.fonts, &self.fonts, scale);
        self.editor.set_advance(self.metrics.advance);
        self.code_appearance_changed();
    }

    /// 按配置应用新的字号（逻辑像素）。
    ///
    /// 行高、可见行数和行号栏宽度随之变化；滚动位置限制回有效范围，并滚动到光标可见。终端的
    /// 行列数在下一次排版后随之变化。
    pub(in crate::app) fn apply_font_sizes(&mut self) {
        self.fonts = ViewFonts::of(&self.config);
        self.measure_fonts();

        self.clamp_scroll();
        self.ensure_caret_visible();
        self.request_redraw();
    }

    /// 应用主题选择：`Auto` 交由系统决定，`Dark`、`Light` 固定为指定外观。
    pub(in crate::app) fn apply_theme(&mut self, choice: ThemeChoice) {
        self.appearance.theme_choice = choice;
        let current = if self.palette.dark {
            Theme::Dark
        } else {
            Theme::Light
        };
        let theme = forced_theme(&choice).or_else(|| self.system_theme());
        // Windows 上窗口和编辑器共用同一次注册表查询的结果。
        if let Some(window) = &self.window.handle {
            window.set_theme(theme);
        }
        self.set_theme(theme.unwrap_or(current));
    }

    /// 注册表中的系统外观，读取失败时为深色。不依赖窗口，建窗口之前也能取得。
    pub(in crate::app) fn system_theme(&self) -> Option<Theme> {
        Some(crate::windows::system_theme().unwrap_or(Theme::Dark))
    }

    /// 系统的外观变成了 `theme`：没有固定主题且深浅不同时跟随。
    pub(crate) fn system_theme_changed(&mut self, theme: Theme) {
        if self.palette.dark != (theme == Theme::Dark)
            && forced_theme(&self.appearance.theme_choice).is_none()
        {
            // 窗口的系统外观（标题栏、系统菜单、输入法窗口）一并切换。
            if let Some(window) = &self.window.handle {
                window.set_theme(Some(theme));
            }
            self.set_theme(theme);
        }
    }

    /// 深色（`dark`）或浅色外观时用的主题在列表中的位置。
    pub(crate) fn theme_slot(&self, dark: bool) -> usize {
        configured_theme_slot(&self.config, &self.appearance.themes, dark)
    }

    /// 深色（`dark`）或浅色外观时用的主题。
    pub(crate) fn theme_palette(&self, dark: bool) -> Arc<Palette> {
        let base = Arc::clone(&self.appearance.themes.list(dark)[self.theme_slot(dark)].palette);
        window_palette(&self.config, base)
    }

    /// 窗口不透明度（百分比，`ui.windowOpacity`，默认 100）。
    pub(crate) fn window_opacity_percent(&self) -> u8 {
        self.config
            .ui_window_opacity
            .unwrap_or(Config::WINDOW_OPACITY)
    }

    /// 窗口模糊的偏好（`ui.windowBlur`，默认开）；窗口是否真的模糊还取决于是否半透明、
    /// 是否配置了背景图片等（见 [`App::sync_acrylic`]）。
    pub(crate) fn window_blur_preference(&self) -> bool {
        self.config.ui_window_blur != Some(false)
    }

    /// 半透明窗口的模糊能否开启：窗口当前能以逐像素透明呈现（见 [`App::wants_translucent`]），
    /// 且没有背景图片。
    pub(crate) fn window_blur_available(&self) -> bool {
        self.wants_translucent()
    }

    /// 窗口模糊此刻是否开启。
    pub(crate) fn window_blur_on(&self) -> bool {
        self.window.translucent
            && self.window_blur_preference()
            && !self.config.has_background_image()
    }

    /// 按当前主题、窗口不透明度和模糊设置重新计算配色并应用到窗口。
    pub(in crate::app) fn refresh_window_palette(&mut self) {
        let palette = self.theme_palette(self.palette.dark);
        self.set_theme_palette(palette);
    }

    /// 终端内容区使用的配色：按 `terminal.theme` 跟随窗口主题，或固定使用已选的浅色/深色主题。
    pub(crate) fn terminal_palette(&self) -> Arc<Palette> {
        match self.config.terminal_theme {
            Some(ThemeChoice::Light) => self.theme_palette(false),
            Some(ThemeChoice::Dark) => self.theme_palette(true),
            Some(ThemeChoice::Auto) | None => Arc::clone(&self.palette),
        }
    }

    /// 切到 `theme` 对应的主题，终端跟着换配色。
    pub(in crate::app) fn set_theme(&mut self, theme: Theme) {
        let palette = self.theme_palette(theme == Theme::Dark);
        self.set_theme_palette(palette);
    }

    fn set_theme_palette(&mut self, palette: Arc<Palette>) {
        self.palette = palette;
        self.terminal_theme_changed();
        self.code_appearance_changed();

        if let Some(mut renderer) = self.frame.renderer.take() {
            renderer.set_background(self.palette.frame_bg);
            self.sync_transparency(&mut renderer);
            self.frame.renderer = Some(renderer);
        }
        self.sync_acrylic();

        self.request_redraw();
    }

    /// 替换共享主题列表，清除指向旧列表的界面状态并更新当前配色。
    pub(crate) fn reload_themes(&mut self, themes: Arc<Themes>) {
        self.apply_plugin_themes(themes);
    }

    pub(in crate::app) fn replace_themes(&mut self, themes: Arc<Themes>) {
        use crate::app::input::context_menu::MenuTarget;

        self.appearance.themes = themes;
        if matches!(self.settings.hover, Some(SettingsPart::NamedTheme(..))) {
            self.settings.hover = None;
        }
        if self.settings.open {
            let (_, max) = self.settings_scroll_area();
            self.settings.scroll = self.settings.scroll.min(max);
        }
        self.settings.cache = None;
        self.settings.scroll_base = None;
        if self.overlays.context_menu.as_ref().is_some_and(|menu| {
            matches!(
                menu.target,
                MenuTarget::NamedTheme(_) | MenuTarget::ThemeFile(..)
            )
        }) {
            self.dismiss_popup();
            self.overlays.context_menu = None;
            self.overlays.menu_button = None;
        }
        let palette = self.theme_palette(self.palette.dark);
        if self.palette != palette {
            self.set_theme_palette(palette);
        } else {
            self.request_redraw();
        }
    }

    /// 按配置重新加载字体并刷新度量。
    ///
    /// # Errors
    ///
    /// 渲染层无法使用配置的字体时，返回面向用户的错误说明。
    pub(in crate::app) fn apply_fonts(&mut self) -> Result<(), String> {
        let fonts = font_set(&self.config);
        let unusable = || winc_i18n::t!("workspace-font-unusable").to_owned();
        match &mut self.frame.renderer {
            #[cfg(test)]
            Some(renderer) if startup::is_cached_test_font(&self.frame.fonts) => {
                // 测试共用的默认字体需要换成独立实例。
                self.frame.fonts = FontSystem::new(&fonts).map_err(|_| unusable())?;
                renderer.set_font_system(self.frame.fonts.clone());
            }
            // 有渲染器时就地换字体，共用这份字体的窗口一同更新。
            Some(renderer) => renderer.set_fonts(&fonts).map_err(|_| unusable())?,
            None => self.frame.fonts = new_font_system(&fonts).map_err(|_| unusable())?,
        }
        // 预览的排版和测量结果按旧字体算出，全部重排。
        self.preview.markdown.layout = None;
        self.preview.markdown.memo = Default::default();
        self.preview.markdown.toc_titles = None;
        for preview in self.parked_previews_mut() {
            preview.forget_title_widths();
        }

        self.apply_font_sizes();
        Ok(())
    }
}

/// 创建字体系统并在 Windows 上同步系统的 `ClearType` 抗锯齿设置。
pub(crate) fn new_font_system(set: &FontSet) -> Result<FontSystem, cpui_render::Error> {
    Ok(font_system_from_preload(cpui_render::FontPreload::new(
        set,
    )?))
}

/// 由后台预加载的字体创建字体系统，并在 Windows 上同步系统的 `ClearType` 抗锯齿设置。
pub(crate) fn font_system_from_preload(preload: cpui_render::FontPreload) -> FontSystem {
    let fonts = FontSystem::from_preload(preload);
    fonts.set_desktop_settings(crate::windows::desktop_text_settings());
    fonts
}

/// 按 Windows 字体平滑设置构造渲染层的桌面文字抗锯齿参数。
pub(crate) fn windows_desktop_text_settings(
    smoothing: bool,
    cleartype: bool,
    bgr: bool,
) -> cpui_render::DesktopTextSettings {
    use cpui_render::{DesktopAntialias, DesktopTextSettings, SubpixelOrder};
    let antialias = if !smoothing {
        DesktopAntialias::None
    } else if cleartype {
        DesktopAntialias::Subpixel(if bgr {
            SubpixelOrder::Bgr
        } else {
            SubpixelOrder::Rgb
        })
    } else {
        DesktopAntialias::Grayscale
    };
    DesktopTextSettings {
        antialias: Some(antialias),
        hinting: Some(true),
    }
}

/// 返回配置中的编辑区字体、界面字体和终端字体的列表；未配置时为空。
///
/// 未配置时渲染层使用内置的系统字体路径表。按名字查询 CoreText 一次约 4–7 ms，
/// 路径表只需几次 `stat`，因此未配置时不调用 CoreText。终端字体与编辑区字体相同时同样为
/// 空，不重复加载。
pub(in crate::app) fn font_specs(config: &Config) -> [Vec<FontSpec>; 3] {
    let terminal = configured_fonts(&config.terminal_font);
    let editor = configured_fonts(&config.editor_font);
    let terminal = if terminal == editor {
        Vec::new()
    } else {
        terminal
    };
    [editor, configured_fonts(&config.ui_font), terminal]
}

/// 返回界面文字的字重（`ui.fontWeight`），未配置时为 400。
pub(in crate::app) fn ui_font_weight(config: &Config) -> u16 {
    config.ui_font_weight.unwrap_or(Config::FONT_WEIGHT)
}

/// 返回编辑区等宽文字的字重（`editor.fontWeight`），未配置时为 400。
pub(in crate::app) fn editor_font_weight(config: &Config) -> u16 {
    config.editor_font_weight.unwrap_or(Config::FONT_WEIGHT)
}

/// 返回终端文字的字重（`terminal.fontWeight`）；未设置时同编辑区字重，因为终端默认使用
/// 编辑区的字体。
pub(in crate::app) fn terminal_font_weight(config: &Config) -> u16 {
    config
        .terminal_font_weight
        .unwrap_or_else(|| editor_font_weight(config))
}

/// 返回界面与编辑区文字的字重；终端的字重在终端的字体组中（见 [`font_set`]）。
pub(in crate::app) fn font_weights(config: &Config) -> cpui_render::FontWeights {
    let mut weights = cpui_render::FontWeights::default();
    weights.ui = FontWeight(ui_font_weight(config));
    weights.mono = FontWeight(editor_font_weight(config));
    weights
}

/// 返回渲染层要加载的全部字体：界面与编辑区的字体和字重、汉字字形的语言，以及终端与
/// Markdown 正文的字体组（[`TERMINAL_FONT`]、[`PROSE_FONT`]）。
pub(crate) fn font_set(config: &Config) -> FontSet {
    let [mut mono, ui, terminal] = font_specs(config);
    // `WINC_FONT` 指定的字体文件排在编辑区字体的最前面，便于临时试用其他字体。
    if let Some(path) = std::env::var_os("WINC_FONT") {
        mono.insert(0, FontSpec::Path(path.into()));
    }
    mono.extend(preferred_mono());
    let mut fonts = FontSet::default();
    (fonts.mono, fonts.ui) = (mono, ui);
    fonts.weights = font_weights(config);
    // 测试不按界面语言选字体：Linux 上带语言查询的等宽字体可能是所装的中文字体，度量随机器
    // 变化。测试的界面语言默认是中文，不设语言时各平台都用拉丁等宽字体，结果可以复现。
    fonts.cjk_language = (!cfg!(test))
        .then(crate::cjk_language)
        .flatten()
        .map(str::to_owned);
    let mono_features = configured_font_features(&config.editor_font_features);
    fonts.features.mono = mono_features.clone();
    // 终端未单独配置字体时字体组为空，使用编辑区的字体。
    let mut terminal =
        FontStack::monospaced(terminal).weight(FontWeight(terminal_font_weight(config)));
    let terminal_features = match &config.terminal_font_features {
        Some(_) => configured_font_features(&config.terminal_font_features),
        None => mono_features,
    };
    if !terminal_features.is_empty() {
        terminal = terminal.features(terminal_features);
    }
    let terminal = fonts.add(terminal);
    let prose = fonts.add(FontStack::proportional(configured_fonts(
        &config.markdown_font,
    )));
    debug_assert_eq!((terminal, prose), (TERMINAL_FONT, PROSE_FONT));
    fonts
}

/// 返回排在编辑区字体之后、系统等宽字体之前的首选等宽字体；Windows 上不使用额外字体。
fn preferred_mono() -> Vec<FontSpec> {
    Vec::new()
}

/// 把配置中以逗号分隔的字体名或字体文件路径转成 `FontSpec` 的列表，按书写顺序。
///
/// 未配置或只有空白时返回空列表，使用渲染层的默认字体。
pub(in crate::app) fn configured_fonts(configured: &Option<String>) -> Vec<FontSpec> {
    let requests = resolve_font_list(configured.as_deref());
    let spec = |request| match request {
        winc_config::FontRequest::Name(name) => FontSpec::Name(name),
        winc_config::FontRequest::Path(path) => FontSpec::Path(path),
    };
    requests.into_iter().map(spec).collect()
}

/// 把配置中的 OpenType 字体特性字符串转为渲染层的 [`cpui_render::FontFeature`] 列表。
fn configured_font_features(configured: &Option<String>) -> Vec<cpui_render::FontFeature> {
    winc_config::parse_font_features(configured.as_deref())
        .into_iter()
        .map(|(tag, value)| cpui_render::FontFeature::new(tag, value))
        .collect()
}

/// 配置的字体列表中第一个不可用的字体，及其写法和原因；都可用或未配置时返回 `None`。
pub(in crate::app) fn unusable_font(
    configured: &Option<String>,
) -> Option<(FontSpec, String, FontError)> {
    configured_fonts(configured).into_iter().find_map(|spec| {
        let error = spec.check().err()?;
        let name = match &spec {
            FontSpec::Name(name) => name.clone(),
            FontSpec::Path(path) => path.display().to_string(),
            // 配置里的字体只有名字和路径两种写法。
            _ => return None,
        };
        Some((spec, name, error))
    })
}

/// 返回启动时固定给窗口的主题。
///
/// 配置中的设置优先，其次读取环境变量 `WINC_THEME=dark|light`；都没有时返回 `None`，由系统
/// 决定（界面跟随系统外观，见 [`App::system_theme_changed`]）。
pub(in crate::app) fn forced_theme(choice: &ThemeChoice) -> Option<Theme> {
    match choice {
        ThemeChoice::Dark => Some(Theme::Dark),
        ThemeChoice::Light => Some(Theme::Light),
        ThemeChoice::Auto => match std::env::var("WINC_THEME").as_deref() {
            Ok("dark") => Some(Theme::Dark),
            Ok("light") => Some(Theme::Light),
            _ => None,
        },
    }
}

/// 返回配置中指定的主题在对应外观列表中的位置。
pub(super) fn configured_theme_slot(config: &Config, themes: &Themes, dark: bool) -> usize {
    let id = if dark {
        &config.dark_theme
    } else {
        &config.light_theme
    };
    themes.index(dark, id.as_deref())
}

#[cfg(test)]
mod tests {
    use super::windows_desktop_text_settings;
    use cpui_render::{DesktopAntialias, SubpixelOrder};

    #[test]
    fn windows_font_smoothing_maps_to_cleartype_grayscale_or_none() {
        assert_eq!(
            windows_desktop_text_settings(false, true, false).antialias,
            Some(DesktopAntialias::None)
        );
        assert_eq!(
            windows_desktop_text_settings(true, false, false).antialias,
            Some(DesktopAntialias::Grayscale)
        );
        assert_eq!(
            windows_desktop_text_settings(true, true, false).antialias,
            Some(DesktopAntialias::Subpixel(SubpixelOrder::Rgb))
        );
        assert_eq!(
            windows_desktop_text_settings(true, true, true).antialias,
            Some(DesktopAntialias::Subpixel(SubpixelOrder::Bgr))
        );
    }
}
