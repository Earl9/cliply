use crate::models::settings::CliplySettings;
use crate::runtime::AppContext;
#[cfg(test)]
use crate::window_presentation::WindowPresentation;
use crate::{error::CliplyError, logger, platform, services::database_service, shortcuts};
use rusqlite::{params, Connection};
use serde::{de::DeserializeOwned, Serialize};
use std::sync::{Mutex, RwLock};
use time::OffsetDateTime;

// Settings are read on every clipboard event and paste but written only through
// update_settings, so a process-wide cache avoids re-running 19 queries per read.
static SETTINGS_CACHE: RwLock<Option<CliplySettings>> = RwLock::new(None);
static SETTINGS_WRITE: Mutex<()> = Mutex::new(());

fn cached_settings() -> Option<CliplySettings> {
    SETTINGS_CACHE.read().ok().and_then(|cache| cache.clone())
}

fn store_cached_settings(settings: &CliplySettings) {
    if let Ok(mut cache) = SETTINGS_CACHE.write() {
        *cache = Some(settings.clone());
    }
}

const KEY_MAX_HISTORY_ITEMS: &str = "max_history_items";
const KEY_AUTO_DELETE_DAYS: &str = "auto_delete_days";
const KEY_PAUSE_MONITORING: &str = "pause_monitoring";
const KEY_LAUNCH_AT_STARTUP: &str = "launch_at_startup";
const KEY_START_MINIMIZED: &str = "start_minimized";
const KEY_DEFAULT_WINDOW_PRESENTATION: &str = "default_window_presentation";
const KEY_FOCUS_SEARCH_ON_OPEN: &str = "focus_search_on_open";
const KEY_CLOSE_AFTER_PASTE: &str = "close_after_paste";
const KEY_IMAGE_PASTE_FILE_FALLBACK: &str = "image_paste_file_fallback";
const KEY_IGNORE_DUPLICATE: &str = "ignore_duplicate";
const KEY_SAVE_IMAGES: &str = "save_images";
const KEY_SAVE_HTML: &str = "save_html";
const KEY_SAVE_SENSITIVE: &str = "save_sensitive";
const KEY_IGNORE_APPS: &str = "ignore_apps";
const KEY_GLOBAL_SHORTCUT: &str = "global_shortcut";
const KEY_THEME: &str = "theme";
const KEY_THEME_NAME: &str = "theme_name";
const KEY_ACCENT_COLOR: &str = "accent_color";
const KEY_AUTO_THEME: &str = "auto_theme";
const KEY_IMAGE_SYNC: &str = "image_sync";
const KEY_UPDATE: &str = "update";

pub fn default_settings() -> CliplySettings {
    CliplySettings::default()
}

pub fn get_settings(app: &AppContext) -> Result<CliplySettings, CliplyError> {
    if let Some(settings) = cached_settings() {
        return Ok(settings);
    }

    let connection = database_service::acquire(app)?;
    let settings = load_settings(&connection)?;
    store_cached_settings(&settings);
    Ok(settings)
}

pub fn update_settings(
    app: &AppContext,
    settings: CliplySettings,
) -> Result<CliplySettings, CliplyError> {
    let _write = SETTINGS_WRITE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    update_settings_inner(app, settings)
}

fn update_settings_inner(
    app: &AppContext,
    mut settings: CliplySettings,
) -> Result<CliplySettings, CliplyError> {
    let connection = database_service::acquire(app)?;
    let previous_settings = load_settings(&connection)?;
    // 检查时间与忽略版本由专用接口维护，编辑中的设置表单不能回退它们。
    settings.update.last_checked_at = previous_settings.update.last_checked_at.clone();
    settings.update.ignored_version = previous_settings.update.ignored_version.clone();
    if previous_settings.global_shortcut != settings.global_shortcut {
        if let Err(error) = shortcuts::register_user_shortcut(app, &settings.global_shortcut) {
            let _ = shortcuts::register_user_shortcut(app, &previous_settings.global_shortcut);
            return Err(error);
        }
    }

    if previous_settings.launch_at_startup != settings.launch_at_startup
        || previous_settings.start_minimized != settings.start_minimized
    {
        platform::set_launch_at_startup(settings.launch_at_startup, settings.start_minimized)?;
        log_startup_setting_synced(app, &settings, "settings_changed");
    } else if settings.launch_at_startup {
        match platform::set_launch_at_startup(settings.launch_at_startup, settings.start_minimized)
        {
            Ok(()) => log_startup_setting_synced(app, &settings, "settings_repaired"),
            Err(error) => logger::error(app, "startup_setting_repair_failed", error),
        }
    }
    save_settings(&connection, &settings)?;
    store_cached_settings(&settings);
    app.publish(crate::runtime::AppEvent::SettingsChanged(Box::new(
        settings.clone(),
    )));
    Ok(settings)
}

