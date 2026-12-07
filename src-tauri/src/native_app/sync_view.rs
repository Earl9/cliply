use super::{
    settings_view::{action_row, choice, section, text_field},
    CliplyApp, ViewMessage,
};
use crate::commands::sync;
use crate::services::{
    remote_sync_service::RemoteSyncStatus, sync_package_service::SyncPackageStatus,
    sync_storage_provider::SyncProviderConfig,
};
use cpui::{FileDialog, Ui};

#[derive(Clone, Copy)]
pub(super) enum SyncCompletion {
    Refresh,
    ConfigSaved,
    PasswordCleared,
}

#[derive(Default)]
pub(super) struct SyncView {
    pub status: Option<RemoteSyncStatus>,
    pub package: Option<SyncPackageStatus>,
    provider: String,
    local: String,
    webdav: (String, String, String, String),
    ftp: (String, u16, String, String, bool, String),
    password: String,
    enabled: bool,
    interval: u32,
    pub loading: bool,
    pub refresh_pending: bool,
    pub reset_pending: bool,
    pub busy: bool,
    abandon: bool,
    forget: bool,
    pub error: Option<String>,
}

impl SyncView {
    pub fn clear_passwords(&mut self) {
        self.webdav.2.clear();
        self.ftp.3.clear();
        self.password.clear();
    }

    pub fn complete(&mut self, completion: SyncCompletion) -> bool {
        match completion {
            SyncCompletion::Refresh => false,
            SyncCompletion::ConfigSaved => {
                self.clear_passwords();
                true
            }
            SyncCompletion::PasswordCleared => {
                self.password.clear();
                self.enabled = false;
                false
            }
        }
    }

    pub fn accept(&mut self, status: RemoteSyncStatus, reset: bool) {
        if reset {
            // 仅从已保存配置重建草稿，未保存的协议和密码不能跨设置会话残留。
            self.local.clear();
            self.webdav = Default::default();
            self.ftp = Default::default();
            self.password.clear();
            self.error = None;
            self.provider = match status.provider {
                SyncProviderConfig::Disabled => "disabled",
                SyncProviderConfig::LocalFolder { .. } => "local-folder",
                SyncProviderConfig::Webdav { .. } => "webdav",
                SyncProviderConfig::Ftp { .. } => "ftp",
                _ => "disabled",
            }
            .into();
            for config in [
                &status.saved_provider_configs.local_folder,
                &status.saved_provider_configs.webdav,
                &status.saved_provider_configs.ftp,
            ]
            .into_iter()
            .flatten()
            .chain(std::iter::once(&status.provider))
            {
                match config {
                    SyncProviderConfig::LocalFolder { path } => self.local = path.clone(),
                    SyncProviderConfig::Webdav {
                        url,
                        username,
                        remote_path,
                        ..
                    } => {
                        self.webdav = (
                            url.clone(),
                            username.clone(),
                            String::new(),
                            remote_path.clone(),
                        )
                    }
                    SyncProviderConfig::Ftp {
                        host,
                        port,
                        username,
                        secure,
                        remote_path,
                        ..
                    } => {
                        self.ftp = (
                            host.clone(),
                            *port,
                            username.clone(),
                            String::new(),
                            *secure,
                            remote_path.clone(),
                        )
                    }
                    _ => {}
                }
            }
            if self.ftp.1 == 0 {
                self.ftp.1 = 21;
            }
            self.enabled = status.auto_sync_enabled;
            self.interval = status.auto_sync_interval_minutes as u32;
        }
        self.status = Some(status);
    }

    fn config(&self) -> SyncProviderConfig {
        match self.provider.as_str() {
            "local-folder" => SyncProviderConfig::LocalFolder {
                path: self.local.clone(),
            },
            "webdav" => SyncProviderConfig::Webdav {
                url: self.webdav.0.clone(),
                username: self.webdav.1.clone(),
                password: self.webdav.2.clone(),
                remote_path: self.webdav.3.clone(),
            },
            "ftp" => SyncProviderConfig::Ftp {
                host: self.ftp.0.clone(),
                port: self.ftp.1,
                username: self.ftp.2.clone(),
                password: self.ftp.3.clone(),
                secure: self.ftp.4,
                remote_path: self.ftp.5.clone(),
            },
            _ => SyncProviderConfig::Disabled,
        }
    }
}

