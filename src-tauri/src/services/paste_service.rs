use crate::error::CliplyError;
use crate::logger;
use crate::platform::{self, ClipboardWritePayload};
use crate::services::{blob_service, database_service, settings_service};
use rusqlite::params;
use std::path::Path;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Manager};

pub fn copy_clipboard_item(app: &AppHandle, id: String) -> Result<(), CliplyError> {
    write_item_to_clipboard(app, &id, false)?;
    logger::info(app, "clipboard_copy", format!("item_id={id}"));
    Ok(())
}

pub fn paste_clipboard_item(app: &AppHandle, id: String) -> Result<(), CliplyError> {
    write_item_to_clipboard(app, &id, false)?;
    increment_used_count(app, &id)?;
    prepare_paste_target(app);
    platform::paste_to_foreground()?;
    logger::info(app, "clipboard_paste", format!("item_id={id} mode=rich"));
    Ok(())
}

pub fn paste_plain_text(app: &AppHandle, id: String) -> Result<(), CliplyError> {
    let text = load_plain_paste_text(app, &id)?;
    platform::write_clipboard_payload(
        ClipboardWritePayload {
            text: Some(text),
            html: None,
            image_path: None,
            image_file_fallback: false,
        },
        main_window_handle(app),
    )?;
    increment_used_count(app, &id)?;
    prepare_paste_target(app);
    platform::paste_to_foreground()?;
    logger::info(app, "clipboard_paste", format!("item_id={id} mode=plain"));
    Ok(())
}

fn prepare_paste_target(app: &AppHandle) {
    let close_after_paste = settings_service::get_settings(app)
        .map(|settings| settings.close_after_paste)
        .unwrap_or(true);

    if close_after_paste {
        hide_main_window(app);
    }

    thread::sleep(Duration::from_millis(80));

    let restored = platform::restore_paste_target();
    logger::info(
        app,
        "paste_target_restore",
        format!("restored={restored} close_after_paste={close_after_paste}"),
    );
    if restored || close_after_paste {
        thread::sleep(Duration::from_millis(80));
    }
}

fn write_item_to_clipboard(
    app: &AppHandle,
    id: &str,
    force_file_fallback: bool,
) -> Result<(), CliplyError> {
    let mut payload = load_item_payload(app, id)?;
    prepare_image_file_fallback(app, id, &mut payload, force_file_fallback);
    platform::write_clipboard_payload(payload, main_window_handle(app))
}

/// Points the payload at a friendly-named temp copy of the image so the
/// clipboard can also carry the file itself (CF_HDROP) and its path as text
/// (CF_UNICODETEXT). Terminals and CLI tools only read text, and without this
/// fallback pasting an image item into them does nothing. Failures are
/// non-fatal: the DIB fallback keeps working as before.
fn prepare_image_file_fallback(
    app: &AppHandle,
    id: &str,
    payload: &mut ClipboardWritePayload,
    force: bool,
) {
    let Some(image_path) = payload.image_path.clone() else {
        return;
    };

    let enabled = force
        || settings_service::get_settings(app)
            .map(|settings| settings.image_paste_file_fallback)
            .unwrap_or(true);
    if !enabled {
        return;
    }

    match blob_service::materialize_clipboard_image_copy(Path::new(&image_path), id) {
        Ok(copy_path) => {
            payload.image_path = Some(copy_path.to_string_lossy().to_string());
            payload.image_file_fallback = true;
        }
        Err(error) => {
            logger::error(app, "image_file_fallback_prepare_failed", error);
        }
    }
}

fn load_item_payload(app: &AppHandle, id: &str) -> Result<ClipboardWritePayload, CliplyError> {
    let connection = database_service::acquire(app)?;
    let item_type = connection.query_row(
        "SELECT type
         FROM clipboard_items
         WHERE id = ?1
           AND is_deleted = 0
           AND deleted_at IS NULL",
        params![id],
        |row| row.get::<_, String>(0),
    );

    match item_type {
        Ok(item_type) if item_type == "image" => Ok(ClipboardWritePayload {
            text: None,
            html: None,
            image_path: Some(load_item_image_path(&connection, id)?),
            image_file_fallback: false,
        }),
        Ok(_) => Ok(ClipboardWritePayload {
            text: Some(load_item_text_with_connection(&connection, id)?),
            html: None,
            image_path: None,
            image_file_fallback: false,
        }),
        Err(rusqlite::Error::QueryReturnedNoRows) => Err(CliplyError::PlatformUnavailable(
            "所选剪贴板记录不存在或已被删除".into(),
        )),
        Err(error) => Err(error.into()),
    }
}

