use super::{
    settings_view::{action_row, choice, section},
    CliplyApp, ViewMessage,
};
use crate::commands::update;
use crate::models::update::{
    LaunchModernUpdateInstallerRequest, ModernUpdateDownloadProgress, ModernUpdateDownloadRequest,
};
use cpui::Ui;
use serde_json::Value;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct UpdateInfo {
    version: String,
    notes: String,
    name: String,
    url: String,
    sha256: String,
    signature: String,
}

#[derive(Default)]
pub(super) struct UpdateView {
    pub info: Option<UpdateInfo>,
    pub path: Option<String>,
    pub busy: bool,
    pub checked: bool,
    pub progress: Option<ModernUpdateDownloadProgress>,
    pub error: Option<String>,
    pub auto_started: bool,
}

pub(super) fn parse_manifest(manifest: Value, current: &str) -> Result<Option<UpdateInfo>, String> {
    let installer = manifest
        .get("modernInstaller")
        .or_else(|| manifest.get("modern_installer"))
        .or_else(|| manifest.get("installer"))
        .unwrap_or(&Value::Null);
    let version = installer
        .get("version")
        .or_else(|| manifest.get("version"))
        .and_then(Value::as_str)
        .ok_or("更新清单中缺少版本号")?
        .trim()
        .trim_start_matches(['v', 'V']);
    let latest = semver::Version::parse(version).map_err(|_| "更新版本号格式无效")?;
    let current = semver::Version::parse(current).map_err(|_| "当前版本号格式无效")?;
    if latest <= current {
        return Ok(None);
    }
    let field = |name| {
        installer
            .get(name)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("更新清单缺少 {name}，请前往官方发布页"))
    };
    let url = field("url")?.to_owned();
    let parsed_url = url::Url::parse(&url).map_err(|_| "更新下载地址无效")?;
    if parsed_url.scheme() != "https" {
        return Err("更新下载必须使用 HTTPS".into());
    }
    let sha256 = field("sha256")?.to_ascii_lowercase();
    if sha256.len() != 64 || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("更新校验和格式无效".into());
    }
    let signature = field("signature")?.to_owned();
    let name = installer
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_else(|| parsed_url.path().rsplit('/').next().unwrap_or(""))
        .to_owned();
    if !name.to_ascii_lowercase().ends_with("-modern-installer.exe") || name.contains(['/', '\\']) {
        return Err("更新清单中的安装程序类型不受支持".into());
    }
    let notes = installer
        .get("notes")
        .or_else(|| manifest.get("notes"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    Ok(Some(UpdateInfo {
        version: version.to_owned(),
        notes,
        name,
        url,
        sha256,
        signature,
    }))
}

pub(super) fn auto_check_due(
    settings: &crate::models::settings::CliplyUpdateSettings,
    now: OffsetDateTime,
) -> bool {
    if !settings.auto_check || settings.check_interval == "manual" {
        return false;
    }
    let seconds = if settings.check_interval == "weekly" {
        7 * 86400
    } else {
        86400
    };
    settings
        .last_checked_at
        .as_deref()
        .and_then(|value| OffsetDateTime::parse(value, &Rfc3339).ok())
        .is_none_or(|last| (now - last).whole_seconds() >= seconds)
}

impl CliplyApp {
    pub(super) fn check_update(&mut self, automatic: bool) {
        if self.update.busy {
            return;
        }
        self.update.busy = true;
        self.update.checked = false;
        self.update.progress = None;
        self.update.error = None;
        if let Err(error) = self.tasks.submit(move |app| {
            let result = update::fetch_cliply_update_manifest(app.clone())
                .and_then(|value| parse_manifest(value, env!("CARGO_PKG_VERSION")));
            Ok(ViewMessage::UpdateChecked { automatic, result })
        }) {
            self.update.busy = false;
            self.update.error = Some(error);
        }
    }

    pub(super) fn accept_update(
        &mut self,
        ui: &mut Ui<'_>,
        automatic: bool,
        result: Result<Option<UpdateInfo>, String>,
    ) {
        self.update.busy = false;
        match result {
            Ok(info) => {
                self.update.checked = true;
                if self.update.info != info {
                    self.update.path = None;
                    self.update.progress = None;
                }
                self.update.info = info;
                if let Some(info) = &self.update.info {
                    if !automatic
                        || self.settings.update.ignored_version.as_ref() != Some(&info.version)
                    {
                        ui.toast(format!(
                            "检测到新版本 {}，可在“关于与更新”中下载安装",
                            info.version
                        ));
                    }
                } else if !automatic {
                    ui.toast("当前版本已是最新版本");
                }
                let timestamp = OffsetDateTime::now_utc()
                    .format(&Rfc3339)
                    .expect("当前时间可格式化");
                self.settings.update.last_checked_at = Some(timestamp.clone());
                self.draft.update.last_checked_at = Some(timestamp.clone());
                self.persist_update_preferences(Some(timestamp), None);
            }
            Err(error) => {
                self.update.checked = false;
                self.update.info = None;
                self.update.path = None;
                self.update.progress = None;
                self.update.error = Some(error);
            }
        }
    }

    fn persist_update_preferences(&mut self, checked: Option<String>, ignored: Option<String>) {
        if let Err(error) = self.tasks.submit(move |app| {
            crate::services::settings_service::update_check_preferences(app, checked, ignored)
                .map_err(|error| error.to_string())?;
            Ok(ViewMessage::PreferencesSaved)
        }) {
            self.error = Some(error);
        }
    }

    pub(super) fn update_settings(&mut self, ui: &mut Ui<'_>) {
        section(ui, "版本更新", |ui| {
            choice(
                ui,
                "更新通道",
                &mut self.draft.update.channel,
                &[("beta", "测试版"), ("stable", "稳定版")],
            );
            ui.checkbox(&mut self.draft.update.auto_check, "自动检查更新");
            choice(
                ui,
                "检查频率",
                &mut self.draft.update.check_interval,
                &[("daily", "每天"), ("weekly", "每周"), ("manual", "手动")],
            );
            if let Some(error) = &self.update.error {
                ui.alert(error).danger();
            }
            ui.column()
                .w_fill()
                .disabled(self.update.busy)
                .children(|ui| {
                    action_row(ui, |ui| {
                        if ui.button("检查更新").outline().clicked() {
                            self.check_update(false);
                        }
                        if ui.button("版本发布页").ghost().clicked() {
                            if let Err(error) = self.tasks.submit(|app| {
                                update::open_cliply_release_page(app.clone())?;
                                Ok(ViewMessage::Done("版本发布页已打开".into()))
                            }) {
                                self.error = Some(error);
                            }
                        }
                    })
                });
            if self.update.busy {
                if let Some(progress) = &self.update.progress {
                    let total = progress.total_bytes.filter(|total| *total > 0);
                    ui.text(match total {
                        Some(total) => format!(
                            "正在下载：{:.0}%",
                            100.0 * progress.downloaded_bytes as f64 / total as f64
                        ),
                        None => format!("正在下载：{} KB", progress.downloaded_bytes / 1024),
                    })
                    .muted();
                } else {
                    ui.text("正在处理更新…").muted();
                }
            }
            if let Some(info) = self.update.info.clone() {
                ui.text(format!("新版本 {}", info.version)).text_size(15);
                if !info.notes.is_empty() {
                    ui.text(&info.notes).w_fill().selectable();
                }
                ui.column()
                    .w_fill()
                    .disabled(self.update.busy)
                    .children(|ui| {
                        action_row(ui, |ui| {
                            if let Some(path) = self.update.path.clone() {
                                if ui.button("安装更新并重启").primary().clicked() {
                                    self.update.busy = true;
                                    let version = info.version.clone();
                                    if let Err(error) = self.tasks.submit(move |app| {
                                        let result = update::get_current_install_dir(app.clone())
                                            .and_then(|install_dir| {
                                                update::launch_modern_update_installer(
                                                    app.clone(),
                                                    LaunchModernUpdateInstallerRequest {
                                                        installer_path: path,
                                                        install_dir,
                                                        source_version: env!("CARGO_PKG_VERSION")
                                                            .into(),
                                                        target_version: version.clone(),
                                                    },
                                                )
                                            });
                                        if result.is_err() {
                                            update::log_update_install_failed(
                                                app.clone(),
                                                version,
                                            )?;
                                        }
                                        Ok(ViewMessage::UpdateLaunched(result))
                                    }) {
                                        self.update.busy = false;
                                        self.update.error = Some(error);
                                    }
                                }
                            } else if ui.button("下载并校验").primary().clicked() {
                                self.update.busy = true;
                                self.update.error = None;
                                self.update.progress = Some(ModernUpdateDownloadProgress {
                                    downloaded_bytes: 0,
                                    total_bytes: None,
                                });
                                let request = ModernUpdateDownloadRequest {
                                    url: info.url.clone(),
                                    sha256: info.sha256.clone(),
                                    signature: info.signature.clone(),
                                    file_name: info.name.clone(),
                                };
                                if let Err(error) = self.tasks.submit(move |app| {
                                    Ok(ViewMessage::UpdateDownloaded(
                                        update::download_modern_update_installer(
                                            app.clone(),
                                            request,
                                        ),
                                    ))
                                }) {
                                    self.update.busy = false;
                                    self.update.error = Some(error);
                                }
                            }
                            if ui.button("忽略此版本").ghost().clicked() {
                                self.settings.update.ignored_version = Some(info.version.clone());
                                self.draft.update.ignored_version = Some(info.version.clone());
                                self.persist_update_preferences(None, Some(info.version));
                                ui.toast("已关闭此版本的自动更新提醒");
                            }
                        })
                    });
            } else if self.update.checked {
                ui.text("当前版本已是最新版本").muted();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn manifest() -> Value {
        serde_json::json!({"version":"v1.0.0", "modernInstaller":{"url":"https://github.com/Earl9/cliply/releases/download/v1.0.0/Cliply-modern-installer.exe","sha256":"ab".repeat(32),"signature":"signed"}})
    }
    #[test]
    fn rejects_unsigned_and_wrong_installer() {
        let mut value = manifest();
        value["modernInstaller"]["signature"] = Value::String(" ".into());
        assert!(parse_manifest(value, "0.4.1-beta.14").is_err());
        let mut value = manifest();
        value["modernInstaller"]["name"] = Value::String("setup.exe".into());
        assert!(parse_manifest(value, "0.4.1-beta.14").is_err());
    }
    #[test]
    fn uses_installer_version_and_semver_order() {
        let mut value = manifest();
        value["modernInstaller"]["version"] = Value::String("0.4.1-beta.9".into());
        assert!(parse_manifest(value.clone(), "0.4.1-beta.14")
            .unwrap()
            .is_none());
        value["modernInstaller"]["version"] = Value::String("0.4.1".into());
        assert!(parse_manifest(value, "0.4.1-beta.14").unwrap().is_some());
    }
    #[test]
    fn automatic_checks_honor_disabled_and_weekly_preferences() {
        let mut settings = crate::models::settings::CliplyUpdateSettings {
            check_interval: "weekly".into(),
            last_checked_at: Some("2026-12-01T00:00:00Z".into()),
            ..Default::default()
        };
        assert!(!auto_check_due(
            &settings,
            OffsetDateTime::parse("2026-12-05T00:00:00Z", &Rfc3339).unwrap()
        ));
        assert!(auto_check_due(
            &settings,
            OffsetDateTime::parse("2026-12-09T00:00:00Z", &Rfc3339).unwrap()
        ));
        settings.auto_check = false;
        assert!(!auto_check_due(
            &settings,
            OffsetDateTime::parse("2027-01-01T00:00:00Z", &Rfc3339).unwrap()
        ));
    }
}
