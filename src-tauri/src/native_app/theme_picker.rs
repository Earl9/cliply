use super::theme::{self, Preset};
use crate::models::settings::CliplySettings;
use cpui::{Font, IconName, Key, Rect, Sizing, Ui};

const RECOMMENDED: usize = 6;

/// 预览卡片只更新设置草稿，关闭或取消设置时仍可恢复原配色。
pub(super) fn picker(ui: &mut Ui<'_>, draft: &mut CliplySettings) {
    let dark = ui.theme().is_dark();
    let presets = theme::presets();
    ui.column().w_fill().gap(10).children(|ui| {
        ui.row().w_fill().gap(8).children(|ui| {
            ui.text("主题配色").font_semibold();
            ui.spacer();
            ui.text(if dark { "深色预览" } else { "浅色预览" })
                .text_size(12)
                .muted();
        });
        cards(ui, &presets[..RECOMMENDED.min(presets.len())], draft, dark);
        if presets.len() > RECOMMENDED {
            let other_selected = presets[RECOMMENDED..]
                .iter()
                .any(|preset| preset.name == draft.theme_name);
            ui.collapsible(format!("其他配色方案（{}）", presets.len() - RECOMMENDED))
                .default_open(other_selected)
                .children(|ui| cards(ui, &presets[RECOMMENDED..], draft, dark));
        }
        if let Some(preset) = presets
            .iter()
            .find(|preset| preset.name == draft.theme_name)
        {
            ui.text(format!("当前配色方案：{}", preset.label))
                .text_size(12)
                .muted();
        }
        if draft.auto_theme.enabled {
            ui.text("已启用 Windows 强调色，当前强调色与系统设置保持一致。")
                .w_fill()
                .text_size(12)
                .muted();
        }
    });
}

fn cards(ui: &mut Ui<'_>, presets: &[Preset], draft: &mut CliplySettings, dark: bool) {
    // 每张卡保留足够空间显示中文标签，窄设置页自然降为两列或一列。
    let columns = (((ui.available_width() + 8.0) / 164.0).floor() as u32).clamp(1, 3);
    ui.grid_cols(columns).gap(8).children(|ui| {
        for preset in presets {
            ui.key(&preset.name, |ui| {
                let selected = draft.theme_name == preset.name;
                let palette = preset.preview(dark);
                let response = ui
                    .canvas(Sizing::FILL, 96)
                    .keys(&[Key::Space, Key::Enter])
                    .rounded(8)
                    .aria_role(cpui::accesskit::Role::Button)
                    .aria_label(format!(
                        "{}，{}配色",
                        preset.label,
                        if dark { "深色" } else { "浅色" }
                    ))
                    .aria_value(if selected { "已选择" } else { "未选择" })
                    .paint(|p| {
                        let (width, height) = p.size();
                        let current = *p.theme();
                        let border = if selected {
                            current.accent
                        } else if p.response().hovered() {
                            current.border_strong
                        } else {
                            current.border
                        };
                        let inset = if selected { 2.0 } else { 1.0 };
                        p.rounded(Rect::new(0.0, 0.0, width, height), 8.0, border);
                        p.rounded(
                            Rect::new(inset, inset, width - inset * 2.0, height - inset * 2.0),
                            7.0,
                            palette.background,
                        );
                        p.rounded(
                            Rect::new(10.0, 10.0, width - 20.0, 46.0),
                            5.0,
                            palette.border,
                        );
                        p.rounded(
                            Rect::new(11.0, 11.0, width - 22.0, 44.0),
                            4.0,
                            palette.surface,
                        );
                        p.text(Font::ui(12.0), (18.0, 16.0), "Aa 文字", palette.foreground);
                        p.rounded(
                            Rect::new(18.0, 38.0, (width - 88.0).max(20.0), 4.0),
                            2.0,
                            palette.muted_foreground.alpha(0.55),
                        );
                        p.rounded(
                            Rect::new(width - 52.0, 22.0, 32.0, 22.0),
                            4.0,
                            palette.accent,
                        );
                        p.text(
                            Font::ui(12.0),
                            (width - 44.0, 25.0),
                            "Aa",
                            palette.accent_foreground,
                        );
                        p.text(
                            Font::ui(12.0),
                            (10.0, 69.0),
                            &preset.label,
                            palette.foreground,
                        );
                        if selected {
                            p.icon(
                                IconName::Check,
                                Rect::new(width - 26.0, 68.0, 16.0, 16.0),
                                current.accent,
                            );
                        }
                    });
                if response.clicked()
                    || ui.key_pressed_on(&response, Key::Enter)
                    || ui.key_pressed_on(&response, Key::Space)
                {
                    draft.theme_name = preset.name.clone();
                    draft.accent_color = preset.accent().to_owned();
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui::{App, Context, Offscreen, Theme};

    struct Preview(CliplySettings);

    impl App for Preview {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.column().fill().children(|ui| picker(ui, &mut self.0));
        }
    }

    #[test]
    fn theme_card_click_and_keyboard_update_only_the_draft() {
        let saved = CliplySettings::default();
        let mut preview = Preview(saved.clone());
        let mut context = Context::new(Theme::light());
        let mut target = Offscreen::new(560.0, 500.0, 1.0).unwrap();
        for _ in 0..3 {
            context.frame(&mut target, &mut preview);
        }
        // 三列中的第二张卡：点击样例区域也应选中整个主题。
        context.input.pointer = Some((280.0, 62.0));
        context.input.pressed = true;
        context.input.down = true;
        context.frame(&mut target, &mut preview);
        context.input.down = false;
        context.input.released = true;
        context.frame(&mut target, &mut preview);
        let expected = &theme::presets()[1];
        assert_eq!(preview.0.theme_name, expected.name);
        assert_eq!(preview.0.accent_color, expected.accent());
        assert_ne!(saved.theme_name, preview.0.theme_name);
        // 焦点保留在第二张卡，Enter 应走同一选择行为。
        preview.0.theme_name = saved.theme_name;
        context.input.push_key(Key::Enter);
        context.frame(&mut target, &mut preview);
        assert_eq!(preview.0.theme_name, expected.name);
    }
}