/// Plain-text paste payload: text items paste their text, image items paste
/// the image's file path so text-only targets (terminals, editors, CLI tools)
/// receive something usable.
fn load_plain_paste_text(app: &AppHandle, id: &str) -> Result<String, CliplyError> {
    let connection = database_service::acquire(app)?;
    let item_type = connection.query_row(
        "SELECT type
         FROM clipboard_items
         WHERE id = ?1
           AND is_deleted = 0
           AND deleted_at IS NULL",
        params![id],
        |row| row.get::<_, String>(0),
    );

    match item_type {
        Ok(item_type) if item_type == "image" => {
            let image_path = load_item_image_path(&connection, id)?;
            let copy_path =
                blob_service::materialize_clipboard_image_copy(Path::new(&image_path), id)
                    .map(|copy_path| copy_path.to_string_lossy().to_string())
                    .unwrap_or(image_path);
            Ok(copy_path)
        }
        Ok(_) => load_item_text_with_connection(&connection, id),
        Err(rusqlite::Error::QueryReturnedNoRows) => Err(CliplyError::PlatformUnavailable(
            "所选剪贴板记录不存在或已被删除".into(),
        )),
        Err(error) => Err(error.into()),
    }
}

fn load_item_text_with_connection(
    connection: &rusqlite::Connection,
    id: &str,
) -> Result<String, CliplyError> {
    let result = connection.query_row(
        "SELECT COALESCE(cf.data_text, ci.normalized_text, '')
         FROM clipboard_items ci
         LEFT JOIN clipboard_formats cf ON cf.item_id = ci.id
              AND cf.data_kind IN ('text', 'html')
              AND COALESCE(cf.data_text, '') <> ''
         WHERE ci.id = ?1
           AND ci.is_deleted = 0
           AND ci.deleted_at IS NULL
           AND ci.type <> 'image'
         ORDER BY cf.priority DESC, cf.created_at ASC
         LIMIT 1",
        params![id],
        |row| row.get::<_, String>(0),
    );

    match result {
        Ok(value) if !value.is_empty() => Ok(value),
        Ok(_) => Err(CliplyError::PlatformUnavailable(
            "所选剪贴板记录没有可粘贴的文本内容".into(),
        )),
        Err(rusqlite::Error::QueryReturnedNoRows) => Err(CliplyError::PlatformUnavailable(
            "所选剪贴板记录不存在或已被删除".into(),
        )),
        Err(error) => Err(error.into()),
    }
}

fn load_item_image_path(
    connection: &rusqlite::Connection,
    id: &str,
) -> Result<String, CliplyError> {
    let result = connection.query_row(
        "SELECT data_path
         FROM clipboard_formats
         WHERE item_id = ?1
           AND data_kind = 'image_file'
           AND format_name <> 'thumbnail/png'
           AND COALESCE(data_path, '') <> ''
         ORDER BY priority DESC, created_at ASC
         LIMIT 1",
        params![id],
        |row| row.get::<_, String>(0),
    );

    match result {
        Ok(value) if !value.is_empty() => Ok(value),
        Ok(_) | Err(rusqlite::Error::QueryReturnedNoRows) => Err(CliplyError::PlatformUnavailable(
            "所选剪贴板记录没有可粘贴的图片文件".into(),
        )),
        Err(error) => Err(error.into()),
    }
}

fn main_window_handle(app: &AppHandle) -> Option<isize> {
    #[cfg(target_os = "windows")]
    {
        app.get_webview_window("main")
            .and_then(|window| window.hwnd().ok())
            .map(|hwnd| hwnd.0 as isize)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
        None
    }
}

fn increment_used_count(app: &AppHandle, id: &str) -> Result<(), CliplyError> {
    let connection = database_service::acquire(app)?;
    connection.execute(
        "UPDATE clipboard_items
         SET used_count = COALESCE(used_count, 0) + 1,
             updated_at = datetime('now')
         WHERE id = ?1",
        params![id],
    )?;

    Ok(())
}

fn hide_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

#[cfg(test)]
mod localization_tests {
    /// C7：用户可见的错误文案（`CliplyError::PlatformUnavailable` 的字符串）
    /// 必须统一为中文。这条测试直接扫描源码，任何英文残留都会让它失败。
    const USER_FACING_SOURCES: [(&str, &str); 6] = [
        ("paste_service", include_str!("paste_service.rs")),
        (
            "clipboard_writer",
            include_str!("../platform/windows/clipboard_writer.rs"),
        ),
        (
            "clipboard_listener",
            include_str!("../platform/windows/clipboard_listener.rs"),
        ),
        (
            "paste_simulator",
            include_str!("../platform/windows/paste_simulator.rs"),
        ),
        ("startup", include_str!("../platform/windows/startup.rs")),
        ("windows_mod", include_str!("../platform/windows/mod.rs")),
    ];

    #[test]
    fn user_facing_errors_are_localized() {
        for (name, source) in USER_FACING_SOURCES {
            // 只看生产代码：下面的断言短语本身就写在测试代码里。
            let production = source
                .split("#[cfg(test)]")
                .next()
                .expect("source is never empty");
            for phrase in [
                "failed to ",
                "has no ",
                "selected clipboard item",
                "unable to ",
            ] {
                assert!(
                    !production.contains(phrase),
                    "{name} 中仍有英文用户可见文案: {phrase}"
                );
            }
        }
    }
}
