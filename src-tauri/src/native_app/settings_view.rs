use super::{theme, CliplyApp, ViewMessage};
use crate::commands::{diagnostics, settings};
use crate::window_presentation::WindowPresentation;
use cpui::{IconName, Ui};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsTab {
    General,
    Appearance,
    History,
    Shortcuts,
    Sync,
    About,
}

const SETTINGS_TABS: [(SettingsTab, &str, IconName, &str); 6] = [
    (SettingsTab::General, "通用", IconName::Settings, "通用"),
    (SettingsTab::Appearance, "外观", IconName::Palette, "外观"),
    (SettingsTab::History, "历史与隐私", IconName::Shield, "隐私"),
    (
        SettingsTab::Shortcuts,
        "快捷键",
        IconName::Keyboard,
        "快捷键",
    ),
    (SettingsTab::Sync, "同步", IconName::Cloud, "同步"),
    (SettingsTab::About, "关于与更新", IconName::Info, "关于"),
];

impl CliplyApp {
    pub(super) fn close_settings(&mut self, ui: &mut Ui<'_>) {
        self.settings_open = false;
        self.shortcut_capture = false;
        self.sync.clear_passwords();
        ui.close_dialog("settings");
    }

    pub(super) fn settings_dialog(&mut self, ui: &mut Ui<'_>) {
        if !self.settings_open {
            return;
        }
        let width = (ui.window_size().0 - 32.0).min(900.0);
        let height = (ui.window_size().1 - 32.0).min(720.0);
        let compact = width < 680.0;
        ui.dialog("settings")
            .title("Cliply 设置")
            .size(width, height)
            .children(|ui| {
                ui.separator();
                if compact {
                    ui.column()
                        .w_fill()
                        .gap(6)
                        .disabled(self.busy)
                        .children(|ui| {
                            for tabs in SETTINGS_TABS.chunks(3) {
                                ui.row().w_fill().gap(6).children(|ui| {
                                    for &(tab, label, _, short) in tabs {
                                        let button =
                                            ui.button(short).small().w_fill().tooltip(label);
                                        let button = if self.settings_tab == tab {
                                            button.primary()
                                        } else {
                                            button.outline()
                                        };
                                        if button.clicked() {
                                            self.settings_tab = tab;
                                        }
                                    }
                                });
                            }
                        });
                }
                ui.row().fill().gap(16).disabled(self.busy).children(|ui| {
                    let theme = ui.theme();
                    if !compact {
                        ui.column().w(144).h_fill().gap(6).children(|ui| {
                            for (tab, label, icon, _) in SETTINGS_TABS {
                                ui.sidebar_item(&mut self.settings_tab, tab, label)
                                    .icon(icon);
                            }
                            ui.spacer();
                            ui.text(format!("Cliply {}", env!("CARGO_PKG_VERSION")))
                                .text_size(12)
                                .muted();
                        });
                        ui.column().w(1).h_fill().bg(theme.border).children(|_| {});
                    }
                    // 各分类保留自己的滚动位置，避免长页滚动后把短页顶端藏起来。
                    ui.key(self.settings_tab, |ui| {
                        ui.scroll().fill().pr(8).gap(16).children(|ui| {
                            let (title, description) = match self.settings_tab {
                                SettingsTab::General => {
                                    ("通用", "配置应用启动、剪贴板监听及窗口行为。")
                                }
                                SettingsTab::Appearance => {
                                    ("外观", "设置显示模式、主题配色及强调色。")
                                }
                                SettingsTab::History => {
                                    ("历史与隐私", "设置历史记录保存范围、保留期限及隐私选项。")
                                }
                                SettingsTab::Shortcuts => {
                                    ("快捷键", "设置全局快捷键，查看窗口内快捷操作。")
                                }
                                SettingsTab::Sync => ("同步", "配置设备间同步及数据导入、导出。"),
                                SettingsTab::About => {
                                    ("关于与更新", "查看版本信息、检查更新及获取诊断信息。")
                                }
                            };
                            ui.column().w_fill().gap(6).children(|ui| {
                                ui.text(title).text_size(20).font_semibold();
                                ui.text(description).w_fill().muted().text_size(12);
                            });
                            match self.settings_tab {
                                SettingsTab::General => self.general_settings(ui),
                                SettingsTab::Appearance => self.appearance_settings(ui),
                                SettingsTab::History => self.history_settings(ui),
                                SettingsTab::Shortcuts => self.shortcut_settings(ui),
                                SettingsTab::Sync => self.sync_settings(ui),
                                SettingsTab::About => self.about_settings(ui),
                            }
                            #[cfg(feature = "ui-preview")]
                            {
                                let (_, end) =
                                    ui.column().w_fill().h(1).children_with_response(|_| {});
                                if self.preview_scroll_settings {
                                    ui.scroll_into_view(&end);
                                }
                            }
                        });
                    });
                });
                ui.separator();
                if let Some(error) = &self.error {
                    ui.alert(error).danger();
                }
                ui.row()
                    .w_fill()
                    .gap(8)
                    .justify_end()
                    .disabled(self.busy || self.sync.busy)
                    .children(|ui| {
                        ui.text(if compact {
                            if self.settings_tab == SettingsTab::Sync {
                                "同步配置需单独保存"
                            } else {
                                "请保存所做更改"
                            }
                        } else if self.settings_tab == SettingsTab::Sync {
                            "连接与自动同步配置请通过“保存同步配置”保存。"
                        } else {
                            "更改需保存；外观支持即时预览。"
                        })
                        .w_fill()
                        .text_size(12)
                        .muted();
                        if ui.button("取消").outline().clicked() {
                            self.close_settings(ui);
                        }
                        if ui
                            .button(if self.busy {
                                "正在保存…"
                            } else {
                                "保存设置"
                            })
                            .primary()
                            .clicked()
                        {
                            if theme::parse_color(&self.draft.accent_color).is_none() {
                                self.error =
                                    Some("请输入有效的十六进制颜色值，例如 #1B4ED8。".into());
                                return;
                            }
                            self.draft.ignore_apps = self
                                .ignored_apps
                                .lines()
                                .map(str::trim)
                                .filter(|line| !line.is_empty())
                                .map(str::to_owned)
                                .collect();
                            let draft = self.draft.clone();
                            let epoch = self.settings_epoch;
                            self.busy = true;
                            if let Err(error) = self.tasks.submit(move |app| {
                                Ok(ViewMessage::Settings {
                                    epoch,
                                    result: settings::update_cliply_settings(app.clone(), draft)
                                        .map(|_| ()),
                                })
                            }) {
                                self.busy = false;
                                self.error = Some(error);
                            }
                        }
                    });
            });
        if !ui.is_dialog_open("settings") {
            self.close_settings(ui);
        }
    }

