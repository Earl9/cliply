use crate::models::update::{
    ModernUpdateDownloadProgress, ModernUpdateDownloadRequest, ModernUpdateDownloadResult,
};
use crate::{logger, platform};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
#[cfg(not(target_os = "windows"))]
use std::process::Command;
use std::sync::OnceLock;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const MODERN_INSTALLER_FILE_NAME: &str = "cliply-modern-installer.exe";

pub(crate) fn open_url(url: &str) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        platform::open_url(url).map_err(|error| std::io::Error::other(error.to_string()))
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(url).spawn().map(|_| ())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(url).spawn().map(|_| ())
    }
}

pub(crate) fn download_modern_update_installer_inner(
    app: &AppHandle,
    request: ModernUpdateDownloadRequest,
) -> Result<ModernUpdateDownloadResult, String> {
    let expected_sha256 = normalize_sha256(&request.sha256)?;
    let file_name = sanitize_installer_file_name(&request.file_name)?;
    let update_dir = std::env::temp_dir().join("Cliply").join("updates");
    fs::create_dir_all(&update_dir).map_err(|error| error.to_string())?;
    let output_path = update_dir.join(file_name);
    if output_path.exists() {
        fs::remove_file(&output_path).map_err(|error| error.to_string())?;
    }

    let response = update_download_agent()
        .get(&request.url)
        .call()
        .map_err(|_| "无法下载更新安装程序。请检查网络连接后重试。".to_string())?;
    let total_bytes = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok());
    let mut reader = response.into_reader();
    let mut file = File::create(&output_path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded_bytes = 0u64;

    loop {
        let bytes_read = reader
            .read(&mut buffer)
            .map_err(|error| error.to_string())?;
        if bytes_read == 0 {
            break;
        }
        file.write_all(&buffer[..bytes_read])
            .map_err(|error| error.to_string())?;
        hasher.update(&buffer[..bytes_read]);
        downloaded_bytes += bytes_read as u64;
        let _ = app.emit(
            "modern-update-download-progress",
            ModernUpdateDownloadProgress {
                downloaded_bytes,
                total_bytes,
            },
        );
    }
    file.flush().map_err(|error| error.to_string())?;

    let actual_sha256 = format!("{:x}", hasher.finalize());
    if actual_sha256 != expected_sha256 {
        let _ = fs::remove_file(&output_path);
        logger::error(
            app,
            "update_modern_installer_checksum_failed",
            format!(
                "expected_sha256={} actual_sha256={}",
                sanitize_log_value(&expected_sha256),
                sanitize_log_value(&actual_sha256)
            ),
        );
        return Err("更新包校验失败".to_string());
    }

    Ok(ModernUpdateDownloadResult {
        path: output_path.to_string_lossy().to_string(),
        sha256: actual_sha256,
        size_bytes: downloaded_bytes,
    })
}

pub(crate) fn is_downloaded_modern_installer_path(path: &Path) -> bool {
    let update_dir = std::env::temp_dir().join("Cliply").join("updates");
    let Ok(canonical_path) = path.canonicalize() else {
        return false;
    };
    let Ok(canonical_update_dir) = update_dir.canonicalize() else {
        return false;
    };
    canonical_path.starts_with(canonical_update_dir)
        && canonical_path
            .file_name()
            .and_then(|name| name.to_str())
            .map(|name| name.to_ascii_lowercase().ends_with("-modern-installer.exe"))
            .unwrap_or(false)
}

fn normalize_sha256(value: &str) -> Result<String, String> {
    let normalized = value.trim().to_ascii_lowercase();
    if normalized.len() == 64
        && normalized
            .chars()
            .all(|character| character.is_ascii_hexdigit())
    {
        Ok(normalized)
    } else {
        Err("更新清单中的 SHA-256 无效".to_string())
    }
}

fn sanitize_installer_file_name(value: &str) -> Result<String, String> {
    let file_name = Path::new(value)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(MODERN_INSTALLER_FILE_NAME);
    if !file_name.to_ascii_lowercase().ends_with(".exe") {
        return Err("更新安装程序文件名无效".to_string());
    }
    if !file_name
        .to_ascii_lowercase()
        .ends_with("-modern-installer.exe")
    {
        return Err("更新清单中的安装程序类型不受支持".to_string());
    }
    let sanitized: String = file_name
        .chars()
        .filter(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_')
        })
        .take(160)
        .collect();
    if sanitized.is_empty() {
        Ok(MODERN_INSTALLER_FILE_NAME.to_string())
    } else {
        Ok(sanitized)
    }
}

pub(crate) fn sanitize_log_value(value: &str) -> String {
    value
        .chars()
        .filter(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_')
        })
        .take(64)
        .collect()
}

#[cfg(target_os = "windows")]
pub(crate) fn spawn_modern_installer(path: &Path, args: &[String]) -> std::io::Result<()> {
    use std::ffi::OsString;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let operation = wide_null("runas");
    let file = wide_null_os(path.as_os_str());
    let parameters = wide_null_os(&OsString::from(
        args.iter()
            .map(|arg| quote_windows_arg(arg))
            .collect::<Vec<_>>()
            .join(" "),
    ));
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut() as HWND,
            operation.as_ptr(),
            file.as_ptr(),
            parameters.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;

    if result > 32 {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "无法以管理员权限启动安装程序，错误代码：{result}"
        )))
    }
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn spawn_modern_installer(path: &Path, args: &[String]) -> std::io::Result<()> {
    Command::new(path).args(args).spawn().map(|_| ())
}

#[cfg(target_os = "windows")]
fn quote_windows_arg(value: &str) -> String {
    if value.is_empty() {
        return "\"\"".to_string();
    }
    if !value
        .chars()
        .any(|character| character.is_whitespace() || character == '"')
    {
        return value.to_string();
    }

    let mut quoted = String::from("\"");
    let mut backslashes = 0usize;
    for character in value.chars() {
        if character == '\\' {
            backslashes += 1;
            continue;
        }
        if character == '"' {
            quoted.push_str(&"\\".repeat(backslashes * 2 + 1));
            quoted.push('"');
            backslashes = 0;
            continue;
        }
        quoted.push_str(&"\\".repeat(backslashes));
        backslashes = 0;
        quoted.push(character);
    }
    quoted.push_str(&"\\".repeat(backslashes * 2));
    quoted.push('"');
    quoted
}

#[cfg(target_os = "windows")]
fn wide_null(value: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(value)
        .encode_wide()
        .chain(Some(0))
        .collect()
}

#[cfg(target_os = "windows")]
fn wide_null_os(value: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    value.encode_wide().chain(Some(0)).collect()
}

/// D3：更新清单检查复用同一个 Agent（保留原有 30s 超时语义）。
pub(crate) fn update_manifest_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(30))
            .build()
    })
}

/// D3：安装包下载复用同一个 Agent（保留原有 120s 超时语义）。
fn update_download_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(120))
            .build()
    })
}
