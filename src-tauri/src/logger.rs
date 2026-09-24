use crate::error::CliplyError;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Manager};
use time::OffsetDateTime;

const LOG_FILE_NAME: &str = "cliply.log";
const LOG_ROTATED_FILE_NAME: &str = "cliply.log.old";
// Rotate before the log grows unbounded (the previous generation is kept once).
const LOG_MAX_BYTES: u64 = 5 * 1024 * 1024;

/// D2：日志级别门限。
///
/// 低于门限的调用在碰任何文件系统 API 之前就返回——原先每次 `info()` 都要
/// 重新解析 app data 路径、`create_dir_all`、`metadata` 判大小再开关一次文件，
/// 这些系统调用在同步/剪贴板热路径上被反复触发。默认 INFO，
/// 可用 `CLIPLY_LOG_LEVEL=error` 把 INFO 全部挡掉（现场排障时可临时开启）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum LogLevel {
    // 数值越大级别越高：门限比较统一用 `level >= threshold`。
    Info = 0,
    Error = 1,
}
impl LogLevel {
    fn as_str(self) -> &'static str {
        match self {
            LogLevel::Error => "ERROR",
            LogLevel::Info => "INFO",
        }
    }
}

fn parse_min_level(raw: &str) -> LogLevel {
    match raw.trim().to_ascii_lowercase().as_str() {
        "error" | "err" | "0" => LogLevel::Error,
        _ => LogLevel::Info,
    }
}

static MIN_LOG_LEVEL: AtomicU8 = AtomicU8::new(LogLevel::Info as u8);
static MIN_LOG_LEVEL_INITIALIZED: OnceLock<()> = OnceLock::new();

fn min_level() -> LogLevel {
    MIN_LOG_LEVEL_INITIALIZED.get_or_init(|| {
        if let Ok(raw) = std::env::var("CLIPLY_LOG_LEVEL") {
            MIN_LOG_LEVEL.store(parse_min_level(&raw) as u8, Ordering::Relaxed);
        }
    });

    if MIN_LOG_LEVEL.load(Ordering::Relaxed) == LogLevel::Error as u8 {
        LogLevel::Error
    } else {
        LogLevel::Info
    }
}

/// 门限比较：`level` 高于或等于门限才写盘。
fn level_passes(level: LogLevel, threshold: LogLevel) -> bool {
    level >= threshold
}

fn level_enabled(level: LogLevel) -> bool {
    level_passes(level, min_level())
}

/// app data 目录只解析/创建一次，之后的每条日志都直接复用。
fn cached_log_dir(app: &AppHandle) -> Result<PathBuf, CliplyError> {
    static LOG_DIR: OnceLock<PathBuf> = OnceLock::new();

    if let Some(dir) = LOG_DIR.get() {
        return Ok(dir.clone());
    }

    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))?;
    fs::create_dir_all(&app_data_dir)?;
    let _ = LOG_DIR.set(app_data_dir.clone());
    Ok(app_data_dir)
}

pub fn log_path(app: &AppHandle) -> Result<PathBuf, CliplyError> {
    Ok(cached_log_dir(app)?.join(LOG_FILE_NAME))
}

/// 打开中的日志文件：句柄、已写字节数（替代每条的 `metadata` 调用）。
struct LogSink {
    path: PathBuf,
    file: File,
    written_bytes: u64,
}

static LOG_SINK: Mutex<Option<LogSink>> = Mutex::new(None);

fn rotate_if_needed(path: &Path) {
    let Ok(metadata) = fs::metadata(path) else {
        return;
    };
    if metadata.len() < LOG_MAX_BYTES {
        return;
    }

    let rotated = path.with_file_name(LOG_ROTATED_FILE_NAME);
    let _ = fs::remove_file(&rotated);
    let _ = fs::rename(path, &rotated);
}

pub fn info(app: &AppHandle, event: &str, message: impl AsRef<str>) {
    write(app, LogLevel::Info, event, message.as_ref());
}

pub fn error(app: &AppHandle, event: &str, error: impl std::fmt::Display) {
    write(app, LogLevel::Error, event, &error.to_string());
}

pub(crate) fn sanitize_diagnostic_message(message: &str) -> String {
    sanitize_message(message)
}

