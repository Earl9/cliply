mod commands;
mod db;
mod desktop;
mod error;
#[cfg(windows)]
mod glass;
mod logger;
mod models;
#[cfg(windows)]
mod native_app;
#[cfg(windows)]
mod native_window;
mod platform;
mod runtime;
mod services;
mod shortcuts;
mod tray;
mod window_presentation;
#[cfg(windows)]
mod window_state;

#[cfg(all(windows, feature = "ui-preview"))]
pub fn preview_layout() -> Result<(), String> {
    native_app::live_preview::run()
}

#[cfg(windows)]
pub fn run() -> Result<(), String> {
    use runtime::{AppContext, AppEvent};
    use std::sync::Arc;
    let data_dir = runtime::default_data_dir().map_err(|error| error.to_string())?;
    let Some(_instance) =
        native_window::InstanceGuard::acquire(&data_dir).map_err(|error| error.to_string())?
    else {
        return Ok(());
    };
    let host = Arc::new(desktop::NativeHost::default());
    let (app, events) = AppContext::new(data_dir, host.clone());
    db::initialize_storage(&app).map_err(|error| error.to_string())?;
    let settings = commands::settings::get_cliply_settings(app.clone())?;
    services::settings_service::reconcile_startup_setting(&app);
    host.start(app.clone()).map_err(|error| error.to_string())?;
    struct HostShutdown(Arc<desktop::NativeHost>);
    impl Drop for HostShutdown {
        fn drop(&mut self) {
            self.0.shutdown();
        }
    }
    let _host_shutdown = HostShutdown(host.clone());
    shortcuts::register_default_shortcuts(&app).map_err(|error| error.to_string())?;
    platform::start_clipboard_listener(app.clone()).map_err(|error| error.to_string())?;
    struct ListenerShutdown;
    impl Drop for ListenerShutdown {
        fn drop(&mut self) {
            if let Err(error) = platform::stop_clipboard_listener() {
                eprintln!("无法停止剪贴板监听：{error}");
            }
        }
    }
    let _listener_shutdown = ListenerShutdown;
    let _sync_shutdown = services::sync_scheduler_service::start_auto_sync_scheduler(app.clone())
        .map_err(|error| error.to_string())?;
    services::blob_cleanup_service::start_blob_cleanup_task(app.clone());
    let maintenance_app = app.clone();
    std::thread::Builder::new()
        .name("cliply-startup-maintenance".into())
        .spawn(move || {
            match services::clipboard_service::enforce_history_retention(&maintenance_app) {
                Ok(cleanup) if cleanup.deleted_items > 0 => {
                    maintenance_app.publish(AppEvent::ClipboardItemsChanged)
                }
                Ok(_) => {}
                Err(error) => logger::error(&maintenance_app, "history_retention_failed", error),
            }
            services::blob_service::cleanup_clipboard_image_copies(std::time::Duration::from_secs(
                24 * 60 * 60,
            ));
        })
        .map_err(|error| error.to_string())?;
    logger::info(&app, "app_start", "CPUI native window starting");
    let state = native_app::CliplyApp::new(app, host, events, settings)?;
    let icon = cpui::Bitmap::from_png(include_bytes!("../icons/128x128.png"))
        .map_err(|error| error.to_string())?;
    let options = state.options().icon(icon);
    platform::remember_paste_target(None);
    cpui::run(options, state).map_err(|error| error.to_string())
}

#[cfg(not(windows))]
pub fn run() -> Result<(), String> {
    Err("当前 Cliply 原生宿主仅支持 Windows".into())
}
