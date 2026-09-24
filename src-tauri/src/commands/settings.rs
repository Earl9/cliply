use super::command_error;
use crate::models::settings::CliplySettings;
use crate::services::{clipboard_service, settings_service};
use crate::{logger, platform, shortcuts, tray};
use tauri::{AppHandle, Emitter};

#[tauri::command]
pub async fn get_cliply_settings(app: AppHandle) -> Result<CliplySettings, String> {
    tauri::async_runtime::spawn_blocking(move || {
        settings_service::get_settings(&app)
            .map_err(|error| command_error(&app, "get_cliply_settings", error))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn update_cliply_settings(
    app: AppHandle,
    settings: CliplySettings,
) -> Result<CliplySettings, String> {
    tauri::async_runtime::spawn_blocking(move || {
        shortcuts::validate_shortcut(&settings.global_shortcut)
            .map_err(|error| command_error(&app, "update_cliply_settings.validate_shortcut", error))?;
        let updated_settings = settings_service::update_settings(&app, settings)
            .map_err(|error| command_error(&app, "update_cliply_settings.save", error))?;

        let cleanup =
            clipboard_service::enforce_history_retention_with_settings(&app, &updated_settings)
                .map_err(|error| command_error(&app, "update_cliply_settings.retention", error))?;
        if cleanup.deleted_items > 0 {
            let _ = app.emit("clipboard-items-changed", ());
        }

        tray::refresh_tray(&app)
            .map_err(|error| command_error(&app, "update_cliply_settings.tray", error))?;
        logger::info(
            &app,
            "command.update_cliply_settings",
            format!(
                "max_history_items={} auto_delete_days={} launch_at_startup={} start_minimized={} pause_monitoring={}",
                updated_settings.max_history_items,
                updated_settings.auto_delete_days,
                updated_settings.launch_at_startup,
                updated_settings.start_minimized,
                updated_settings.pause_monitoring
            ),
        );
        Ok(updated_settings)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn check_global_shortcut(
    app: AppHandle,
    shortcut: String,
    current_shortcut: Option<String>,
) -> Result<shortcuts::ShortcutCheck, String> {
    Ok(shortcuts::check_shortcut(
        &app,
        &shortcut,
        current_shortcut.as_deref(),
    ))
}

#[tauri::command]
pub async fn set_monitoring_paused(app: AppHandle, paused: bool) -> Result<CliplySettings, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let settings = settings_service::set_monitoring_paused(&app, paused)
            .map_err(|error| command_error(&app, "set_monitoring_paused", error))?;
        tray::refresh_tray(&app)
            .map_err(|error| command_error(&app, "set_monitoring_paused.tray", error))?;
        Ok(settings)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_system_theme_colors(app: AppHandle) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let colors = platform::theme_adapter::read_system_theme_colors()
            .map_err(|error| command_error(&app, "get_system_theme_colors", error))?;
        logger::info(
            &app,
            "command.get_system_theme_colors",
            format!("status={} source={}", colors.status, colors.source),
        );
        serde_json::to_value(colors)
            .map_err(|error| command_error(&app, "get_system_theme_colors.serialize", error))
    })
    .await
    .map_err(|error| error.to_string())?
}
