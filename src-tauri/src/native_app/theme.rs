use crate::models::settings::CliplySettings;
use cpui::{Color, Theme};
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize)]
pub struct Preset {
    pub name: String,
    pub label: String,
    light: Palette,
    dark: Palette,
}

impl Preset {
    pub fn accent(&self) -> &str {
        &self.light.primary
    }

    /// 预览复用选择方案后的默认强调色，不叠加当前自定义色或 Windows 自动配色。
    pub fn preview(&self, dark: bool) -> Theme {
        let settings = CliplySettings {
            accent_color: self.accent().to_owned(),
            ..Default::default()
        };
        resolve(
            if dark { &self.dark } else { &self.light },
            dark,
            &settings,
            None,
        )
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Palette {
    window_bg: String,
    card_bg: String,
    muted_bg: String,
    text: String,
    text_secondary: String,
    border: String,
    border_strong: String,
    primary: String,
    primary_text: String,
}

pub fn presets() -> &'static [Preset] {
    static PRESETS: OnceLock<Vec<Preset>> = OnceLock::new();
    PRESETS.get_or_init(|| {
        serde_json::from_str(include_str!("themes.json")).expect("内置主题格式有效")
    })
}

pub fn parse_color(value: &str) -> Option<Color> {
    let value = value.trim().strip_prefix('#')?;
    let value = match value.len() {
        3 => value
            .chars()
            .flat_map(|character| [character, character])
            .collect::<String>(),
        6 => value.to_owned(),
        _ => return None,
    };
    u32::from_str_radix(&value, 16).ok().map(Color::hex)
}

pub fn themes(settings: &CliplySettings, system_accent: Option<&str>) -> (Theme, Theme) {
    let preset = presets()
        .iter()
        .find(|preset| preset.name == settings.theme_name)
        .unwrap_or(&presets()[0]);
    (
        resolve(&preset.light, false, settings, system_accent),
        resolve(&preset.dark, true, settings, system_accent),
    )
}

fn resolve(
    palette: &Palette,
    dark: bool,
    settings: &CliplySettings,
    system_accent: Option<&str>,
) -> Theme {
    let color = |value: &str| parse_color(value).expect("内置主题颜色有效");
    let base = if dark { Theme::dark() } else { Theme::light() };
    let mut theme = Theme {
        background: color(&palette.window_bg),
        foreground: color(&palette.text),
        surface: color(&palette.card_bg),
        muted: color(&palette.muted_bg),
        muted_foreground: color(&palette.text_secondary),
        border: color(&palette.border),
        border_strong: color(&palette.border_strong),
        ..base.with_font_size(13).with_radius(8)
    }
    .with_accent(color(&palette.primary));
    theme.accent_foreground = color(&palette.primary_text);
    let mut accent = parse_color(&settings.accent_color);
    if settings.auto_theme.enabled {
        accent = system_accent
            .and_then(parse_color)
            .or(Some(Color::hex(0x1b4ed8)));
        accent = accent.map(|accent| match settings.auto_theme.intensity.as_str() {
            "soft" => accent.mix(Color::hex(0xffffff), 0.18),
            "vivid" => accent.mix(Color::hex(0x000000), 0.04),
            _ => accent,
        });
    }
    if let Some(accent) = accent {
        theme = theme.with_accent(accent);
        if settings.auto_theme.enabled && settings.auto_theme.apply_scope == "full-theme" {
            theme.background = accent.mix(
                Color::hex(if dark { 0x0a0a0c } else { 0xfafafa }),
                if dark { 0.95 } else { 0.96 },
            );
            theme.surface = accent.mix(
                Color::hex(if dark { 0x131318 } else { 0xffffff }),
                if dark { 0.94 } else { 1.0 },
            );
            theme.muted = accent.mix(
                Color::hex(if dark { 0x1a1a20 } else { 0xf4f4f5 }),
                if dark { 0.92 } else { 0.95 },
            );
            theme.border = accent.mix(
                Color::hex(if dark { 0x2a2a32 } else { 0xe4e4e7 }),
                if dark { 0.88 } else { 0.90 },
            );
        }
    }
    theme
}

/// 窗口材质使用 Alpha，文本和主操作仍保持不透明。
pub fn glass(mut theme: Theme) -> Theme {
    let dark = theme.is_dark();
    // 统一底色只保留轻微背景透射，控制高对比桌面对正文和空白区域的影响。
    theme.background = theme.background.alpha(if dark { 0.92 } else { 0.90 });
    // CPUI 菜单和弹层共用 surface；保持不透明，避免底层内容穿字。
    // 标题栏、列表和预览按各自用途显式添加透明度。
    theme.surface = theme.surface.alpha(1.0);
    theme.muted = theme.muted.alpha(0.94);
    theme.border = theme.border.alpha(0.62);
    theme.border_strong = theme.border_strong.alpha(0.78);
    theme
}
