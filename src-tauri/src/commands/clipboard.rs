use super::command_error;
use crate::logger;
use crate::models::clipboard_item::{ClipboardItemDetailDto, ClipboardItemDto};
use crate::runtime::AppContext;
use crate::services::{clipboard_service, paste_service};

pub fn list_clipboard_items(
    app: AppContext,
    query: Option<String>,
    item_type: Option<String>,
    pinned_only: Option<bool>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<ClipboardItemDto>, String> {
    clipboard_service::list_clipboard_items(&app, query, item_type, pinned_only, limit, offset)
        .map_err(|error| command_error(&app, "list_clipboard_items", error))
}

pub fn list_quick_clipboard_items(
    app: AppContext,
    query: Option<String>,
    pinned_only: bool,
    limit: Option<i64>,
) -> Result<Vec<ClipboardItemDto>, String> {
    clipboard_service::list_quick_clipboard_items(&app, query, pinned_only, limit.unwrap_or(200))
        .map_err(|error| command_error(&app, "list_quick_clipboard_items", error))
}

pub fn get_clipboard_item_detail(
    app: AppContext,
    id: String,
) -> Result<ClipboardItemDetailDto, String> {
    clipboard_service::get_clipboard_item_detail(&app, id)
        .map_err(|error| command_error(&app, "get_clipboard_item_detail", error))
}

pub fn toggle_pin_clipboard_item(app: AppContext, id: String) -> Result<ClipboardItemDto, String> {
    clipboard_service::toggle_pin_clipboard_item(&app, id)
        .map_err(|error| command_error(&app, "toggle_pin_clipboard_item", error))
}

pub fn delete_clipboard_item(app: AppContext, id: String) -> Result<(), String> {
    clipboard_service::delete_clipboard_item(&app, id)
        .map_err(|error| command_error(&app, "delete_clipboard_item", error))?;
    Ok(())
}

pub fn clear_clipboard_history(app: AppContext, include_pinned: bool) -> Result<(), String> {
    clipboard_service::clear_clipboard_history(&app, include_pinned)
        .map_err(|error| command_error(&app, "clear_clipboard_history", error))?;
    app.publish(crate::runtime::AppEvent::ClipboardItemsChanged);
    Ok(())
}

pub fn copy_clipboard_item(app: AppContext, id: String) -> Result<(), String> {
    let item_id = id.clone();
    paste_service::copy_clipboard_item(&app, id)
        .map_err(|error| command_error(&app, "copy_clipboard_item", error))?;
    logger::info(
        &app,
        "command.copy_clipboard_item",
        format!("item_id={item_id}"),
    );
    Ok(())
}

pub fn paste_clipboard_item(app: AppContext, id: String) -> Result<(), String> {
    let item_id = id.clone();
    paste_service::paste_clipboard_item(&app, id)
        .map_err(|error| command_error(&app, "paste_clipboard_item", error))?;
    logger::info(
        &app,
        "command.paste_clipboard_item",
        format!("item_id={item_id}"),
    );
    Ok(())
}

pub fn paste_plain_text(app: AppContext, id: String) -> Result<(), String> {
    let item_id = id.clone();
    paste_service::paste_plain_text(&app, id)
        .map_err(|error| command_error(&app, "paste_plain_text", error))?;
    logger::info(
        &app,
        "command.paste_plain_text",
        format!("item_id={item_id}"),
    );
    Ok(())
}