pub fn reconcile_startup_setting(app: &AppContext) {
    let settings = match get_settings(app) {
        Ok(settings) => settings,
        Err(error) => {
            logger::error(app, "startup_setting_reconcile_failed", error);
            return;
        }
    };

    match platform::set_launch_at_startup(settings.launch_at_startup, settings.start_minimized) {
        Ok(()) => log_startup_setting_synced(app, &settings, "app_start"),
        Err(error) => logger::error(app, "startup_setting_reconcile_failed", error),
    }
}

fn log_startup_setting_synced(app: &AppContext, settings: &CliplySettings, source: &str) {
    logger::info(
        app,
        "startup_setting",
        format!(
            "source={} launch_at_startup={} start_minimized={}",
            source, settings.launch_at_startup, settings.start_minimized
        ),
    );
}

pub fn set_monitoring_paused(
    app: &AppContext,
    paused: bool,
) -> Result<CliplySettings, CliplyError> {
    let _write = SETTINGS_WRITE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut settings = get_settings(app)?;
    settings.pause_monitoring = paused;
    update_settings_inner(app, settings)
}

/// 更新检查只写自己的字段，避免覆盖同时保存的外观、监听与快捷键配置。
pub fn update_check_preferences(
    app: &AppContext,
    checked: Option<String>,
    ignored: Option<String>,
) -> Result<(), CliplyError> {
    let _write = SETTINGS_WRITE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let connection = database_service::acquire(app)?;
    let mut settings = load_settings(&connection)?;
    if checked.is_some() {
        settings.update.last_checked_at = checked;
    }
    if ignored.is_some() {
        settings.update.ignored_version = ignored;
    }
    set_value(&connection, KEY_UPDATE, &settings.update)?;
    store_cached_settings(&settings);
    app.publish(crate::runtime::AppEvent::SettingsChanged(Box::new(
        settings,
    )));
    Ok(())
}

pub fn is_monitoring_paused(app: &AppContext) -> bool {
    get_settings(app)
        .map(|settings| settings.pause_monitoring)
        .unwrap_or(false)
}

fn load_settings(connection: &Connection) -> Result<CliplySettings, CliplyError> {
    let default = default_settings();
    let stored_launch_at_startup = get_value(connection, KEY_LAUNCH_AT_STARTUP)?;
    let stored_start_minimized = get_value(connection, KEY_START_MINIMIZED)?;
    let registry_start_minimized = if stored_launch_at_startup.is_none() {
        platform::read_launch_at_startup().ok().flatten()
    } else {
        None
    };

    Ok(CliplySettings {
        max_history_items: get_value(connection, KEY_MAX_HISTORY_ITEMS)?
            .unwrap_or(default.max_history_items),
        auto_delete_days: get_value(connection, KEY_AUTO_DELETE_DAYS)?
            .unwrap_or(default.auto_delete_days),
        pause_monitoring: get_value(connection, KEY_PAUSE_MONITORING)?
            .unwrap_or(default.pause_monitoring),
        launch_at_startup: stored_launch_at_startup
            .or_else(|| registry_start_minimized.map(|_| true))
            .unwrap_or(default.launch_at_startup),
        start_minimized: stored_start_minimized
            .or(registry_start_minimized)
            .unwrap_or(default.start_minimized),
        default_window_presentation: get_value(connection, KEY_DEFAULT_WINDOW_PRESENTATION)?
            .unwrap_or(default.default_window_presentation),
        focus_search_on_open: get_value(connection, KEY_FOCUS_SEARCH_ON_OPEN)?
            .unwrap_or(default.focus_search_on_open),
        close_after_paste: get_value(connection, KEY_CLOSE_AFTER_PASTE)?
            .unwrap_or(default.close_after_paste),
        image_paste_file_fallback: get_value(connection, KEY_IMAGE_PASTE_FILE_FALLBACK)?
            .unwrap_or(default.image_paste_file_fallback),
        ignore_duplicate: get_value(connection, KEY_IGNORE_DUPLICATE)?
            .unwrap_or(default.ignore_duplicate),
        save_images: get_value(connection, KEY_SAVE_IMAGES)?.unwrap_or(default.save_images),
        save_html: get_value(connection, KEY_SAVE_HTML)?.unwrap_or(default.save_html),
        save_sensitive: get_value(connection, KEY_SAVE_SENSITIVE)?
            .unwrap_or(default.save_sensitive),
        ignore_apps: get_value(connection, KEY_IGNORE_APPS)?.unwrap_or(default.ignore_apps),
        global_shortcut: get_value(connection, KEY_GLOBAL_SHORTCUT)?
            .unwrap_or(default.global_shortcut),
        theme: get_value(connection, KEY_THEME)?.unwrap_or(default.theme),
        theme_name: get_value(connection, KEY_THEME_NAME)?.unwrap_or(default.theme_name),
        accent_color: get_value(connection, KEY_ACCENT_COLOR)?.unwrap_or(default.accent_color),
        auto_theme: get_value(connection, KEY_AUTO_THEME)?.unwrap_or(default.auto_theme),
        image_sync: get_value(connection, KEY_IMAGE_SYNC)?.unwrap_or(default.image_sync),
        update: get_value(connection, KEY_UPDATE)?.unwrap_or(default.update),
    })
}

