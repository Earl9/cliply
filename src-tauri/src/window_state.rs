//! 窗口布局独立保存在用户数据目录，更新程序文件不会覆盖它。

use crate::error::CliplyError;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows_sys::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};

const FILE_NAME: &str = "window-state.json";
const VERSION: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct WindowState {
    pub quick: Option<SavedWindow>,
    pub manager: Option<SavedWindow>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct SavedWindow {
    /// 逻辑像素尺寸，恢复时按目标显示器的 DPI 换算。
    pub width: f64,
    pub height: f64,
    /// 普通窗口左上角的物理屏幕坐标，允许位于主显示器左侧。
    pub x: i32,
    pub y: i32,
    #[serde(default)]
    pub maximized: bool,
}

impl SavedWindow {
    fn valid(&self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
            && self.width <= 16_384.0
            && self.height <= 16_384.0
            && self.x.unsigned_abs() <= 10_000_000
            && self.y.unsigned_abs() <= 10_000_000
    }
}

#[derive(Deserialize)]
#[serde(default)]
struct StoredState {
    version: u32,
    quick: Option<serde_json::Value>,
    manager: Option<serde_json::Value>,
}

impl Default for StoredState {
    fn default() -> Self {
        Self {
            version: VERSION,
            quick: None,
            manager: None,
        }
    }
}

#[derive(Serialize)]
struct StateToWrite<'a> {
    version: u32,
    #[serde(flatten)]
    state: &'a WindowState,
}

