use super::command_error;
use crate::logger;
use crate::services::sync_storage_provider::SyncProviderConfig;
use crate::services::{remote_sync_service, sync_package_service};
use tauri::{AppHandle, Emitter};

#[tauri::command]
pub async fn export_sync_package(
    app: AppHandle,
    path: String,
    password: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        sync_package_service::export_sync_package(&app, path, password)
            .map_err(|error| command_error(&app, "export_sync_package", error))?;
        logger::info(&app, "command.export_sync_package", "ok");
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn import_sync_package(
    app: AppHandle,
    path: String,
    password: String,
) -> Result<sync_package_service::SyncImportResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let result = sync_package_service::import_sync_package(&app, path, password)
            .map_err(|error| command_error(&app, "import_sync_package", error))?;
        let _ = app.emit("clipboard-items-changed", ());
        logger::info(
            &app,
            "command.import_sync_package",
            format!(
                "imported={} updated={} skipped={} deleted={} conflicted={}",
                result.imported_count,
                result.updated_count,
                result.skipped_count,
                result.deleted_count,
                result.conflicted_count
            ),
        );
        Ok(result)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_sync_package_status(
    app: AppHandle,
) -> Result<sync_package_service::SyncPackageStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        sync_package_service::get_sync_package_status(&app)
            .map_err(|error| command_error(&app, "get_sync_package_status", error))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_remote_sync_status(
    app: AppHandle,
) -> Result<remote_sync_service::RemoteSyncStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        remote_sync_service::get_remote_sync_status(&app)
            .map_err(|error| command_error(&app, "get_remote_sync_status", error))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn set_remote_sync_provider(
    app: AppHandle,
    config: SyncProviderConfig,
) -> Result<remote_sync_service::RemoteSyncStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        logger::info(
            &app,
            "command.set_remote_sync_provider",
            format!("provider_type={}", provider_type(&config)),
        );
        remote_sync_service::set_remote_sync_provider(&app, config)
            .map_err(|error| command_error(&app, "set_remote_sync_provider", error))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn update_auto_sync_config(
    app: AppHandle,
    enabled: bool,
    interval_minutes: u64,
    password: Option<String>,
) -> Result<remote_sync_service::RemoteSyncStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        logger::info(
            &app,
            "command.update_auto_sync_config",
            format!(
                "enabled={} interval_minutes={} password_supplied={}",
                enabled,
                interval_minutes,
                password
                    .as_deref()
                    .is_some_and(|value| !value.trim().is_empty())
            ),
        );
        let status =
            remote_sync_service::update_auto_sync_config(&app, enabled, interval_minutes, password)
                .map_err(|error| command_error(&app, "update_auto_sync_config", error))?;
        let _ = app.emit("remote-sync-status-changed", ());
        Ok(status)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn clear_auto_sync_password(
    app: AppHandle,
) -> Result<remote_sync_service::RemoteSyncStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        logger::info(&app, "command.clear_auto_sync_password", "requested");
        let status = remote_sync_service::clear_auto_sync_password(&app)
            .map_err(|error| command_error(&app, "clear_auto_sync_password", error))?;
        let _ = app.emit("remote-sync-status-changed", ());
        Ok(status)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn abandon_sync_queue(
    app: AppHandle,
) -> Result<remote_sync_service::RemoteSyncStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        logger::info(&app, "command.abandon_sync_queue", "requested");
        let status = remote_sync_service::abandon_sync_queue(&app)
            .map_err(|error| command_error(&app, "abandon_sync_queue", error))?;
        let _ = app.emit("remote-sync-status-changed", ());
        Ok(status)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn sync_with_remote_now(
    app: AppHandle,
    password: Option<String>,
) -> Result<remote_sync_service::RemoteSyncResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let result = remote_sync_service::sync_with_remote_now(&app, password)
            .map_err(|error| command_error(&app, "sync_with_remote_now", error))?;
        let _ = app.emit("clipboard-items-changed", ());
        let _ = app.emit("remote-sync-status-changed", ());
        logger::info(
            &app,
            "command.sync_with_remote_now",
            format!(
                "exported={} imported={} updated={} deleted={} conflicted={} snapshots={}",
                result.exported_count,
                result.imported_count,
                result.updated_count,
                result.deleted_count,
                result.conflicted_count,
                result.snapshot_count
            ),
        );
        Ok(result)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn export_to_remote_sync_folder(
    app: AppHandle,
    password: String,
) -> Result<remote_sync_service::RemoteSyncResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let result = remote_sync_service::export_to_remote_sync_folder(&app, password)
            .map_err(|error| command_error(&app, "export_to_remote_sync_folder", error))?;
        logger::info(
            &app,
            "command.export_to_remote_sync_folder",
            format!("snapshots={}", result.snapshot_count),
        );
        Ok(result)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn import_from_remote_sync_folder(
    app: AppHandle,
    password: String,
) -> Result<remote_sync_service::RemoteSyncResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let result = remote_sync_service::import_from_remote_sync_folder(&app, password)
            .map_err(|error| command_error(&app, "import_from_remote_sync_folder", error))?;
        let _ = app.emit("clipboard-items-changed", ());
        logger::info(
            &app,
            "command.import_from_remote_sync_folder",
            format!(
                "imported={} updated={} skipped={} deleted={} conflicted={} snapshots={}",
                result.imported_count,
                result.updated_count,
                result.skipped_count,
                result.deleted_count,
                result.conflicted_count,
                result.snapshot_count
            ),
        );
        Ok(result)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn provider_type(config: &SyncProviderConfig) -> &'static str {
    match config {
        SyncProviderConfig::Disabled => "disabled",
        SyncProviderConfig::LocalFolder { .. } => "local-folder",
        SyncProviderConfig::Webdav { .. } => "webdav",
        SyncProviderConfig::Ftp { .. } => "ftp",
        SyncProviderConfig::Sftp { .. } => "sftp",
        SyncProviderConfig::S3 { .. } => "s3",
    }
}