impl CliplyApp {
    pub(super) fn refresh_sync(&mut self, reset: bool) {
        if self.sync.loading {
            self.sync.refresh_pending = true;
            self.sync.reset_pending |= reset;
            return;
        }
        self.sync.loading = true;
        let epoch = self.settings_epoch;
        if let Err(error) = self.tasks.submit(move |app| {
            let result = sync::get_remote_sync_status(app.clone()).and_then(|status| {
                sync::get_sync_package_status(app.clone()).map(|package| (status, package))
            });
            Ok(ViewMessage::SyncStatus {
                epoch,
                reset,
                result: Box::new(result),
            })
        }) {
            self.sync.loading = false;
            self.sync.error = Some(error);
        }
    }

    fn sync_task(
        &mut self,
        completion: SyncCompletion,
        task: impl FnOnce(&crate::runtime::AppContext) -> Result<String, String> + Send + 'static,
    ) {
        if self.sync.busy {
            return;
        }
        self.sync.busy = true;
        self.sync.error = None;
        let epoch = self.settings_epoch;
        if let Err(error) = self.tasks.submit(move |app| {
            Ok(ViewMessage::SyncDone {
                epoch,
                completion,
                result: task(app),
            })
        }) {
            self.sync.busy = false;
            self.sync.error = Some(error);
        }
    }