impl WindowState {
    pub fn load(data_dir: &Path) -> Result<Self, CliplyError> {
        let bytes = match fs::read(data_dir.join(FILE_NAME)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error.into()),
        };
        let stored: StoredState = serde_json::from_slice(&bytes)
            .map_err(|_| CliplyError::StorageUnavailable("窗口状态文件格式无效".into()))?;
        if stored.version != VERSION {
            return Err(CliplyError::StorageUnavailable(
                "窗口状态文件版本不受支持".into(),
            ));
        }
        // 单个模式的数据损坏不应阻止另一个模式恢复；无效尺寸使用默认值。
        let valid_window = |value: Option<serde_json::Value>| {
            value
                .and_then(|value| serde_json::from_value::<SavedWindow>(value).ok())
                .filter(SavedWindow::valid)
        };
        Ok(Self {
            quick: valid_window(stored.quick),
            manager: valid_window(stored.manager),
        })
    }

    pub fn save(&self, data_dir: &Path) -> Result<(), CliplyError> {
        let valid = Self {
            quick: self.quick.clone().filter(SavedWindow::valid),
            manager: self.manager.clone().filter(SavedWindow::valid),
        };
        let bytes = serde_json::to_vec_pretty(&StateToWrite {
            version: VERSION,
            state: &valid,
        })
        .map_err(|_| CliplyError::StorageUnavailable("无法编码窗口状态".into()))?;
        fs::create_dir_all(data_dir)?;
        let temporary = data_dir.join(format!(".window-state-{}.tmp", uuid::Uuid::new_v4()));
        let target = data_dir.join(FILE_NAME);
        // 同目录写入、刷新并原子替换；更新强制退出进程也不会留下半份 JSON。
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let result = (|| -> Result<(), std::io::Error> {
            file.write_all(&bytes)?;
            file.write_all(b"\n")?;
            file.sync_all()?;
            drop(file);
            let source: Vec<u16> = temporary.as_os_str().encode_wide().chain([0]).collect();
            let destination: Vec<u16> = target.as_os_str().encode_wide().chain([0]).collect();
            if unsafe {
                MoveFileExW(
                    source.as_ptr(),
                    destination.as_ptr(),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                )
            } == 0
            {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        })();
        if let Err(error) = result {
            if let Err(cleanup) = fs::remove_file(&temporary) {
                if cleanup.kind() != ErrorKind::NotFound {
                    return Err(CliplyError::StorageUnavailable(format!(
                        "保存窗口状态失败：{error}；清理临时文件失败：{cleanup}"
                    )));
                }
            }
            return Err(error.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::PathBuf;

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let path = std::env::temp_dir()
                .join(format!("cliply-window-state-test-{}", uuid::Uuid::new_v4()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            assert_eq!(self.0.parent(), Some(std::env::temp_dir().as_path()));
            assert!(self
                .0
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("cliply-window-state-test-"));
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    fn saved(width: f64, height: f64) -> SavedWindow {
        SavedWindow {
            width,
            height,
            x: -1800,
            y: 120,
            maximized: false,
        }
    }

    #[test]
    fn both_modes_survive_reloading_and_atomic_replacement_without_touching_other_data() {
        let directory = TestDirectory::new();
        let settings = directory.0.join("settings.json");
        let database = directory.0.join("cliply.db");
        fs::write(&settings, b"synthetic settings").unwrap();
        fs::write(&database, b"synthetic database").unwrap();
        let mut state = WindowState {
            quick: Some(saved(460.0, 700.0)),
            manager: Some(saved(1280.0, 800.0)),
        };
        state.save(&directory.0).unwrap();
        assert_eq!(WindowState::load(&directory.0).unwrap(), state);
        state.manager.as_mut().unwrap().maximized = true;
        state.quick.as_mut().unwrap().width = 420.0;
        state.save(&directory.0).unwrap();
        assert_eq!(WindowState::load(&directory.0).unwrap(), state);
        let raw: serde_json::Value =
            serde_json::from_slice(&fs::read(directory.0.join(FILE_NAME)).unwrap()).unwrap();
        assert_eq!(raw["version"], VERSION);
        assert_eq!(fs::read(&settings).unwrap(), b"synthetic settings");
        assert_eq!(fs::read(&database).unwrap(), b"synthetic database");
        assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 3);
    }

    #[test]
    fn missing_file_defaults_and_corrupt_or_future_files_return_a_safe_error() {
        let directory = TestDirectory::new();
        assert_eq!(
            WindowState::load(&directory.0).unwrap(),
            WindowState::default()
        );
        for bytes in [b"{private broken content".as_slice(), br#"{"version":9}"#] {
            fs::write(directory.0.join(FILE_NAME), bytes).unwrap();
            let error = WindowState::load(&directory.0).unwrap_err().to_string();
            assert!(error.contains("窗口状态文件"));
            assert!(!error.contains("private"));
        }
    }

    #[test]
    fn failed_replacement_keeps_the_previous_file_and_removes_the_temporary_file() {
        let directory = TestDirectory::new();
        let initial = WindowState {
            quick: Some(saved(400.0, 600.0)),
            manager: None,
        };
        initial.save(&directory.0).unwrap();
        let locked = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(directory.0.join(FILE_NAME))
            .unwrap();
        let changed = WindowState {
            quick: Some(saved(480.0, 700.0)),
            manager: None,
        };
        assert!(changed.save(&directory.0).is_err());
        drop(locked);
        assert_eq!(WindowState::load(&directory.0).unwrap(), initial);
        assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 1);
    }

    #[test]
    fn invalid_mode_does_not_discard_the_other_window() {
        let directory = TestDirectory::new();
        let manager = saved(1200.0, 760.0);
        for quick in [
            serde_json::json!({"width": 0, "height": 500, "x": 0, "y": 0}),
            serde_json::json!({"width": 400, "height": 16385, "x": 0, "y": 0}),
            serde_json::json!({"width": 400, "height": 500, "x": i32::MIN, "y": 0}),
            serde_json::json!({"width": "invalid", "height": 500, "x": 0, "y": 0}),
        ] {
            fs::write(
                directory.0.join(FILE_NAME),
                serde_json::to_vec(&serde_json::json!({
                    "version": VERSION, "quick": quick, "manager": manager
                }))
                .unwrap(),
            )
            .unwrap();
            let state = WindowState::load(&directory.0).unwrap();
            assert!(state.quick.is_none());
            assert_eq!(state.manager.as_ref(), Some(&manager));
        }
        let state = WindowState {
            quick: Some(saved(f64::NAN, 500.0)),
            manager: Some(manager.clone()),
        };
        state.save(&directory.0).unwrap();
        let restored = WindowState::load(&directory.0).unwrap();
        assert!(restored.quick.is_none());
        assert_eq!(restored.manager, Some(manager));
    }
}