    fn general_settings(&mut self, ui: &mut Ui<'_>) {
        section(ui, "剪贴板监听", |ui| {
            toggle_setting(
                ui,
                "暂停监听",
                "暂停保存新增剪贴板内容，已有记录仍可使用。",
                &mut self.draft.pause_monitoring,
            );
        });
        section(ui, "启动设置", |ui| {
            toggle_setting(
                ui,
                "开机启动",
                "登录 Windows 时自动启动 Cliply。",
                &mut self.draft.launch_at_startup,
            );
            ui.separator();
            toggle_setting(
                ui,
                "启动时最小化到托盘",
                "启动后隐藏主窗口，可通过系统托盘或全局快捷键打开。",
                &mut self.draft.start_minimized,
            );
        });
        section(ui, "窗口与粘贴", |ui| {
            toggle_setting(
                ui,
                "打开窗口时聚焦搜索框",
                "打开窗口后自动定位至搜索框。",
                &mut self.draft.focus_search_on_open,
            );
            ui.separator();
            toggle_setting(
                ui,
                "粘贴后隐藏窗口",
                "完成粘贴后隐藏 Cliply 窗口并返回目标应用。",
                &mut self.draft.close_after_paste,
            );
            ui.separator();
            ui.field("默认窗口模式").children(|ui| {
                ui.select(
                    &mut self.draft.default_window_presentation,
                    &[
                        (WindowPresentation::Quick, "快速粘贴"),
                        (WindowPresentation::Manager, "历史管理"),
                    ],
                )
                .w_fill();
            });
        });
    }