    pub(super) fn sync_settings(&mut self, ui: &mut Ui<'_>) {
        if let Some(error) = &self.sync.error {
            ui.alert(error).danger();
        }
        if let Some(status) = &self.sync.status {
            section(ui, "同步状态", |ui| {
                ui.text(format!(
                    "待同步：{} 条记录 · {} 项删除 · {} 项变更 · {} 张图片",
                    status.pending_item_count,
                    status.pending_tombstone_count,
                    status.pending_event_count,
                    status.pending_blob_count
                ))
                .w_fill()
                .muted();
                ui.text(format!(
                    "上次同步：{}",
                    status.last_synced_at.as_deref().unwrap_or("尚未同步")
                ))
                .w_fill()
                .muted();
                ui.text(format!(
                    "同步清单：{} · 快照：{} · 状态：{}",
                    if status.manifest_exists {
                        "已检测"
                    } else {
                        "未检测"
                    },
                    status.snapshot_count,
                    status.last_status.as_deref().unwrap_or("尚未同步")
                ))
                .w_fill()
                .muted();
                if status.full_export_required {
                    ui.alert("下次同步将创建完整数据快照，本地历史记录将保留。");
                }
                if let Some(abandoned) = &status.last_queue_abandoned_at {
                    ui.text(format!("上次清除待同步队列：{abandoned}"))
                        .w_fill()
                        .muted();
                }
                if let Some(error) = &status.last_error {
                    ui.alert(error).danger();
                }
            });
        } else {
            ui.text(if self.sync.loading {
                "正在读取同步配置…"
            } else {
                "尚未加载同步配置"
            })
            .muted();
            if !self.sync.loading && ui.button("重试").clicked() {
                self.refresh_sync(true);
            }
            return;
        }
        ui.column()
            .w_fill()
            .gap(16)
            .disabled(self.sync.busy || self.sync.loading)
            .children(|ui| {
                section(ui, "连接与自动同步", |ui| {
                    choice(
                        ui,
                        "同步存储方式",
                        &mut self.sync.provider,
                        &[
                            ("disabled", "关闭"),
                            ("local-folder", "本地文件夹"),
                            ("webdav", "WebDAV"),
                            ("ftp", "FTP / FTPS"),
                        ],
                    );
                    match self.sync.provider.as_str() {
                        "local-folder" => {
                            text_field(ui, "同步目录", &mut self.sync.local, false);
                            if ui.button("选择文件夹").outline().clicked() {
                                ui.show_file_dialog(
                                    "sync-folder",
                                    FileDialog::open_folder().title("选择同步目录"),
                                );
                            }
                        }
                        "webdav" => {
                            text_field(ui, "WebDAV 地址", &mut self.sync.webdav.0, false);
                            text_field(ui, "用户名", &mut self.sync.webdav.1, false);
                            text_field(
                                ui,
                                "连接密码（连接信息未变时可留空）",
                                &mut self.sync.webdav.2,
                                true,
                            );
                            text_field(ui, "远程目录", &mut self.sync.webdav.3, false);
                        }
                        "ftp" => {
                            text_field(ui, "服务器地址", &mut self.sync.ftp.0, false);
                            ui.field("端口").children(|ui| {
                                ui.number_input(&mut self.sync.ftp.1, 1..=65535);
                            });
                            text_field(ui, "用户名", &mut self.sync.ftp.2, false);
                            text_field(
                                ui,
                                "连接密码（连接信息未变时可留空）",
                                &mut self.sync.ftp.3,
                                true,
                            );
                            ui.checkbox(&mut self.sync.ftp.4, "使用 FTPS 加密连接");
                            text_field(ui, "远程目录", &mut self.sync.ftp.5, false);
                        }
                        _ => {}
                    }
                    text_field(ui, "同步包加密密码", &mut self.sync.password, true);
                    if self
                        .sync
                        .status
                        .as_ref()
                        .is_some_and(|status| status.sync_password_saved)
                    {
                        ui.text("已保存同步密码；执行“立即同步”时可留空。")
                            .w_fill()
                            .text_size(12)
                            .muted();
                    }
                    ui.checkbox(&mut self.sync.enabled, "自动同步");
                    ui.field("同步间隔（分钟）").children(|ui| {
                        ui.number_input(&mut self.sync.interval, 1..=1440);
                    });
                    action_row(ui, |ui| {
                        if ui.button("保存同步配置").primary().clicked() {
                            let config = self.sync.config();
                            let enabled = self.sync.enabled;
                            let interval = self.sync.interval;
                            let password = optional_password(&self.sync.password);
                            self.sync_task(SyncCompletion::ConfigSaved, move |app| {
                                sync::set_remote_sync_provider(app.clone(), config)?;
                                sync::update_auto_sync_config(
                                    app.clone(),
                                    enabled,
                                    interval as u64,
                                    password,
                                )?;
                                Ok("同步配置已保存".into())
                            });
                        }
                        if ui.button("立即同步").outline().clicked() {
                            let password = optional_password(&self.sync.password);
                            self.sync_task(SyncCompletion::Refresh, move |app| {
                                let result = sync::sync_with_remote_now(app.clone(), password)?;
                                Ok(format!(
                                    "同步完成：导出 {} 条，导入 {} 条，更新 {} 条，删除 {} 条，冲突 {} 条",
                                    result.exported_count,
                                    result.imported_count,
                                    result.updated_count,
                                    result.deleted_count,
                                    result.conflicted_count
                                ))
                            });
                        }
                    });
                });
                section(ui, "图片同步", |ui| {
                    choice(
                        ui,
                        "同步内容",
                        &mut self.draft.image_sync.mode,
                        &[
                            ("metadata-only", "仅图片记录"),
                            ("compressed", "压缩图片"),
                            ("original", "原图"),
                            ("original-with-preview", "原图及预览图"),
                        ],
                    );
                    ui.field("最大边长（像素）").children(|ui| {
                        ui.number_input(&mut self.draft.image_sync.max_dimension, 256..=8192);
                    });
                    ui.field("压缩质量").children(|ui| {
                        ui.number_input(&mut self.draft.image_sync.quality, 40..=95);
                    });
                    ui.field("单张图片大小上限（MB）").children(|ui| {
                        ui.number_input(&mut self.draft.image_sync.max_image_size_mb, 1..=512);
                    });
                    ui.checkbox(&mut self.draft.image_sync.strip_metadata, "移除图片元数据");
                    ui.text(match self.draft.image_sync.mode.as_str() {
                        "metadata-only" => "仅同步图片记录，不上传图片文件。",
                        "compressed" => "上传压缩后的图片预览。",
                        "original" => "上传原始图片文件。",
                        _ => "同时上传原始图片和压缩预览图。",
                    })
                    .muted();
                    ui.text("图片同步选项请通过底部“保存设置”保存。")
                        .w_fill()
                        .text_size(12)
                        .muted();
                });
                section(ui, "加密同步包", |ui| {
                    if let Some(package) = &self.sync.package {
                        ui.text(format!(
                            "上次导出：{}",
                            package.last_exported_at.as_deref().unwrap_or("尚未导出")
                        ))
                        .muted();
                        ui.text(format!(
                            "上次导入：{}",
                            package.last_imported_at.as_deref().unwrap_or("尚未导入")
                        ))
                        .muted();
                    }
                    action_row(ui, |ui| {
                        if ui.button("导出同步包").outline().clicked() {
                            ui.show_file_dialog(
                                "sync-export",
                                FileDialog::save_file()
                                    .title("导出加密同步包")
                                    .file_name("cliply.cliply-sync")
                                    .filter("同步包", &["cliply-sync", "json"]),
                            );
                        }
                        if ui.button("导入同步包").outline().clicked() {
                            ui.show_file_dialog(
                                "sync-import",
                                FileDialog::open_file()
                                    .title("导入加密同步包")
                                    .filter("同步包", &["cliply-sync", "json"]),
                            );
                        }
                    });
                    action_row(ui, |ui| {
                        if ui.button("导出到同步目录").ghost().clicked() {
                            let password = self.sync.password.clone();
                            self.sync_task(SyncCompletion::Refresh, move |app| {
                                sync::export_to_remote_sync_folder(app.clone(), password)?;
                                Ok("同步包已导出".into())
                            });
                        }
                        if ui.button("从同步目录导入").ghost().clicked() {
                            let password = self.sync.password.clone();
                            self.sync_task(SyncCompletion::Refresh, move |app| {
                                let result =
                                    sync::import_from_remote_sync_folder(app.clone(), password)?;
                                Ok(format!(
                                    "导入完成：新增 {} 条，更新 {} 条",
                                    result.imported_count, result.updated_count
                                ))
                            });
                        }
                    });
                });
                section(ui, "同步维护", |ui| {
                    ui.text("维护操作需确认后执行，不会删除本地历史记录。")
                        .w_fill()
                        .text_size(12)
                        .muted();
                    action_row(ui, |ui| {
                        if ui.button("清除同步密码").ghost().clicked() {
                            self.sync.forget = true;
                            ui.open_dialog("sync-forget");
                        }
                        if ui.button("清除待同步队列").ghost().clicked() {
                            self.sync.abandon = true;
                            ui.open_dialog("sync-abandon");
                        }
                    });
                });
            });
    }

