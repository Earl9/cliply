use crate::logger;
use crate::runtime::AppContext;
use crate::services::database_service;
use rusqlite::{params, OptionalExtension};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Default)]
pub(crate) struct DebugDatabaseDiagnostics {
    pub(crate) history_count: i64,
    pub(crate) last_synced_at: Option<String>,
    pub(crate) last_sync_status: Option<String>,
    pub(crate) last_sync_error: Option<String>,
}

pub(crate) fn read_database_diagnostics(
    app: &AppContext,
) -> Result<DebugDatabaseDiagnostics, String> {
    let connection = database_service::acquire(app).map_err(|error| error.to_string())?;
    let history_count = connection
        .query_row(
            "SELECT COUNT(*)
             FROM clipboard_items
             WHERE is_deleted = 0 AND deleted_at IS NULL",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);
    Ok(DebugDatabaseDiagnostics {
        history_count,
        last_synced_at: get_sync_state_value(&connection, "remote_sync_last_synced_at")?,
        last_sync_status: get_sync_state_value(&connection, "remote_sync_last_status")?,
        last_sync_error: get_sync_state_value(&connection, "remote_sync_last_error")?
            .filter(|value| !value.trim().is_empty()),
    })
}

fn get_sync_state_value(
    connection: &rusqlite::Connection,
    key: &str,
) -> Result<Option<String>, String> {
    connection
        .query_row(
            "SELECT value FROM sync_state WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())
}

pub(crate) fn read_recent_error(log_path: &Path) -> Option<String> {
    // Only inspect the log tail; the file can be megabytes of history and the
    // caller just wants the most recent ERROR line.
    const TAIL_BYTES: u64 = 64 * 1024;

    let mut file = File::open(log_path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(TAIL_BYTES);
    std::io::Seek::seek(&mut file, std::io::SeekFrom::Start(start)).ok()?;
    let mut tail = String::new();
    file.read_to_string(&mut tail).ok()?;

    let mut lines = tail.lines();
    if start > 0 {
        // Drop the first line: it is almost certainly truncated mid-line.
        lines.next();
    }
    lines
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .find(|line| line.contains(" ERROR "))
        .map(redact_diagnostic_message)
}

pub(crate) fn redact_diagnostic_message(message: &str) -> String {
    logger::sanitize_diagnostic_message(message)
        .chars()
        .take(500)
        .collect()
}

pub(crate) fn data_dir_from_paths(log_path: &Path, database_path: &Path) -> PathBuf {
    log_path.parent().map(Path::to_path_buf).unwrap_or_else(|| {
        database_path
            .parent()
            .unwrap_or(database_path)
            .to_path_buf()
    })
}

pub(crate) fn open_directory(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        Command::new("explorer")
            .arg(path)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(path).spawn().map(|_| ())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(path).spawn().map(|_| ())
    }
}