    fn appearance_settings(&mut self, ui: &mut Ui<'_>) {
        ui.row().w_fill().gap(8).items_center().children(|ui| {
            ui.text("显示模式").text_size(12).muted();
            for (value, label) in [("light", "浅色"), ("dark", "深色"), ("system", "跟随系统")]
            {
                let button = ui.button(label).small();
                let button = if self.draft.theme == value {
                    button.primary()
                } else {
                    button.outline()
                };
                if button.clicked() {
                    self.draft.theme = value.into();
                }
            }
        });
        super::theme_picker::picker(ui, &mut self.draft);
        section(ui, "强调色", |ui| {
            text_field(ui, "强调色（#RRGGBB）", &mut self.draft.accent_color, false);
            if ui.button("恢复主题默认强调色").outline().clicked() {
                if let Some(preset) = theme::presets()
                    .iter()
                    .find(|preset| preset.name == self.draft.theme_name)
                {
                    self.draft.accent_color = preset.accent().into();
                }
            }
            toggle_setting(
                ui,
                "使用 Windows 强调色",
                "使用 Windows 当前设置的强调色。",
                &mut self.draft.auto_theme.enabled,
            );
            if self.draft.auto_theme.enabled {
                choice(
                    ui,
                    "颜色强度",
                    &mut self.draft.auto_theme.intensity,
                    &[("soft", "柔和"), ("normal", "标准"), ("vivid", "鲜明")],
                );
                choice(
                    ui,
                    "应用范围",
                    &mut self.draft.auto_theme.apply_scope,
                    &[("accent-only", "仅强调色"), ("full-theme", "完整主题")],
                );
            }
        });
        if ui.button("恢复默认外观").outline().clicked() {
            let defaults = crate::models::settings::CliplySettings::default();
            self.draft.theme = defaults.theme;
            self.draft.theme_name = defaults.theme_name;
            self.draft.accent_color = defaults.accent_color;
            self.draft.auto_theme = defaults.auto_theme;
        }
        section(ui, "配色预览", |ui| {
            ui.text("界面配色示例").font_semibold();
            ui.text("预览当前配色下的正文、辅助文字及控件样式。")
                .muted();
            ui.row().w_fill().gap(8).children(|ui| {
                ui.badge("已固定").icon(IconName::Pin);
                ui.spacer();
                let theme = ui.theme();
                ui.column()
                    .px(12)
                    .py(8)
                    .rounded(8)
                    .bg(theme.accent)
                    .children(|ui| {
                        ui.text("强调色预览").text_color(theme.accent_foreground);
                    });
            });
        });
    }