    pub(super) fn sync_dialogs(&mut self, ui: &mut Ui<'_>) {
        if let Some(paths) = ui.file_dialog_result("sync-folder") {
            if let Some(path) = paths.first() {
                self.sync.local = path.to_string_lossy().into_owned();
            }
        }
        for (key, exporting) in [("sync-export", true), ("sync-import", false)] {
            if let Some(path) = ui
                .file_dialog_result(key)
                .and_then(|paths| paths.first())
                .cloned()
            {
                let path = path.to_string_lossy().into_owned();
                let password = self.sync.password.clone();
                self.sync_task(SyncCompletion::Refresh, move |app| {
                    if exporting {
                        sync::export_sync_package(app.clone(), path, password)?;
                        Ok("同步包已导出".into())
                    } else {
                        let result = sync::import_sync_package(app.clone(), path, password)?;
                        Ok(format!(
                            "导入完成：新增 {} 条，更新 {} 条，冲突 {} 条",
                            result.imported_count, result.updated_count, result.conflicted_count
                        ))
                    }
                });
            }
        }
        if self.sync.forget
            && ui
                .alert_dialog(
                    "sync-forget",
                    "确认清除已保存的同步密码？自动同步将同时关闭。",
                )
                .confirm("清除密码")
                .danger()
                .confirmed()
        {
            self.sync_task(SyncCompletion::PasswordCleared, |app| {
                sync::clear_auto_sync_password(app.clone())?;
                Ok("同步密码已清除".into())
            });
        }
        if self.sync.abandon
            && ui
                .alert_dialog(
                    "sync-abandon",
                    "确认清除待同步队列？此操作无法撤销，下次同步将执行完整导出。",
                )
                .confirm("清除队列")
                .danger()
                .confirmed()
        {
            self.sync_task(SyncCompletion::Refresh, |app| {
                sync::abandon_sync_queue(app.clone())?;
                Ok("待同步队列已清除".into())
            });
        }
        if !ui.is_dialog_open("sync-forget") {
            self.sync.forget = false;
        }
        if !ui.is_dialog_open("sync-abandon") {
            self.sync.abandon = false;
        }
    }
}

