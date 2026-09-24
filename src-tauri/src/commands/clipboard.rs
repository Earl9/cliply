use super::command_error;
use crate::logger;
use crate::models::clipboard_item::{ClipboardItemDetailDto, ClipboardItemDto};
use crate::services::{clipboard_service, database_service, paste_service};
use tauri::{AppHandle, Emitter};

#[tauri::command]
pub async fn initialize_storage(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        database_service::initialize(&app)
            .map_err(|error| command_error(&app, "initialize_storage", error))?;
        let cleanup = clipboard_service::enforce_history_retention(&app)
            .map_err(|error| command_error(&app, "initialize_storage.retention", error))?;
        if cleanup.deleted_items > 0 {
            let _ = app.emit("clipboard-items-changed", ());
        }
        logger::info(&app, "command.initialize_storage", "ok");
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn list_clipboard_items(
    app: AppHandle,
    query: Option<String>,
    item_type: Option<String>,
    pinned_only: Option<bool>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<ClipboardItemDto>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        clipboard_service::list_clipboard_items(&app, query, item_type, pinned_only, limit, offset)
            .map_err(|error| command_error(&app, "list_clipboard_items", error))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_clipboard_item_detail(
    app: AppHandle,
    id: String,
) -> Result<ClipboardItemDetailDto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        clipboard_service::get_clipboard_item_detail(&app, id)
            .map_err(|error| command_error(&app, "get_clipboard_item_detail", error))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn toggle_pin_clipboard_item(
    app: AppHandle,
    id: String,
) -> Result<ClipboardItemDto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        clipboard_service::toggle_pin_clipboard_item(&app, id)
            .map_err(|error| command_error(&app, "toggle_pin_clipboard_item", error))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn delete_clipboard_item(app: AppHandle, id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        clipboard_service::delete_clipboard_item(&app, id)
            .map_err(|error| command_error(&app, "delete_clipboard_item", error))?;
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn clear_clipboard_history(app: AppHandle, include_pinned: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        clipboard_service::clear_clipboard_history(&app, include_pinned)
            .map_err(|error| command_error(&app, "clear_clipboard_history", error))?;
        let _ = app.emit("clipboard-items-changed", ());
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn copy_clipboard_item(app: AppHandle, id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let item_id = id.clone();
        paste_service::copy_clipboard_item(&app, id)
            .map_err(|error| command_error(&app, "copy_clipboard_item", error))?;
        logger::info(
            &app,
            "command.copy_clipboard_item",
            format!("item_id={item_id}"),
        );
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn paste_clipboard_item(app: AppHandle, id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let item_id = id.clone();
        paste_service::paste_clipboard_item(&app, id)
            .map_err(|error| command_error(&app, "paste_clipboard_item", error))?;
        logger::info(
            &app,
            "command.paste_clipboard_item",
            format!("item_id={item_id}"),
        );
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn paste_plain_text(app: AppHandle, id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let item_id = id.clone();
        paste_service::paste_plain_text(&app, id)
            .map_err(|error| command_error(&app, "paste_plain_text", error))?;
        logger::info(
            &app,
            "command.paste_plain_text",
            format!("item_id={item_id}"),
        );
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}