    fn history_settings(&mut self, ui: &mut Ui<'_>) {
        section(ui, "内容保存", |ui| {
            ui.switch(&mut self.draft.save_images, "保存图片");
            toggle_setting(
                ui,
                "复制图片时附加文件路径",
                "附加图片文件路径，以支持终端等应用的文件粘贴。",
                &mut self.draft.image_paste_file_fallback,
            );
            ui.switch(&mut self.draft.save_html, "保存 HTML 富文本");
            ui.switch(&mut self.draft.ignore_duplicate, "忽略重复内容");
        });
        section(ui, "存储与清理", |ui| {
            ui.field("历史记录数量上限").children(|ui| {
                ui.number_input(&mut self.draft.max_history_items, 50..=10_000);
            });
            ui.field("历史记录保留天数").children(|ui| {
                ui.number_input(&mut self.draft.auto_delete_days, 1..=365);
            });
            if ui
                .button("清空未固定记录")
                .icon(IconName::Trash)
                .outline()
                .clicked()
            {
                self.clear_history = true;
            }
        });
        section(ui, "隐私", |ui| {
            toggle_setting(
                ui,
                "保存敏感内容",
                "允许保存被识别为可能包含敏感信息的内容。",
                &mut self.draft.save_sensitive,
            );
            ui.field("忽略的应用（每行一个应用名称）").children(|ui| {
                ui.text_input(&mut self.ignored_apps).multiline(4);
            });
        });
    }

    fn shortcut_settings(&mut self, ui: &mut Ui<'_>) {
        let previous = self.draft.global_shortcut.clone();
        if self.shortcut_capture {
            if let Some(shortcut) = ui.input().shortcuts.first().copied() {
                let value = shortcut.to_string().replace("Cmd+", "Win+");
                match crate::shortcuts::validate_shortcut(&value) {
                    Ok(()) => {
                        self.draft.global_shortcut = value;
                        self.shortcut_capture = false;
                        self.check_shortcut_draft();
                    }
                    Err(error) => self.shortcut_feedback = Some((false, error.to_string())),
                }
            }
        }
        text_field(
            ui,
            "打开 Cliply 的全局快捷键",
            &mut self.draft.global_shortcut,
            false,
        );
        if self.draft.global_shortcut != previous {
            self.shortcut_feedback = None;
        }
        ui.row().w_fill().gap(8).children(|ui| {
            if ui
                .button(if self.shortcut_capture {
                    "取消录制"
                } else {
                    "录制快捷键"
                })
                .outline()
                .clicked()
            {
                self.shortcut_capture = !self.shortcut_capture;
                self.shortcut_feedback = None;
            }
            if ui.button("检查快捷键可用性").outline().clicked() {
                self.check_shortcut_draft();
            }
        });
        if self.shortcut_capture {
            ui.text("请按下组合键，例如 Ctrl + Shift + V。").muted();
        }
        if let Some((ok, message)) = &self.shortcut_feedback {
            let alert = ui.alert(message);
            if !ok {
                alert.danger();
            }
        }
        section(ui, "窗口内快捷键", |ui| {
            for (keys, label) in [
                ("Ctrl+K", "搜索"),
                ("↑ / ↓", "选择记录"),
                ("Enter", "粘贴"),
                ("Shift+Enter", "粘贴为纯文本"),
                ("Space", "选中焦点所在记录"),
                ("Ctrl+C", "复制"),
                ("Ctrl+P", "固定或取消固定"),
                ("Delete", "删除"),
                ("Esc", "关闭弹层或隐藏窗口"),
            ] {
                ui.row().w_fill().gap(16).children(|ui| {
                    ui.text(keys).mono().w(140);
                    ui.text(label);
                });
            }
        });
    }

    fn check_shortcut_draft(&mut self) {
        let value = self.draft.global_shortcut.clone();
        let current = self.settings.global_shortcut.clone();
        let epoch = self.settings_epoch;
        if let Err(error) = self.tasks.submit(move |app| {
            let result =
                settings::check_global_shortcut(app.clone(), value.clone(), Some(current))?;
            Ok(ViewMessage::ShortcutChecked {
                epoch,
                value,
                result: Box::new(result),
            })
        }) {
            self.shortcut_feedback = Some((false, error));
        }
    }

    pub(super) fn load_diagnostics(&mut self) {
        if self.diagnostics_loading {
            return;
        }
        self.diagnostics_loading = true;
        if let Err(error) = self.tasks.submit(|app| {
            Ok(ViewMessage::DiagnosticsLoaded(diagnostics::get_debug_info(
                app.clone(),
            )))
        }) {
            self.diagnostics_loading = false;
            self.error = Some(error);
        }
    }

