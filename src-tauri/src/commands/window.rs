use super::command_error;
use tauri::AppHandle;

#[tauri::command]
pub async fn show_main_window(app: AppHandle) -> Result<(), String> {
    crate::show_main_window(&app).map_err(|error| command_error(&app, "show_main_window", error))
}

#[tauri::command]
pub async fn hide_main_window(app: AppHandle) -> Result<(), String> {
    crate::hide_main_window(&app).map_err(|error| command_error(&app, "hide_main_window", error))
}

#[tauri::command]
pub async fn minimize_main_window(app: AppHandle) -> Result<(), String> {
    crate::minimize_main_window(&app)
        .map_err(|error| command_error(&app, "minimize_main_window", error))
}

#[tauri::command]
pub async fn toggle_main_window_pin(app: AppHandle, pinned: bool) -> Result<(), String> {
    crate::toggle_main_window_pin(&app, pinned)
        .map_err(|error| command_error(&app, "toggle_main_window_pin", error))
}

#[tauri::command]
pub async fn show_quick_panel(app: AppHandle) -> Result<(), String> {
    crate::show_quick_panel(&app).map_err(|error| command_error(&app, "show_quick_panel", error))
}

#[tauri::command]
pub fn get_window_presentation(app: AppHandle) -> crate::window_presentation::WindowPresentation {
    crate::window_presentation::current(&app)
}
