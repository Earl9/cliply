//! 与界面框架无关的应用上下文和后台通知。

use crate::error::CliplyError;
use crate::models::settings::CliplySettings;
use crate::models::update::ModernUpdateDownloadProgress;
use crate::window_presentation::WindowPresentation;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, RwLock};

#[derive(Debug)]
pub enum AppEvent {
    ClipboardItemsChanged,
    SettingsChanged(Box<CliplySettings>),
    RemoteSyncStatusChanged,
    UpdateDownloadProgress(ModernUpdateDownloadProgress),
    Error(String),
    Action(UiAction),
}

#[derive(Debug, Clone, Copy)]
pub enum UiAction {
    ToggleWindow,
    ShowDefault,
    ShowQuick,
    ShowManager,
    OpenSettings,
    OpenAbout,
    ClearHistory,
    ToggleMonitoring,
    Quit,
}

/// 操作系统集成由桌面宿主实现，服务层只依赖这些必要能力。
pub trait DesktopHost: Send + Sync {
    fn main_window_handle(&self) -> Option<isize>;
    fn presentation(&self) -> WindowPresentation;
    fn hide_window(&self) -> Result<(), CliplyError>;
    fn register_shortcut(&self, shortcut: &str) -> Result<(), CliplyError>;
    fn probe_shortcut(&self, shortcut: &str) -> Result<(), CliplyError>;
    fn unregister_shortcut(&self, shortcut: &str) -> Result<(), CliplyError>;
    fn is_shortcut_registered(&self, shortcut: &str) -> bool;
    fn unregister_all_shortcuts(&self) -> Result<(), CliplyError>;
    fn refresh_tray(&self, paused: bool) -> Result<(), CliplyError>;
    /// 隐藏窗口也必须处理应用事件，不能只等待可见窗口的系统重绘。
    fn wake_hidden_window(&self) {}
}

type WakeCallback = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone)]
pub struct AppContext {
    inner: Arc<AppContextInner>,
}

struct AppContextInner {
    data_dir: PathBuf,
    events: mpsc::Sender<AppEvent>,
    wake: RwLock<Option<WakeCallback>>,
    host: Arc<dyn DesktopHost>,
}

impl AppContext {
    pub fn new(data_dir: PathBuf, host: Arc<dyn DesktopHost>) -> (Self, mpsc::Receiver<AppEvent>) {
        let (events, receiver) = mpsc::channel();
        let app = Self {
            inner: Arc::new(AppContextInner {
                data_dir,
                events,
                wake: RwLock::new(None),
                host,
            }),
        };
        (app, receiver)
    }

    pub fn data_dir(&self) -> &Path {
        &self.inner.data_dir
    }

    pub fn host(&self) -> &dyn DesktopHost {
        self.inner.host.as_ref()
    }

    pub fn set_waker(&self, wake: impl Fn() + Send + Sync + 'static) {
        *self
            .inner
            .wake
            .write()
            .unwrap_or_else(|error| error.into_inner()) = Some(Arc::new(wake));
    }

    pub fn publish(&self, event: AppEvent) {
        // 接收端随应用退出而释放，此后不再请求界面刷新。
        if self.inner.events.send(event).is_err() {
            return;
        }
        self.wake();
    }

    pub fn wake(&self) {
        let wake = self
            .inner
            .wake
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        if let Some(wake) = wake {
            wake();
        }
        self.inner.host.wake_hidden_window();
    }
}

pub fn default_data_dir() -> Result<PathBuf, CliplyError> {
    if let Some(path) = std::env::var_os("CLIPLY_DATA_DIR") {
        return Ok(PathBuf::from(path));
    }
    dirs::data_dir()
        .map(|path| path.join("com.cliply.app"))
        .ok_or_else(|| CliplyError::StorageUnavailable("无法确定应用数据目录".into()))
}