    fn about_settings(&mut self, ui: &mut Ui<'_>) {
        ui.heading(format!("Cliply {}", env!("CARGO_PKG_VERSION")));
        self.update_settings(ui);
        ui.separator();
        if ui
            .button("刷新诊断信息")
            .outline()
            .disabled(self.diagnostics_loading)
            .clicked()
        {
            self.load_diagnostics();
        }
        if let Some(info) = &self.diagnostic_info {
            section(ui, "运行状态与本地数据", |ui| {
                for (label, field) in [
                    ("历史记录", "historyCount"),
                    ("数据库大小（字节）", "databaseSizeBytes"),
                    ("上次同步", "lastSyncedAt"),
                    ("同步状态", "lastSyncStatus"),
                    ("数据目录", "dataDir"),
                    ("日志目录", "logDir"),
                    ("数据库文件", "databasePath"),
                    ("同步错误", "lastSyncError"),
                    ("最近错误", "recentError"),
                ] {
                    if let Some(value) = info.get(field).filter(|value| !value.is_null()) {
                        let text = value
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| value.to_string());
                        ui.text(format!("{label}  {text}")).selectable().w_fill();
                    }
                }
            });
        }
        ui.text(format!("数据目录  {}", self.app.data_dir().display()))
            .selectable()
            .w_fill();
        action_row(ui, |ui| {
            if ui.button("打开日志目录").outline().clicked() {
                if let Err(error) = self.tasks.submit(|app| {
                    diagnostics::open_log_directory(app.clone())?;
                    Ok(ViewMessage::Done("日志目录已打开".into()))
                }) {
                    self.error = Some(error);
                }
            }
            if ui.button("复制诊断信息").outline().clicked() {
                if let Err(error) = self.tasks.submit(|app| {
                    diagnostics::get_debug_info(app.clone()).map(ViewMessage::Diagnostics)
                }) {
                    self.error = Some(error);
                }
            }
            if ui.button("项目主页").ghost().clicked() {
                if let Err(error) = self.tasks.submit(|app| {
                    crate::commands::update::open_cliply_github_page(app.clone())?;
                    Ok(ViewMessage::Done("项目主页已打开".into()))
                }) {
                    self.error = Some(error);
                }
            }
        });
    }
}

pub(super) fn text_field(ui: &mut Ui<'_>, label: &str, value: &mut String, password: bool) {
    ui.field(label).children(|ui| {
        let input = ui.text_input(value);
        if password {
            input.password();
        }
    });
}

pub(super) fn choice(ui: &mut Ui<'_>, label: &str, value: &mut String, options: &[(&str, &str)]) {
    let choices: Vec<_> = options
        .iter()
        .map(|(value, label)| ((*value).to_owned(), *label))
        .collect();
    ui.field(label).children(|ui| {
        ui.select(value, &choices).w_fill();
    });
}

pub(super) fn section(ui: &mut Ui<'_>, title: &str, body: impl FnOnce(&mut Ui<'_>)) {
    let theme = ui.theme();
    ui.column()
        .w_fill()
        .p(14)
        .gap(12)
        .bg(theme.surface.alpha(0.90))
        .border(1, theme.border)
        .rounded(8)
        .children(|ui| {
            ui.text(title).font_semibold();
            body(ui);
        });
}

pub(super) fn action_row(ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>)) {
    if ui.available_width() < 360.0 {
        ui.column().w_fill().gap(8).children(body);
    } else {
        ui.row().w_fill().gap(8).children(body);
    }
}

fn toggle_setting(ui: &mut Ui<'_>, label: &str, description: &str, value: &mut bool) {
    ui.column().w_fill().gap(6).children(|ui| {
        ui.switch(value, label);
        ui.text(description).w_fill().muted().text_size(12);
    });
}
