use tauri::Emitter;

use crate::installer::{
    self, InstallDetection, InstallOptions, InstallOutcome, InstallerMode, UninstallOptions,
    UninstallOutcome,
};

#[tauri::command]
pub fn detect_mode() -> InstallerMode {
    installer::detect_mode()
}

#[tauri::command]
pub fn detect_installation() -> Result<InstallDetection, String> {
    installer::detect_installation().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn browse_install_dir(current_dir: String) -> Result<Option<String>, String> {
    crate::platform::browse_install_dir(&current_dir).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn run_install(
    app: tauri::AppHandle,
    options: InstallOptions,
) -> Result<InstallOutcome, String> {
    installer::normalize_install_dir(&options.install_dir).map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        installer::append_install_log(&format!(
            "=== 开始安装 Cliply {} ===",
            env!("CARGO_PKG_VERSION")
        ));
        installer::install(options, |event| {
            installer::append_install_log(&format!("安装 {}%｜{}", event.progress, event.step));
            let _ = app.emit("installer-progress", event);
        })
        .map_err(|error| installer::record_failure("安装", &error))
    })
    .await
    .map_err(|error| format!("安装任务执行失败：{error}"))?
}

#[tauri::command]
pub async fn run_uninstall(
    app: tauri::AppHandle,
    options: UninstallOptions,
) -> Result<UninstallOutcome, String> {
    installer::normalize_install_dir(&options.install_dir).map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        installer::append_install_log(&format!(
            "=== 开始卸载 Cliply {} ===",
            env!("CARGO_PKG_VERSION")
        ));
        installer::uninstall(options, |event| {
            installer::append_install_log(&format!("卸载 {}%｜{}", event.progress, event.step));
            let _ = app.emit("installer-progress", event);
        })
        .map_err(|error| installer::record_failure("卸载", &error))
    })
    .await
    .map_err(|error| format!("卸载任务执行失败：{error}"))?
}

#[tauri::command]
pub fn launch_cliply(install_dir: String) -> Result<(), String> {
    installer::launch_cliply(install_dir).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn open_installer_log_directory() -> Result<(), String> {
    installer::open_installer_log_directory().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn open_release_page() -> Result<(), String> {
    installer::open_release_page().map_err(|error| error.to_string())
}
