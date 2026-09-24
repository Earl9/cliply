mod commands;
mod db;
mod error;
mod logger;
mod models;
mod platform;
mod services;
mod shortcuts;
mod tray;
use std::sync::OnceLock;
use std::time::Instant;
use tauri::{Emitter, Manager};

struct ClipboardListenerShutdown(tauri::AppHandle);

impl Drop for ClipboardListenerShutdown {
    fn drop(&mut self) {
        let _ = platform::stop_clipboard_listener();
        logger::info(&self.0, "app_exit", "clipboard listener stopped");
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = show_main_window(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::clipboard::list_clipboard_items,
            commands::clipboard::get_clipboard_item_detail,
            commands::clipboard::toggle_pin_clipboard_item,
            commands::clipboard::delete_clipboard_item,
            commands::clipboard::clear_clipboard_history,
            commands::sync::export_sync_package,
            commands::sync::import_sync_package,
            commands::sync::get_sync_package_status,
            commands::sync::get_remote_sync_status,
            commands::sync::set_remote_sync_provider,
            commands::sync::update_auto_sync_config,
            commands::sync::clear_auto_sync_password,
            commands::sync::abandon_sync_queue,
            commands::sync::sync_with_remote_now,
            commands::sync::export_to_remote_sync_folder,
            commands::sync::import_from_remote_sync_folder,
            commands::clipboard::copy_clipboard_item,
            commands::clipboard::paste_clipboard_item,
            commands::clipboard::paste_plain_text,
            commands::clipboard::initialize_storage,
            commands::diagnostics::get_debug_info,
            commands::diagnostics::open_log_directory,
            commands::settings::get_system_theme_colors,
            commands::settings::get_cliply_settings,
            commands::settings::update_cliply_settings,
            commands::update::get_current_install_dir,
            commands::update::fetch_cliply_update_manifest,
            commands::update::download_modern_update_installer,
            commands::update::launch_modern_update_installer,
            commands::update::open_cliply_release_page,
            commands::update::open_cliply_github_page,
            commands::update::log_update_install_failed,
            commands::settings::check_global_shortcut,
            commands::settings::set_monitoring_paused,
            commands::window::show_main_window,
            commands::window::hide_main_window,
            commands::window::minimize_main_window,
            commands::window::toggle_main_window_pin
        ])
        .setup(|app| {
            logger::info(app.handle(), "app_start", "Cliply setup started");
            db::initialize_storage(app.handle())?;
            logger::info(app.handle(), "storage_initialized", "SQLite storage ready");
            services::settings_service::reconcile_startup_setting(app.handle());
            // D5：启动期清理（历史保留策略）不再占用 setup —— 它只是「把过期记录
            // 标记删除」，没有任何后续启动步骤依赖它的结果。放到后台阻塞线程里，
            // 窗口出现的时间不再被这段 SQLite 写事务拖住。
            let retention_handle = app.handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                match services::clipboard_service::enforce_history_retention(&retention_handle) {
                    Ok(cleanup) if cleanup.deleted_items > 0 => {
                        let _ = retention_handle.emit("clipboard-items-changed", ());
                        logger::info(
                            &retention_handle,
                            "history_retention",
                            format!("deleted_items={}", cleanup.deleted_items),
                        );
                    }
                    Ok(_) => {}
                    Err(error) => {
                        logger::error(&retention_handle, "history_retention_failed", error)
                    }
                }
            });
            tray::create_tray(app.handle())?;
            shortcuts::register_default_shortcuts(app.handle())?;
            platform::start_clipboard_listener(app.handle().clone())?;
            logger::info(app.handle(), "clipboard_listener_started", "listener ready");
            app.manage(ClipboardListenerShutdown(app.handle().clone()));
            let auto_sync_shutdown =
                services::sync_scheduler_service::start_auto_sync_scheduler(app.handle().clone())?;
            app.manage(auto_sync_shutdown);
            logger::info(
                app.handle(),
                "auto_sync_scheduler_started",
                "scheduler ready",
            );
            services::blob_cleanup_service::start_blob_cleanup_task(app.handle().clone());
            // D5：临时目录里的旧图片副本同样放到后台清理，不阻塞窗口。
            let image_cleanup_handle = app.handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let removed = services::blob_service::cleanup_clipboard_image_copies(
                    std::time::Duration::from_secs(24 * 60 * 60),
                );
                if removed > 0 {
                    logger::info(
                        &image_cleanup_handle,
                        "clipboard_image_copies_cleaned",
                        format!("removed={removed}"),
                    );
                }
            });
            if let Some(window) = app.get_webview_window("main") {
                set_main_window_icon(app.handle(), &window);

                let handle = app.handle().clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        logger::info(&handle, "window_close_requested", "hide instead of exit");
                        let _ = hide_main_window(&handle);
                    }
                });

                if should_start_minimized() {
                    window.hide()?;
                    logger::info(app.handle(), "startup_window", "startup_arg_minimized=true");
                } else {
                    show_main_window(app.handle())?;
                }
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run Cliply");
}

