use super::command_error;
use crate::logger;
use crate::services::diagnostics_service::{
    data_dir_from_paths, open_directory, read_database_diagnostics, read_recent_error,
    redact_diagnostic_message,
};
use std::fs;
use std::path::Path;
use tauri::AppHandle;

#[tauri::command]
pub async fn get_debug_info(app: AppHandle) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let log_path = logger::log_path(&app)
            .map_err(|error| command_error(&app, "get_debug_info.log_path", error))?;
        let database_path = crate::db::database_path(&app)
            .map_err(|error| command_error(&app, "get_debug_info.database_path", error))?;
        let data_dir = data_dir_from_paths(&log_path, &database_path);
        let log_dir = log_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| data_dir.clone());
        let database_size_bytes = fs::metadata(&database_path)
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        let diagnostics = read_database_diagnostics(&app).unwrap_or_default();
        let recent_error = read_recent_error(&log_path);

        Ok(serde_json::json!({
            "appVersion": env!("CARGO_PKG_VERSION"),
            "logPath": log_path.to_string_lossy(),
            "logDir": log_dir.to_string_lossy(),
            "databasePath": database_path.to_string_lossy(),
            "dataDir": data_dir.to_string_lossy(),
            "databaseSizeBytes": database_size_bytes,
            "historyCount": diagnostics.history_count,
            "lastSyncedAt": diagnostics.last_synced_at,
            "lastSyncStatus": diagnostics.last_sync_status,
            "lastSyncError": diagnostics.last_sync_error.as_deref().map(redact_diagnostic_message),
            "recentError": recent_error,
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn open_log_directory(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let log_path = logger::log_path(&app)
            .map_err(|error| command_error(&app, "open_log_directory.log_path", error))?;
        let log_dir = log_path
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| command_error(&app, "open_log_directory.path", "日志目录不可用"))?;
        fs::create_dir_all(&log_dir)
            .map_err(|error| command_error(&app, "open_log_directory.create_dir", error))?;

        open_directory(&log_dir)
            .map_err(|error| command_error(&app, "open_log_directory.open", error))?;
        logger::info(
            &app,
            "command.open_log_directory",
            format!("path={}", log_dir.to_string_lossy()),
        );
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}
