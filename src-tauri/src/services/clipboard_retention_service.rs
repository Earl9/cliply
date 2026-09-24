use crate::error::CliplyError;
use crate::models::settings::CliplySettings;
use crate::services::{sync_blob_service, sync_service};
use rusqlite::{params, Connection};
use std::sync::atomic::{AtomicI64, Ordering};
use time::{Duration, OffsetDateTime};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RetentionCleanupResult {
    pub deleted_items: usize,
}

// Retention scans the whole table; running it on every single copy is wasted
// work, so ingest paths only re-run it after this interval. Explicit callers
// (startup, settings change) bypass the throttle.
const RETENTION_MIN_INTERVAL_SECS: i64 = 300;
static LAST_RETENTION_AT: AtomicI64 = AtomicI64::new(0);

pub(crate) fn maybe_enforce_history_retention(
    connection: &mut Connection,
    settings: &CliplySettings,
) -> Result<RetentionCleanupResult, CliplyError> {
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let last = LAST_RETENTION_AT.load(Ordering::Relaxed);
    if now.saturating_sub(last) < RETENTION_MIN_INTERVAL_SECS {
        return Ok(RetentionCleanupResult::default());
    }

    enforce_history_retention_for_connection(connection, settings)
}

pub(crate) fn enforce_history_retention_for_connection(
    connection: &mut Connection,
    settings: &CliplySettings,
) -> Result<RetentionCleanupResult, CliplyError> {
    LAST_RETENTION_AT.store(
        OffsetDateTime::now_utc().unix_timestamp(),
        Ordering::Relaxed,
    );
    let now = current_timestamp()?;
    let auto_delete_before = if settings.auto_delete_days == 0 {
        None
    } else {
        let cutoff = OffsetDateTime::now_utc() - Duration::days(settings.auto_delete_days as i64);
        Some(format_timestamp(cutoff)?)
    };
    let policy = HistoryRetentionPolicy {
        max_history_items: settings.max_history_items,
        auto_delete_before,
        updated_at: now,
    };

    apply_history_retention_policy(connection, &policy)
}

pub(crate) fn apply_history_retention_policy(
    connection: &mut Connection,
    policy: &HistoryRetentionPolicy,
) -> Result<RetentionCleanupResult, CliplyError> {
    let transaction = connection.transaction()?;
    let mut item_ids: Vec<String> = Vec::new();

    if let Some(auto_delete_before) = policy.auto_delete_before.as_deref() {
        let mut statement = transaction.prepare(
            "SELECT id
             FROM clipboard_items
             WHERE is_deleted = 0
               AND deleted_at IS NULL
               AND is_pinned = 0
               AND datetime(copied_at) < datetime(?1)",
        )?;
        let rows =
            statement.query_map(params![auto_delete_before], |row| row.get::<_, String>(0))?;
        for row in rows {
            item_ids.push(row?);
        }
    }

    if policy.max_history_items > 0 {
        let mut statement = transaction.prepare(
            "SELECT id
             FROM clipboard_items
             WHERE is_deleted = 0
               AND deleted_at IS NULL
               AND is_pinned = 0
             ORDER BY datetime(copied_at) DESC, copied_at DESC, id DESC
             LIMIT -1 OFFSET ?1",
        )?;
        let rows = statement.query_map(params![i64::from(policy.max_history_items)], |row| {
            row.get::<_, String>(0)
        })?;
        for row in rows {
            item_ids.push(row?);
        }
    }

    item_ids.sort();
    item_ids.dedup();

    let mut deleted_items = 0;
    for item_id in item_ids {
        let affected = transaction.execute(
            "UPDATE clipboard_items
             SET is_deleted = 1,
                 deleted_at = ?2,
                 revision = COALESCE(revision, 1) + 1,
                 sync_status = 'pending',
                 updated_at = ?2
             WHERE id = ?1
               AND is_deleted = 0
               AND deleted_at IS NULL
               AND is_pinned = 0",
            params![item_id, policy.updated_at],
        )?;

        if affected > 0 {
            deleted_items += affected;
            transaction.execute(
                "DELETE FROM clipboard_items_fts WHERE item_id = ?1",
                params![item_id],
            )?;
            sync_service::mark_item_deleted(&transaction, &item_id, &policy.updated_at)?;
            sync_blob_service::mark_item_blobs_deleted(&transaction, &item_id, &policy.updated_at)?;
        }
    }

    transaction.commit()?;
    Ok(RetentionCleanupResult { deleted_items })
}

pub(crate) struct HistoryRetentionPolicy {
    pub(crate) max_history_items: u32,
    pub(crate) auto_delete_before: Option<String>,
    pub(crate) updated_at: String,
}

fn current_timestamp() -> Result<String, CliplyError> {
    format_timestamp(OffsetDateTime::now_utc())
}

fn format_timestamp(value: OffsetDateTime) -> Result<String, CliplyError> {
    value
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))
}