fn should_start_minimized() -> bool {
    std::env::args().any(|arg| arg == "--minimized" || arg == "--start-minimized")
}

pub fn show_main_window(app: &tauri::AppHandle) -> tauri::Result<()> {
    platform::remember_paste_target(main_window_handle(app));

    if let Some(window) = app.get_webview_window("main") {
        let started_at = Instant::now();
        set_main_window_icon(app, &window);
        window.show()?;
        window.unminimize()?;
        window.set_focus()?;
        logger::info(
            app,
            "window_show",
            format!("duration_ms={}", started_at.elapsed().as_millis()),
        );
    }

    Ok(())
}

pub fn hide_main_window(app: &tauri::AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("main") {
        window.hide()?;
    }

    Ok(())
}

pub fn minimize_main_window(app: &tauri::AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("main") {
        window.minimize()?;
        logger::info(app, "window_minimize", "main window minimized");
    }

    Ok(())
}

pub fn toggle_main_window(app: &tauri::AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible()? {
            window.hide()?;
        } else {
            platform::remember_paste_target(main_window_handle(app));
            let started_at = Instant::now();
            set_main_window_icon(app, &window);
            window.show()?;
            window.unminimize()?;
            window.set_focus()?;
            logger::info(
                app,
                "window_show",
                format!("duration_ms={}", started_at.elapsed().as_millis()),
            );
        }
    }

    Ok(())
}

fn main_window_handle(app: &tauri::AppHandle) -> Option<isize> {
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

fn set_main_window_icon(app: &tauri::AppHandle, window: &tauri::WebviewWindow) {
    let Some(icon) = load_window_icon() else {
        logger::error(
            app,
            "window_icon_load_failed",
            "failed to decode bundled Cliply window icon",
        );
        return;
    };

    if let Err(error) = window.set_icon(icon.clone()) {
        logger::error(app, "window_icon_set_failed", error);
    }
}

/// D4：窗口图标只解码一次。
///
/// `show_main_window` / `toggle_main_window` 每次显示窗口都会走到这里，原先
/// 每次都把 128x128@2x 的 PNG 全量解码成 RGBA。现在缓存在 `OnceLock` 中，
/// 后续调用只克隆一次句柄。
fn load_window_icon() -> Option<&'static tauri::image::Image<'static>> {
    static ICON: OnceLock<Option<tauri::image::Image<'static>>> = OnceLock::new();

    ICON.get_or_init(|| {
        let icon = image::load_from_memory(include_bytes!("../icons/128x128@2x.png"))
            .ok()?
            .into_rgba8();
        let (width, height) = icon.dimensions();

        Some(tauri::image::Image::new_owned(
            icon.into_raw(),
            width,
            height,
        ))
    })
    .as_ref()
}

pub fn toggle_main_window_pin(app: &tauri::AppHandle, pinned: bool) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("main") {
        window.set_always_on_top(pinned)?;
    }

    Ok(())
}