fn write(app: &AppHandle, level: LogLevel, event: &str, message: &str) {
    // 门限在文件系统之前生效：被挡掉的日志不产生任何 IO。
    if !level_enabled(level) {
        return;
    }

    let Ok(path) = log_path(app) else {
        return;
    };

    let timestamp = OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "unknown-time".to_string());
    let message = sanitize_message(message);
    let line = format!("{timestamp} {} {event} {message}\n", level.as_str());

    let Ok(mut sink_slot) = LOG_SINK.lock() else {
        return;
    };

    let needs_open = match sink_slot.as_ref() {
        Some(sink) => sink.path != path,
        None => true,
    };

    if needs_open {
        // 换文件（或首次写入）时才做轮转检查与 open；旧句柄在这里释放。
        *sink_slot = None;
        rotate_if_needed(&path);
        let Ok(file) = OpenOptions::new().create(true).append(true).open(&path) else {
            return;
        };
        let written_bytes = file.metadata().map(|metadata| metadata.len()).unwrap_or(0);
        *sink_slot = Some(LogSink {
            path: path.clone(),
            file,
            written_bytes,
        });
    }

    let Some(sink) = sink_slot.as_mut() else {
        return;
    };

    if sink.file.write_all(line.as_bytes()).is_err() {
        // 句柄失效时丢弃它，下一条日志会重新打开。
        *sink_slot = None;
        return;
    }

    sink.written_bytes += line.len() as u64;
    if sink.written_bytes >= LOG_MAX_BYTES {
        // 达到上限：关闭句柄，下一条日志触发轮转。
        *sink_slot = None;
    }
}

fn sanitize_message(message: &str) -> String {
    let compact = message
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");

    let compact = if contains_sensitive_field(&compact) {
        "[redacted sensitive fields]".to_string()
    } else {
        redact_large_secret_like_tokens(&compact)
    };

    compact.chars().take(600).collect()
}

fn contains_sensitive_field(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    [
        "authorization",
        "bearer ",
        "password",
        "passwd",
        "private key",
        "private_key",
        "privatekey",
        "secret_access_key",
        "secretaccesskey",
        "access_token",
        "refresh_token",
        "data_text",
        "preview_text",
        "normalized_text",
        "payload_json",
        "encrypted_payload",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn redact_large_secret_like_tokens(message: &str) -> String {
    message
        .split_whitespace()
        .map(|token| {
            if is_probable_secret_blob(token) {
                "[redacted-large-token]"
            } else {
                token
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_probable_secret_blob(token: &str) -> bool {
    token.len() >= 96
        && token.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '/' | '=' | '-' | '_')
        })
}

#[cfg(test)]
mod tests {
    use super::{
        level_enabled, level_passes, parse_min_level, sanitize_diagnostic_message, LogLevel,
        LOG_MAX_BYTES,
    };

    #[test]
    fn log_level_threshold_drops_lower_levels_before_touching_the_filesystem() {
        assert_eq!(parse_min_level("error"), LogLevel::Error);
        assert_eq!(parse_min_level("ERROR "), LogLevel::Error);
        assert_eq!(parse_min_level("info"), LogLevel::Info);
        assert_eq!(parse_min_level("nonsense"), LogLevel::Info);

        // 门限为 Error 时 INFO 直接被挡下（不会走到任何文件系统调用）。
        assert!(!level_passes(LogLevel::Info, LogLevel::Error));
        assert!(level_passes(LogLevel::Error, LogLevel::Error));
        // 默认门限 Info 时两条都放行。
        assert!(level_passes(LogLevel::Info, LogLevel::Info));
        assert!(level_passes(LogLevel::Error, LogLevel::Info));
        // 直接调用真实实现：默认（无 CLIPLY_LOG_LEVEL）时 INFO 必须放行，
        // 否则启动日志会被静默吞掉。
        assert!(level_enabled(LogLevel::Info));
        assert!(level_enabled(LogLevel::Error));
    }

    #[test]
    fn rotation_budget_is_five_megabytes() {
        assert_eq!(LOG_MAX_BYTES, 5 * 1024 * 1024);
    }

    #[test]
    fn redacts_sensitive_field_messages() {
        for message in [
            "password=hunter2",
            "Authorization: Bearer secret-token",
            r#"{"data_text":"clipboard body"}"#,
            r#"{"preview_text":"clipboard preview"}"#,
            r#"{"normalized_text":"clipboard body"}"#,
            r#"{"payload_json":"event body"}"#,
            r#"{"encrypted_payload":"ciphertext"}"#,
            "-----BEGIN PRIVATE KEY-----",
        ] {
            assert_eq!(
                sanitize_diagnostic_message(message),
                "[redacted sensitive fields]"
            );
        }
    }

    #[test]
    fn redacts_large_secret_like_tokens() {
        let token = "A".repeat(120);
        assert_eq!(
            sanitize_diagnostic_message(&format!("upload failed token={token}")),
            "upload failed [redacted-large-token]"
        );
    }

    #[test]
    fn keeps_operational_messages() {
        assert_eq!(
            sanitize_diagnostic_message("exported=1 imported=2 skipped=0"),
            "exported=1 imported=2 skipped=0"
        );
    }
}
