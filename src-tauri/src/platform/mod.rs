pub mod linux;
pub mod macos;
pub mod secure_storage;
pub mod theme_adapter;
pub mod windows;

use crate::error::CliplyError;
use crate::models::clipboard_item::ClipboardItemType;
use crate::runtime::AppContext;

#[derive(Debug, Clone)]
pub struct ClipboardSnapshot {
    pub primary_type: ClipboardItemType,
    pub text: Option<String>,
    #[allow(dead_code)]
    pub html: Option<String>,
    pub image: Option<ImageSnapshot>,
    pub formats: Vec<ClipboardFormatSnapshot>,
    pub source_app: Option<String>,
    pub source_window: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ImageSnapshot {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
    pub mime_type: String,
    pub extension: String,
}

#[derive(Debug, Clone)]
pub struct ClipboardFormatSnapshot {
    pub format_name: String,
    pub mime_type: Option<String>,
    pub data_kind: String,
}

#[derive(Debug, Clone)]
pub struct ClipboardWritePayload {
    pub text: Option<String>,
    pub html: Option<String>,
    pub image_path: Option<String>,
    /// Additionally publish the image as a real file (CF_HDROP) and its
    /// absolute path as CF_UNICODETEXT so terminals and CLI tools (which only
    /// read text) can paste image items.
    pub image_file_fallback: bool,
}

#[derive(Debug, Clone)]
pub struct ForegroundAppInfo {
    pub app_name: String,
    pub window_title: Option<String>,
}

/// 固定本次粘贴的窗口身份，避免后续唤起覆盖目标或句柄被其他进程复用。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasteTarget {
    pub window: isize,
    pub process: u32,
    pub thread: u32,
}

pub fn paste_target_error() -> CliplyError {
    CliplyError::PlatformUnavailable("原粘贴窗口不可用或未获得焦点".into())
}

#[allow(dead_code)]
pub trait ClipboardPlatform {
    fn start_listening(&self) -> Result<(), CliplyError>;
    fn stop_listening(&self) -> Result<(), CliplyError>;
    fn read_clipboard(&self) -> Result<ClipboardSnapshot, CliplyError>;
    fn write_clipboard(&self, item: ClipboardWritePayload) -> Result<(), CliplyError>;
    fn paste_to_foreground(&self) -> Result<(), CliplyError>;
    fn get_foreground_app(&self) -> Result<Option<ForegroundAppInfo>, CliplyError>;
}

pub fn start_clipboard_listener(app: AppContext) -> Result<(), CliplyError> {
    #[cfg(target_os = "windows")]
    {
        windows::clipboard_listener::start_listener(app)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
        Ok(())
    }
}

pub fn stop_clipboard_listener() -> Result<(), CliplyError> {
    #[cfg(target_os = "windows")]
    {
        windows::clipboard_listener::stop_listener()
    }

    #[cfg(not(target_os = "windows"))]
    {
        Ok(())
    }
}

pub fn read_current_clipboard() -> Result<Option<ClipboardSnapshot>, CliplyError> {
    #[cfg(target_os = "windows")]
    {
        windows::clipboard_reader::read_current_snapshot()
    }

    #[cfg(not(target_os = "windows"))]
    {
        Ok(None)
    }
}

pub fn get_foreground_app() -> Option<ForegroundAppInfo> {
    #[cfg(target_os = "windows")]
    {
        windows::foreground_window::current_foreground_app()
    }

    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

pub fn write_clipboard_payload(
    payload: ClipboardWritePayload,
    owner_window: Option<isize>,
) -> Result<(), CliplyError> {
    #[cfg(target_os = "windows")]
    {
        windows::clipboard_writer::write_payload(payload, owner_window)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = payload;
        let _ = owner_window;
        Ok(())
    }
}

pub fn paste_to_target(target: PasteTarget) -> Result<(), CliplyError> {
    #[cfg(target_os = "windows")]
    {
        windows::foreground_window::ensure_foreground(target)?;
        windows::paste_simulator::simulate_ctrl_v()
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = target;
        Err(paste_target_error())
    }
}

pub fn remember_paste_target(excluded_window: Option<isize>) {
    #[cfg(target_os = "windows")]
    {
        windows::foreground_window::remember_paste_target(excluded_window);
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = excluded_window;
    }
}

pub fn paste_target() -> Option<PasteTarget> {
    #[cfg(target_os = "windows")]
    {
        windows::foreground_window::paste_target()
    }

    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

pub fn restore_paste_target(target: PasteTarget) -> Result<(), CliplyError> {
    #[cfg(target_os = "windows")]
    {
        windows::foreground_window::restore_paste_target(target)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = target;
        Err(paste_target_error())
    }
}

pub fn set_launch_at_startup(enabled: bool, start_minimized: bool) -> Result<(), CliplyError> {
    #[cfg(target_os = "windows")]
    {
        windows::startup::set_launch_at_startup(enabled, start_minimized)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = enabled;
        let _ = start_minimized;
        Ok(())
    }
}

pub fn read_launch_at_startup() -> Result<Option<bool>, CliplyError> {
    #[cfg(target_os = "windows")]
    {
        windows::startup::read_launch_at_startup()
    }

    #[cfg(not(target_os = "windows"))]
    {
        Ok(None)
    }
}

pub fn read_install_dir_from_registry() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        windows::read_install_dir_from_registry()
    }

    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

pub fn open_url(url: &str) -> Result<(), CliplyError> {
    #[cfg(target_os = "windows")]
    {
        windows::open_url(url)
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|error| CliplyError::PlatformUnavailable(error.to_string()))
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|error| CliplyError::PlatformUnavailable(error.to_string()))
    }
}
