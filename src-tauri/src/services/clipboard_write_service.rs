use crate::error::CliplyError;
use crate::platform::ClipboardFormatSnapshot;
use crate::services::blob_service::{PreparedSyncImageBlob, StoredImageBlob};
use crate::services::{sync_blob_service, sync_service};
use rusqlite::{params, Connection, TransactionBehavior};

pub(crate) struct NewClipboardRecord<'a> {
    pub id: &'a str,
    pub item_type: &'a str,
    pub title: &'a str,
    pub preview_text: &'a str,
    pub normalized_text: &'a str,
    pub source_app: &'a str,
    pub source_window: Option<&'a str>,
    pub hash: &'a str,
    pub size_bytes: i64,
    pub created_at: &'a str,
    pub sync_id: &'a str,
    pub device_id: &'a str,
}

pub(crate) enum ClipboardContent<'a> {
    Text(&'a str),
    Image {
        blob: &'a StoredImageBlob,
        thumbnail_size: i64,
        sync_blobs: &'a [PreparedSyncImageBlob],
    },
}

/// All file preparation happens before this short transaction. Readers and
/// snapshot exports can only see a complete item, including its sync event.
pub(crate) fn insert_record(
    connection: &mut Connection,
    record: &NewClipboardRecord<'_>,
    content: ClipboardContent<'_>,
    formats: &[ClipboardFormatSnapshot],
) -> Result<(), CliplyError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let id = record.id;
    let now = record.created_at;
    transaction.execute(
        "INSERT INTO clipboard_items (
            id, type, title, preview_text, normalized_text, source_app, source_window,
            hash, size_bytes, is_pinned, sensitive_score, copied_at, created_at, updated_at, used_count,
            sync_id, device_id, revision, deleted_at, sync_status, last_synced_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, 0, ?10, ?10, ?10, 0,
                   ?11, ?12, 1, NULL, 'pending', NULL)",
        params![
            id, record.item_type, record.title, record.preview_text, record.normalized_text,
            record.source_app, record.source_window, record.hash, record.size_bytes,
            now, record.sync_id, record.device_id,
        ],
    )?;

    let (raw_prefix, raw_priority) = match content {
        ClipboardContent::Text(text) => {
            transaction.execute(
                "INSERT INTO clipboard_formats (
                    id, item_id, format_name, mime_type, data_kind, data_text, size_bytes, priority, created_at
                 ) VALUES (?1, ?2, 'text/plain', 'text/plain', 'text', ?3, ?4, 100, ?5)",
                params![format!("{id}-format-text"), id, text, record.size_bytes, now],
            )?;
            ("format", 50)
        }
        ClipboardContent::Image {
            blob,
            thumbnail_size,
            sync_blobs,
        } => {
            transaction.execute(
                "INSERT INTO clipboard_formats (
                    id, item_id, format_name, mime_type, data_kind, data_path, size_bytes, priority, created_at
                 ) VALUES (?1, ?2, ?3, ?4, 'image_file', ?5, ?6, 100, ?7)",
                params![format!("{id}-format-image"), id, format!("image/{}", blob.extension),
                    blob.mime_type, blob.image_path.to_string_lossy(), blob.size_bytes, now],
            )?;
            transaction.execute(
                "INSERT INTO clipboard_formats (
                    id, item_id, format_name, mime_type, data_kind, data_path, size_bytes, priority, created_at
                 ) VALUES (?1, ?2, 'thumbnail/png', 'image/png', 'image_file', ?3, ?4, 90, ?5)",
                params![format!("{id}-format-thumbnail"), id, blob.thumbnail_path.to_string_lossy(), thumbnail_size, now],
            )?;
            sync_blob_service::insert_image_sync_blobs(&transaction, id, sync_blobs, now)?;
            ("format-raw", 40)
        }
    };

    {
        let mut statement = transaction.prepare_cached(
            "INSERT OR IGNORE INTO clipboard_formats (
                id, item_id, format_name, mime_type, data_kind, data_text, size_bytes, priority, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, NULL, 0, ?6, ?7)",
        )?;
        for (index, format) in formats.iter().enumerate() {
            statement.execute(params![
                format!("{id}-{raw_prefix}-{index}"),
                id,
                format.format_name,
                format.mime_type,
                format.data_kind,
                raw_priority - index as i64,
                now
            ])?;
        }
    }

    // This is a new primary key, so no FTS delete/scan is needed before insert.
    transaction.execute(
        "INSERT INTO clipboard_items_fts (item_id, title, preview_text, normalized_text, source_app)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, record.title, record.preview_text, record.normalized_text, record.source_app],
    )?;
    sync_service::mark_item_created(
        &transaction,
        id,
        record.item_type,
        record.sync_id,
        record.device_id,
        now,
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn toggle_pin(
    connection: &mut Connection,
    id: &str,
    now: &str,
) -> Result<(), CliplyError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let changed = transaction.execute(
        "UPDATE clipboard_items
         SET is_pinned = CASE WHEN is_pinned = 1 THEN 0 ELSE 1 END,
             revision = COALESCE(revision, 1) + 1, updated_at = ?2, sync_status = 'pending'
         WHERE id = ?1 AND is_deleted = 0 AND deleted_at IS NULL",
        params![id, now],
    )?;
    if changed == 0 {
        return Err(CliplyError::PlatformUnavailable(
            "剪贴板记录不存在或已被删除".into(),
        ));
    }
    sync_service::mark_item_updated(&transaction, id, now)?;
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn connection() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(include_str!("../db/migrations/001_init.sql"))
            .unwrap();
        connection
            .execute_batch(include_str!("../db/migrations/002_fts.sql"))
            .unwrap();
        connection
            .execute_batch(
                "ALTER TABLE clipboard_items ADD COLUMN sync_id TEXT;
             ALTER TABLE clipboard_items ADD COLUMN device_id TEXT;
             ALTER TABLE clipboard_items ADD COLUMN revision INTEGER DEFAULT 1;
             ALTER TABLE clipboard_items ADD COLUMN deleted_at TEXT;
             ALTER TABLE clipboard_items ADD COLUMN sync_status TEXT DEFAULT 'pending';
             ALTER TABLE clipboard_items ADD COLUMN last_synced_at TEXT;",
            )
            .unwrap();
        connection
            .execute_batch(include_str!("../db/migrations/003_sync.sql"))
            .unwrap();
        connection
            .execute_batch(include_str!("../db/migrations/004_sync_blobs.sql"))
            .unwrap();
        connection
    }

    fn record() -> NewClipboardRecord<'static> {
        NewClipboardRecord {
            id: "item",
            item_type: "text",
            title: "title",
            preview_text: "body",
            normalized_text: "body",
            source_app: "test",
            source_window: None,
            hash: "hash",
            size_bytes: 4,
            created_at: "2026-09-23T00:00:00Z",
            sync_id: "sync-item",
            device_id: "device",
        }
    }

    fn assert_empty(connection: &Connection) {
        for table in [
            "clipboard_items",
            "clipboard_formats",
            "clipboard_items_fts",
            "sync_events",
            "sync_blobs",
        ] {
            let count: i64 = connection
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(count, 0, "partial data in {table}");
        }
    }

    #[test]
    fn text_insert_rolls_back_when_format_or_sync_event_fails() {
        for table in ["clipboard_formats", "sync_events"] {
            let mut connection = connection();
            connection.execute_batch(&format!(
                "CREATE TRIGGER fail_write BEFORE INSERT ON {table} BEGIN SELECT RAISE(ABORT, 'injected failure'); END;"
            )).unwrap();
            assert!(insert_record(
                &mut connection,
                &record(),
                ClipboardContent::Text("body"),
                &[]
            )
            .is_err());
            assert_empty(&connection);
        }
    }

    #[test]
    fn image_insert_rolls_back_formats_blobs_and_fts_when_sync_event_fails() {
        let mut connection = connection();
        connection.execute_batch(
            "CREATE TRIGGER fail_event BEFORE INSERT ON sync_events BEGIN SELECT RAISE(ABORT, 'injected failure'); END;"
        ).unwrap();
        let blob = StoredImageBlob {
            image_path: PathBuf::from("original.png"),
            thumbnail_path: PathBuf::from("thumb.png"),
            size_bytes: 42,
            extension: "png".into(),
            mime_type: "image/png".into(),
        };
        let sync_blobs = [PreparedSyncImageBlob {
            blob_type: "preview".into(),
            local_path: PathBuf::from("preview.jpg"),
            size_bytes: 20,
            hash: "image-hash".into(),
        }];
        let record = NewClipboardRecord {
            item_type: "image",
            ..record()
        };
        assert!(insert_record(
            &mut connection,
            &record,
            ClipboardContent::Image {
                blob: &blob,
                thumbnail_size: 10,
                sync_blobs: &sync_blobs,
            },
            &[]
        )
        .is_err());
        assert_empty(&connection);
    }

    #[test]
    fn pin_failure_preserves_state_and_revision() {
        let mut connection = connection();
        insert_record(
            &mut connection,
            &record(),
            ClipboardContent::Text("body"),
            &[],
        )
        .unwrap();
        connection.execute_batch(
            "CREATE TRIGGER fail_event BEFORE INSERT ON sync_events BEGIN SELECT RAISE(ABORT, 'injected failure'); END;"
        ).unwrap();
        assert!(toggle_pin(&mut connection, "item", "2026-09-23T00:01:00Z").is_err());
        let state: (i64, i64) = connection
            .query_row(
                "SELECT is_pinned, revision FROM clipboard_items WHERE id='item'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(state, (0, 1));
        let count: i64 = connection
            .query_row("SELECT COUNT(*) FROM sync_events", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }
}
