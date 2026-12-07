use crate::error::CliplyError;
use crate::logger;
use crate::platform::{self, ClipboardWritePayload};
use crate::runtime::AppContext;
use crate::services::{blob_service, database_service, settings_service};
use rusqlite::params;
use std::path::Path;

pub fn copy_clipboard_item(app: &AppContext, id: String) -> Result<(), CliplyError> {
    write_item_to_clipboard(app, &id, false)?;
    logger::info(app, "clipboard_copy", format!("item_id={id}"));
    Ok(())
}

pub fn paste_clipboard_item(app: &AppContext, id: String) -> Result<(), CliplyError> {
    let target = platform::paste_target();
    write_item_to_clipboard(app, &id, false)?;
    paste_to_saved_target(app, target)?;
    increment_used_count(app, &id)?;
    logger::info(app, "clipboard_paste", format!("item_id={id} mode=rich"));
    Ok(())
}

pub fn paste_plain_text(app: &AppContext, id: String) -> Result<(), CliplyError> {
    let target = platform::paste_target();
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
    paste_to_saved_target(app, target)?;
    increment_used_count(app, &id)?;
    logger::info(app, "clipboard_paste", format!("item_id={id} mode=plain"));
    Ok(())
}

fn paste_to_saved_target(
    app: &AppContext,
    target: Option<platform::PasteTarget>,
) -> Result<(), CliplyError> {
    let target = target.ok_or_else(platform::paste_target_error)?;
    let close_after_paste = app.host().presentation()
        == crate::window_presentation::WindowPresentation::Quick
        || settings_service::get_settings(app)
            .map(|settings| settings.close_after_paste)
            .unwrap_or(true);

    crate::shortcuts::with_paste_shortcut_suspended(app, || {
        run_targeted_paste(
            || {
                let restored = platform::restore_paste_target(target);
                logger::info(
                    app,
                    "paste_target_restore",
                    format!(
                        "target={target:?} restored={} close_after_paste={close_after_paste}",
                        restored.is_ok()
                    ),
                );
                restored
            },
            || platform::paste_to_target(target),
            || {
                if close_after_paste {
                    hide_main_window(app);
                }
            },
        )
    })
}

fn run_targeted_paste(
    restore: impl FnOnce() -> Result<(), CliplyError>,
    send: impl FnOnce() -> Result<(), CliplyError>,
    hide: impl FnOnce(),
) -> Result<(), CliplyError> {
    // 保留前台权限直到目标真正激活；发送前再次校验，失败时不主动隐藏面板。
    restore()?;
    send()?;
    hide();
    Ok(())
}

fn write_item_to_clipboard(
    app: &AppContext,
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
    app: &AppContext,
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

fn load_item_payload(app: &AppContext, id: &str) -> Result<ClipboardWritePayload, CliplyError> {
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
fn load_plain_paste_text(app: &AppContext, id: &str) -> Result<String, CliplyError> {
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

fn main_window_handle(app: &AppContext) -> Option<isize> {
    app.host().main_window_handle()
}

fn increment_used_count(app: &AppContext, id: &str) -> Result<(), CliplyError> {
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

fn hide_main_window(app: &AppContext) {
    if let Err(error) = app.host().hide_window() {
        logger::error(app, "paste_window_hide_failed", error);
    }
}

#[cfg(test)]
mod paste_target_tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn failed_restore_does_not_send_or_hide() {
        assert!(run_targeted_paste(
            || Err(platform::paste_target_error()),
            || panic!("恢复失败后不得发送粘贴"),
            || panic!("恢复失败后不得主动隐藏窗口"),
        )
        .is_err());
    }

    #[test]
    fn focus_change_before_send_does_not_hide_or_report_success() {
        assert!(run_targeted_paste(
            || Ok(()),
            || Err(platform::paste_target_error()),
            || panic!("发送前焦点变化，不得隐藏窗口"),
        )
        .is_err());
    }

    #[test]
    fn hide_only_follows_confirmed_target_and_successful_input() {
        let events = RefCell::new(Vec::new());
        run_targeted_paste(
            || {
                events.borrow_mut().push("restore");
                Ok(())
            },
            || {
                events.borrow_mut().push("send");
                Ok(())
            },
            || events.borrow_mut().push("hide"),
        )
        .unwrap();
        assert_eq!(*events.borrow(), ["restore", "send", "hide"]);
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
