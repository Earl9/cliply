use crate::models::update::{
    ModernUpdateDownloadProgress, ModernUpdateDownloadRequest, ModernUpdateDownloadResult,
};
use crate::platform;
use crate::runtime::AppContext;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
#[cfg(not(target_os = "windows"))]
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

const MODERN_INSTALLER_FILE_NAME: &str = "cliply-modern-installer.exe";

// The installer and updater deliberately use the exact same lexical path policy.
#[path = "../../../apps/cliply-installer/src-tauri/src/install_path.rs"]
mod install_path;
pub(crate) use install_path::validate_install_dir;

mod signature;
use signature::PublisherSignature;

struct InstallerIntegrity {
    sha256: String,
    publisher: PublisherSignature,
}

#[derive(Default)]
struct DownloadSession {
    verified: Mutex<HashMap<PathBuf, VerifiedInstaller>>,
}

struct VerifiedInstaller {
    file: File,
    sha256: String,
    // Prevent ancestor renames/junction substitutions as well as file replacement.
    _directories: Vec<File>,
}

fn download_session() -> &'static DownloadSession {
    static SESSION: OnceLock<DownloadSession> = OnceLock::new();
    SESSION.get_or_init(DownloadSession::default)
}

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
    app: &AppContext,
    request: ModernUpdateDownloadRequest,
) -> Result<ModernUpdateDownloadResult, String> {
    let integrity = InstallerIntegrity {
        sha256: normalize_sha256(&request.sha256)?,
        publisher: PublisherSignature::trusted(&request.signature)?,
    };
    let file_name = sanitize_installer_file_name(&request.file_name)?;
    let response = update_download_agent()
        .get(&request.url)
        .call()
        .map_err(|_| "无法下载更新安装程序。请检查网络连接后重试。".to_string())?;
    let total_bytes = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok());
    download_session().receive(
        &std::env::temp_dir(),
        &file_name,
        integrity,
        response.into_reader(),
        total_bytes,
        |downloaded_bytes| {
            app.publish(crate::runtime::AppEvent::UpdateDownloadProgress(
                ModernUpdateDownloadProgress {
                    downloaded_bytes,
                    total_bytes,
                },
            ));
        },
    )
}

impl DownloadSession {
    fn receive(
        &self,
        root: &Path,
        file_name: &str,
        integrity: InstallerIntegrity,
        mut reader: impl Read,
        expected_size: Option<u64>,
        mut progress: impl FnMut(u64),
    ) -> Result<ModernUpdateDownloadResult, String> {
        let expected_sha256 = normalize_sha256(&integrity.sha256)?;
        let file_name = sanitize_installer_file_name(file_name)?;
        let root = root.canonicalize().map_err(|error| error.to_string())?;
        // create_dir + create_new: no overwrite or shared filename between requests.
        let directory = root.join(format!("cliply-update-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&directory).map_err(|error| error.to_string())?;
        let path = directory.join(file_name);
        let result = (|| {
            let directories = lock_directories(&directory)?;
            let mut options = OpenOptions::new();
            options.create_new(true).read(true).write(true);
            #[cfg(windows)]
            {
                use std::os::windows::fs::OpenOptionsExt;
                options.share_mode(0);
            }
            let mut file = options.open(&path).map_err(|error| error.to_string())?;
            let mut bytes = 0u64;
            let mut buffer = [0u8; 64 * 1024];
            loop {
                let count = reader
                    .read(&mut buffer)
                    .map_err(|error| error.to_string())?;
                if count == 0 {
                    break;
                }
                file.write_all(&buffer[..count])
                    .map_err(|error| error.to_string())?;
                bytes += count as u64;
                progress(bytes);
            }
            file.sync_all().map_err(|error| error.to_string())?;
            if expected_size.is_some_and(|size| size != bytes) {
                return Err("更新包下载不完整".to_string());
            }
            // Close the writer before acquiring READ-only sharing. Any swap in this
            // transition is detected by hashing the newly locked file, not the stream.
            drop(file);
            let mut locked = open_locked_installer(&path)?;
            verify_checksum(&mut locked, &expected_sha256)?;
            integrity.publisher.verify(&mut locked)?;
            let result = ModernUpdateDownloadResult {
                path: path.to_string_lossy().into_owned(),
                sha256: expected_sha256.clone(),
                size_bytes: bytes,
            };
            self.verified.lock().map_err(|_| "更新会话不可用")?.insert(
                path.clone(),
                VerifiedInstaller {
                    file: locked,
                    sha256: expected_sha256,
                    _directories: directories,
                },
            );
            Ok(result)
        })();
        if result.is_err() {
            // Only our unique file/directory; never recursively clean a shared temp path.
            let _ = fs::remove_file(&path);
            let _ = fs::remove_dir(&directory);
        }
        result
    }

    fn launch_with(
        &self,
        path: &Path,
        args: &[String],
        spawn: impl FnOnce(&Path, &[String]) -> std::io::Result<()>,
    ) -> Result<(), String> {
        // Exact session key, not canonicalized caller input or a filename/directory allowlist.
        validate_install_dir(path.to_str().ok_or("更新安装程序路径无效")?)?;
        if args.iter().any(|arg| arg.contains('\0')) {
            return Err("更新安装参数无效".into());
        }
        let mut verified = self.verified.lock().map_err(|_| "更新会话不可用")?;
        let record = verified
            .get_mut(path)
            .ok_or("更新安装程序不是本次会话已校验的下载")?;
        if let Err(error) = verify_checksum(&mut record.file, &record.sha256) {
            verified.remove(path);
            return Err(error);
        }
        // Retain registration and all locks on launch failure (including UAC cancellation).
        // Remove only after synchronous confirmation of process creation.
        spawn(path, args).map_err(|error| error.to_string())?;
        verified.remove(path);
        Ok(())
    }
}

fn open_locked_installer(path: &Path) -> Result<File, String> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ only: deny existing/new writers and DELETE/rename handles.
        options.share_mode(1).custom_flags(0x00200000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let file = options.open(path).map_err(|error| error.to_string())?;
    let metadata = file.metadata().map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err("更新安装程序不是普通文件".to_string());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return Err("更新安装程序不能是重解析点".to_string());
        }
    }
    Ok(file)
}