fn save_settings(connection: &Connection, settings: &CliplySettings) -> Result<(), CliplyError> {
    set_value(
        connection,
        KEY_MAX_HISTORY_ITEMS,
        settings.max_history_items,
    )?;
    set_value(connection, KEY_AUTO_DELETE_DAYS, settings.auto_delete_days)?;
    set_value(connection, KEY_PAUSE_MONITORING, settings.pause_monitoring)?;
    set_value(
        connection,
        KEY_LAUNCH_AT_STARTUP,
        settings.launch_at_startup,
    )?;
    set_value(connection, KEY_START_MINIMIZED, settings.start_minimized)?;
    set_value(
        connection,
        KEY_DEFAULT_WINDOW_PRESENTATION,
        settings.default_window_presentation,
    )?;
    set_value(
        connection,
        KEY_FOCUS_SEARCH_ON_OPEN,
        settings.focus_search_on_open,
    )?;
    set_value(
        connection,
        KEY_CLOSE_AFTER_PASTE,
        settings.close_after_paste,
    )?;
    set_value(
        connection,
        KEY_IMAGE_PASTE_FILE_FALLBACK,
        settings.image_paste_file_fallback,
    )?;
    set_value(connection, KEY_IGNORE_DUPLICATE, settings.ignore_duplicate)?;
    set_value(connection, KEY_SAVE_IMAGES, settings.save_images)?;
    set_value(connection, KEY_SAVE_HTML, settings.save_html)?;
    set_value(connection, KEY_SAVE_SENSITIVE, settings.save_sensitive)?;
    set_value(connection, KEY_IGNORE_APPS, &settings.ignore_apps)?;
    set_value(connection, KEY_GLOBAL_SHORTCUT, &settings.global_shortcut)?;
    set_value(connection, KEY_THEME, &settings.theme)?;
    set_value(connection, KEY_THEME_NAME, &settings.theme_name)?;
    set_value(connection, KEY_ACCENT_COLOR, &settings.accent_color)?;
    set_value(connection, KEY_AUTO_THEME, &settings.auto_theme)?;
    set_value(connection, KEY_IMAGE_SYNC, &settings.image_sync)?;
    set_value(connection, KEY_UPDATE, &settings.update)?;
    Ok(())
}

fn get_value<T: DeserializeOwned>(
    connection: &Connection,
    key: &str,
) -> Result<Option<T>, CliplyError> {
    let result = connection.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        params![key],
        |row| row.get::<_, String>(0),
    );

    match result {
        Ok(value) => serde_json::from_str(&value)
            .map(Some)
            .map_err(|error| CliplyError::StorageUnavailable(error.to_string())),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn set_value<T: Serialize>(
    connection: &Connection,
    key: &str,
    value: T,
) -> Result<(), CliplyError> {
    let now = OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))?;
    let value = serde_json::to_string(&value)
        .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))?;

    connection.execute(
        "INSERT INTO settings (key, value, updated_at)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET
           value = excluded.value,
           updated_at = excluded.updated_at",
        params![key, value, now],
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_window_presentation_round_trips_and_defaults_for_existing_settings() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT, updated_at TEXT)",
            )
            .unwrap();
        set_value(&connection, KEY_LAUNCH_AT_STARTUP, false).unwrap();
        let mut settings = load_settings(&connection).unwrap();
        assert_eq!(
            settings.default_window_presentation,
            WindowPresentation::Quick
        );
        for mode in [WindowPresentation::Manager, WindowPresentation::Quick] {
            settings.default_window_presentation = mode;
            save_settings(&connection, &settings).unwrap();
            assert_eq!(
                load_settings(&connection)
                    .unwrap()
                    .default_window_presentation,
                mode
            );
        }
    }

    #[test]
    fn default_window_presentation_is_optional_in_existing_ipc_payloads() {
        let mut value = serde_json::to_value(CliplySettings::default()).unwrap();
        assert_eq!(value["defaultWindowPresentation"], "quick");
        value
            .as_object_mut()
            .unwrap()
            .remove("defaultWindowPresentation");
        let old: CliplySettings = serde_json::from_value(value).unwrap();
        assert_eq!(old.default_window_presentation, WindowPresentation::Quick);
    }
}