fn optional_password(value: &str) -> Option<String> {
    (!value.trim().is_empty()).then(|| value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_app::preview_data::state;
    use crate::window_presentation::WindowPresentation;

    #[test]
    fn reopening_sync_discards_cancelled_provider_drafts_and_passwords() {
        let mut view = state(WindowPresentation::Quick).sync;
        let saved = view.status.clone().unwrap();
        view.local = "未保存目录".into();
        view.webdav = (
            "https://example.invalid".into(),
            "用户".into(),
            "草稿密码".into(),
            "目录".into(),
        );
        view.ftp = (
            "example.invalid".into(),
            2121,
            "用户".into(),
            "草稿密码".into(),
            true,
            "目录".into(),
        );
        view.password = "未保存的同步包密码".into();
        view.accept(saved, true);
        assert!(view.local.is_empty(), "取消的目录不能在下次打开时恢复");
        assert_eq!(view.webdav, Default::default());
        assert_eq!(
            view.ftp,
            (
                String::new(),
                21,
                String::new(),
                String::new(),
                false,
                String::new()
            )
        );
        assert!(view.password.is_empty(), "重开设置后不保留密码输入");
    }

    #[test]
    fn status_refresh_preserves_unsaved_sync_fields() {
        let mut view = state(WindowPresentation::Quick).sync;
        let saved = view.status.clone().unwrap();
        view.provider = "webdav".into();
        view.webdav.0 = "https://example.invalid/draft".into();
        view.password = "草稿密码".into();
        view.enabled = true;
        view.interval = 42;
        view.accept(saved, false);
        assert_eq!(view.provider, "webdav");
        assert_eq!(view.webdav.0, "https://example.invalid/draft");
        assert_eq!(view.password, "草稿密码");
        assert!(view.enabled);
        assert_eq!(view.interval, 42);
    }

    #[test]
    fn sync_completion_only_resets_drafts_after_saving_configuration() {
        let mut view = state(WindowPresentation::Quick).sync;
        view.webdav.0 = "https://example.invalid/draft".into();
        view.password = "草稿密码".into();
        view.enabled = true;
        assert!(!view.complete(SyncCompletion::Refresh));
        assert_eq!(view.password, "草稿密码");
        assert!(view.enabled);
        assert!(!view.complete(SyncCompletion::PasswordCleared));
        assert!(view.password.is_empty());
        assert!(!view.enabled);
        assert_eq!(view.webdav.0, "https://example.invalid/draft");
        view.webdav.2 = "连接密码".into();
        view.ftp.3 = "连接密码".into();
        view.password = "同步包密码".into();
        assert!(view.complete(SyncCompletion::ConfigSaved));
        assert!(view.webdav.2.is_empty());
        assert!(view.ftp.3.is_empty());
        assert!(view.password.is_empty());
    }

    #[test]
    fn dismissing_settings_clears_password_inputs() {
        struct SettingsPreview(super::super::CliplyApp, bool);
        impl cpui::App for SettingsPreview {
            fn ui(&mut self, ui: &mut Ui<'_>) {
                if std::mem::take(&mut self.1) {
                    ui.open_dialog("settings");
                }
                self.0.render(ui);
            }
        }
        for escape in [true, false] {
            let mut app = state(WindowPresentation::Manager);
            app.settings_open = true;
            app.sync.webdav.2 = "WebDAV 草稿密码".into();
            app.sync.ftp.3 = "FTP 草稿密码".into();
            app.sync.password = "同步包草稿密码".into();
            let mut preview = SettingsPreview(app, true);
            let mut context = cpui::Context::new(cpui::Theme::light());
            let mut target = cpui::Offscreen::new(1040.0, 680.0, 1.0).unwrap();
            let now = std::time::Instant::now();
            for frame in 0..20 {
                context.input.time = Some(now + std::time::Duration::from_millis(frame * 32));
                context.frame(&mut target, &mut preview);
            }
            if escape {
                context.input.push_key(cpui::Key::Escape);
            } else {
                let rect = context
                    .accessibility()
                    .nodes
                    .into_iter()
                    .find(|(_, node)| node.label() == Some("取消"))
                    .and_then(|(_, node)| node.bounds())
                    .unwrap();
                context.input.pointer = Some((
                    (rect.x0 + rect.x1) as f32 / 2.0,
                    (rect.y0 + rect.y1) as f32 / 2.0,
                ));
                context.input.pressed = true;
                context.input.down = true;
                context.frame(&mut target, &mut preview);
                context.input.down = false;
                context.input.released = true;
            }
            context.frame(&mut target, &mut preview);
            assert!(!preview.0.settings_open);
            assert!(preview.0.sync.webdav.2.is_empty());
            assert!(preview.0.sync.ftp.3.is_empty());
            assert!(preview.0.sync.password.is_empty());
        }
    }
}