fn lock_directories(directory: &Path) -> Result<Vec<File>, String> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
        let mut locks = Vec::new();
        // Root first; no mutable ancestor can be exchanged while later locks are acquired.
        for path in directory.ancestors().collect::<Vec<_>>().into_iter().rev() {
            let file = OpenOptions::new()
                .read(true)
                .share_mode(3)
                .custom_flags(0x02000000 | 0x00200000)
                .open(path)
                .map_err(|error| error.to_string())?;
            let metadata = file.metadata().map_err(|error| error.to_string())?;
            if !metadata.is_dir() || metadata.file_attributes() & 0x400 != 0 {
                return Err("更新目录不能包含重解析点".to_string());
            }
            locks.push(file);
        }
        Ok(locks)
    }
    #[cfg(not(windows))]
    {
        let _ = directory;
        Err("安全更新安装仅支持 Windows".to_string())
    }
}

fn verify_checksum(file: &mut File, expected: &str) -> Result<(), String> {
    file.seek(SeekFrom::Start(0))
        .map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    if format!("{:x}", hasher.finalize()) != expected {
        return Err("更新包校验失败，请重新下载".to_string());
    }
    Ok(())
}

pub(crate) fn launch_verified_modern_installer(path: &Path, args: &[String]) -> Result<(), String> {
    // Only publisher-authenticated bytes registered by this process can reach the launcher.
    download_session().launch_with(path, args, spawn_modern_installer)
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
fn spawn_modern_installer(path: &Path, args: &[String]) -> std::io::Result<()> {
    use std::ffi::OsString;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let operation = wide_null("runas");
    let file = wide_null_os(path.as_os_str());
    let parameters = wide_null_os(&OsString::from(
        args.iter()
            .map(|arg| quote_windows_arg(arg))
            .collect::<Vec<_>>()
            .join(" "),
    ));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: operation.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: parameters.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    if info.hProcess.is_null() {
        return Err(std::io::Error::other("安装器未返回已创建的进程句柄"));
    }
    unsafe {
        CloseHandle(info.hProcess);
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn spawn_modern_installer(_path: &Path, _args: &[String]) -> std::io::Result<()> {
    Err(std::io::Error::other("安全更新安装仅支持 Windows"))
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

#[cfg(test)]
mod tests;
