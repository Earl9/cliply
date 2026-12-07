use crate::error::CliplyError;
use crate::logger;
use crate::models::clipboard_item::{ClipboardItemDetailDto, ClipboardItemDto, ClipboardItemType};
use crate::models::settings::CliplySettings;
use crate::platform::{self, ClipboardSnapshot};
use crate::runtime::AppContext;
use crate::services::clipboard_query_service::{
    find_existing_item_id, image_dimensions_from_preview, load_formats, load_full_text,
    load_image_path, load_item, load_items, search_items,
};
pub use crate::services::clipboard_retention_service::RetentionCleanupResult;
use crate::services::clipboard_retention_service::{
    enforce_history_retention_for_connection, maybe_enforce_history_retention,
};
use crate::services::clipboard_write_service::{ClipboardContent, NewClipboardRecord};
use crate::services::{
    blob_service, clipboard_write_service, database_service, hash_service, settings_service,
    sync_blob_service, sync_service,
};
use rusqlite::params;
use time::OffsetDateTime;
use uuid::Uuid;

pub fn list_clipboard_items(
    app: &AppContext,
    query: Option<String>,
    item_type: Option<String>,
    pinned_only: Option<bool>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<ClipboardItemDto>, CliplyError> {
    let connection = database_service::acquire(app)?;
    let normalized_query =
        crate::services::search_service::normalize_query(&query.unwrap_or_default());
    let item_type = item_type.unwrap_or_default().to_lowercase();
    let pinned_only = pinned_only.unwrap_or(false);
    let limit = limit.unwrap_or(200).clamp(1, 10_000);
    let offset = offset.unwrap_or(0).max(0);

    if normalized_query.is_empty() {
        load_items(&connection, &item_type, pinned_only, limit, offset)
    } else {
        search_items(
            &connection,
            &normalized_query,
            &item_type,
            pinned_only,
            limit,
            offset,
        )
    }
}

pub fn list_quick_clipboard_items(
    app: &AppContext,
    query: Option<String>,
    pinned_only: bool,
    limit: i64,
) -> Result<Vec<ClipboardItemDto>, CliplyError> {
    let connection = database_service::acquire(app)?;
    let query = crate::services::search_service::normalize_query(&query.unwrap_or_default());
    let limit = limit.clamp(1, 100);
    if query.is_empty() {
        crate::services::clipboard_query_service::load_recent_items(&connection, pinned_only, limit)
    } else {
        crate::services::clipboard_query_service::search_recent_items(
            &connection,
            &query,
            pinned_only,
            limit,
        )
    }
}

pub fn get_clipboard_item_detail(
    app: &AppContext,
    id: String,
) -> Result<ClipboardItemDetailDto, CliplyError> {
    let connection = database_service::acquire(app)?;
    let item = load_item(&connection, &id)?;
    let formats = load_formats(&connection, &id)?;
    let full_text = load_full_text(&connection, &id)?;
    let thumbnail_path = load_image_path(&connection, &id, true)?;
    let image_path = load_image_path(&connection, &id, false)?;
    let (image_width, image_height) = image_dimensions_from_preview(&item.preview_text);

    Ok(ClipboardItemDetailDto {
        item,
        full_text,
        thumbnail_path,
        image_path,
        image_width,
        image_height,
        formats,
    })
}

pub fn toggle_pin_clipboard_item(
    app: &AppContext,
    id: String,
) -> Result<ClipboardItemDto, CliplyError> {
    let mut connection = database_service::acquire(app)?;
    let now = current_timestamp()?;
    clipboard_write_service::toggle_pin(&mut connection, &id, &now)?;
    let item = load_item(&connection, &id)?;
    logger::info(
        app,
        "clipboard_pin_toggled",
        format!("item_id={id} is_pinned={}", item.is_pinned),
    );
    Ok(item)
}

pub fn delete_clipboard_item(app: &AppContext, id: String) -> Result<(), CliplyError> {
    let mut connection = database_service::acquire(app)?;
    let transaction = connection.transaction()?;
    let now = current_timestamp()?;

    let changed_rows = transaction.execute(
        "UPDATE clipboard_items
         SET is_deleted = 1,
             deleted_at = ?2,
             revision = COALESCE(revision, 1) + 1,
             updated_at = ?2,
             sync_status = 'pending'
         WHERE id = ?1
           AND is_deleted = 0
           AND deleted_at IS NULL",
        params![id, now],
    )?;
    if changed_rows == 0 {
        return Err(CliplyError::PlatformUnavailable(
            "剪贴板记录不存在或已被删除".to_string(),
        ));
    }

    transaction.execute(
        "DELETE FROM clipboard_items_fts WHERE item_id = ?1",
        params![id],
    )?;

    sync_service::mark_item_deleted(&transaction, &id, &now)?;
    sync_blob_service::mark_item_blobs_deleted(&transaction, &id, &now)?;

    transaction.commit()?;
    logger::info(app, "clipboard_deleted", format!("item_id={id}"));
    Ok(())
}

pub fn clear_clipboard_history(app: &AppContext, include_pinned: bool) -> Result<(), CliplyError> {
    let mut connection = database_service::acquire(app)?;
    let transaction = connection.transaction()?;
    let include_pinned_flag = if include_pinned { 1 } else { 0 };
    let now = current_timestamp()?;

    let item_ids = {
        let mut statement = transaction.prepare(
            "SELECT id
             FROM clipboard_items
             WHERE is_deleted = 0
               AND deleted_at IS NULL
               AND (?1 = 1 OR is_pinned = 0)",
        )?;
        let rows =
            statement.query_map(params![include_pinned_flag], |row| row.get::<_, String>(0))?;
        let mut item_ids = Vec::new();
        for row in rows {
            item_ids.push(row?);
        }
        item_ids
    };

    transaction.execute(
        "UPDATE clipboard_items
         SET is_deleted = 1,
             deleted_at = ?2,
             revision = COALESCE(revision, 1) + 1,
             updated_at = ?2,
             sync_status = 'pending'
         WHERE is_deleted = 0
           AND deleted_at IS NULL
           AND (?1 = 1 OR is_pinned = 0)",
        params![include_pinned_flag, now],
    )?;

    let affected_items = item_ids.len();
    for item_id in item_ids {
        transaction.execute(
            "DELETE FROM clipboard_items_fts WHERE item_id = ?1",
            params![item_id],
        )?;
        sync_service::mark_item_deleted(&transaction, &item_id, &now)?;
        sync_blob_service::mark_item_blobs_deleted(&transaction, &item_id, &now)?;
    }

    transaction.commit()?;
    logger::info(
        app,
        "clipboard_history_cleared",
        format!(
            "include_pinned={include_pinned} affected_items={}",
            affected_items
        ),
    );
    Ok(())
}

pub fn enforce_history_retention(app: &AppContext) -> Result<RetentionCleanupResult, CliplyError> {
    let settings = settings_service::get_settings(app)
        .unwrap_or_else(|_| settings_service::default_settings());
    enforce_history_retention_with_settings(app, &settings)
}

pub fn enforce_history_retention_with_settings(
    app: &AppContext,
    settings: &CliplySettings,
) -> Result<RetentionCleanupResult, CliplyError> {
    let mut connection = database_service::acquire(app)?;
    enforce_history_retention_for_connection(&mut connection, settings)
}

pub fn ingest_current_clipboard(app: &AppContext) -> Result<Option<ClipboardItemDto>, CliplyError> {
    if settings_service::is_monitoring_paused(app) {
        return Ok(None);
    }

    let snapshot = match platform::read_current_clipboard()? {
        Some(snapshot) => snapshot,
        None => return Ok(None),
    };

    ingest_clipboard_snapshot(app, snapshot)
}

pub fn ingest_clipboard_snapshot(
    app: &AppContext,
    snapshot: ClipboardSnapshot,
) -> Result<Option<ClipboardItemDto>, CliplyError> {
    let settings = settings_service::get_settings(app)
        .unwrap_or_else(|_| settings_service::default_settings());
    let source_app = source_app_from_snapshot(&snapshot);

    let has_text = snapshot
        .text
        .as_deref()
        .is_some_and(|text| !text.trim().is_empty());
    if !has_text && snapshot.image.is_some() {
        return ingest_image_snapshot(app, snapshot, &settings);
    }

    let text = match snapshot.text.as_deref() {
        Some(text) if !text.trim().is_empty() => text,
        _ => return Ok(None),
    };

    let mut connection = database_service::acquire(app)?;
    let normalized_text = hash_service::normalize_text_for_hash(text);
    let hash = hash_service::stable_text_hash(text);
    let item_type = item_type_as_str(&snapshot.primary_type);
    let now = OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))?;
    let device_id = sync_service::current_device_id(&connection)?;

    if settings.ignore_duplicate {
        if let Some(existing_id) = find_existing_item_id(&connection, &hash)? {
            connection.execute(
                "UPDATE clipboard_items
                 SET copied_at = ?1,
                     updated_at = ?1,
                     used_count = COALESCE(used_count, 0) + 1
                 WHERE id = ?2 AND is_deleted = 0 AND deleted_at IS NULL",
                params![now, existing_id],
            )?;

            let item = load_item(&connection, &existing_id)?;
            maybe_enforce_history_retention(&mut connection, &settings)?;
            logger::info(
                app,
                "clipboard_duplicate",
                format!("item_id={existing_id} type={item_type}"),
            );
            return Ok(Some(item));
        }
    }

    let id = Uuid::new_v4().to_string();
    let sync_id = Uuid::new_v4().to_string();
    let (title, preview_text) = (title_from_text(text), preview_from_text(text));
    clipboard_write_service::insert_record(
        &mut connection,
        &NewClipboardRecord {
            id: &id,
            item_type,
            title: &title,
            preview_text: &preview_text,
            normalized_text: &normalized_text,
            source_app: &source_app,
            source_window: snapshot.source_window.as_deref(),
            hash: &hash,
            size_bytes: text.len() as i64,
            created_at: &now,
            sync_id: &sync_id,
            device_id: &device_id,
        },
        ClipboardContent::Text(text),
        &snapshot.formats,
    )?;

    let item = load_item(&connection, &id)?;
    maybe_enforce_history_retention(&mut connection, &settings)?;
    logger::info(
        app,
        "clipboard_stored",
        format!("item_id={id} type={item_type}"),
    );
    Ok(Some(item))
}

fn ingest_image_snapshot(
    app: &AppContext,
    snapshot: ClipboardSnapshot,
    settings: &CliplySettings,
) -> Result<Option<ClipboardItemDto>, CliplyError> {
    if !settings.save_images {
        return Ok(None);
    }

    let source_app = source_app_from_snapshot(&snapshot);
    let source_window = snapshot.source_window.clone();
    let Some(image) = snapshot.image else {
        return Ok(None);
    };

    if image.bytes.is_empty() {
        return Ok(None);
    }

    let mut connection = database_service::acquire(app)?;
    let hash = hash_service::stable_bytes_hash(&image.bytes);
    let now = OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))?;
    let device_id = sync_service::current_device_id(&connection)?;

    if settings.ignore_duplicate {
        if let Some(existing_id) = find_existing_item_id(&connection, &hash)? {
            connection.execute(
                "UPDATE clipboard_items
                 SET copied_at = ?1,
                     updated_at = ?1,
                     used_count = COALESCE(used_count, 0) + 1
                 WHERE id = ?2 AND is_deleted = 0 AND deleted_at IS NULL",
                params![now, existing_id],
            )?;

            let item = load_item(&connection, &existing_id)?;
            maybe_enforce_history_retention(&mut connection, settings)?;
            logger::info(
                app,
                "clipboard_duplicate",
                format!("item_id={existing_id} type=image"),
            );
            return Ok(Some(item));
        }
    }

    let id = Uuid::new_v4().to_string();
    let sync_id = Uuid::new_v4().to_string();
    let stored_blob = blob_service::store_image(app, &id, &image)?;
    let title = format!("图片 {} × {}", image.width, image.height);
    let preview_text = format!(
        "图片 {} × {} {}",
        image.width,
        image.height,
        stored_blob.extension.to_uppercase()
    );

    let mut pending_files = blob_service::PendingBlobFiles::default();
    pending_files.track_created(&stored_blob.image_path);
    pending_files.track_created(&stored_blob.thumbnail_path);
    let thumbnail_size = std::fs::metadata(&stored_blob.thumbnail_path)?.len() as i64;
    let sync_blobs = match blob_service::prepare_image_sync_blobs(
        app,
        &id,
        &stored_blob.image_path,
        stored_blob.size_bytes,
        &settings.image_sync,
    ) {
        Ok(blobs) => blobs,
        Err(error) => {
            logger::error(
                app,
                "image_sync_blob_prepare_failed",
                format!("item_id={id} error={error}"),
            );
            Vec::new()
        }
    };
    for blob in &sync_blobs {
        if blob.local_path != stored_blob.image_path {
            pending_files.track_created(&blob.local_path);
        }
    }
    clipboard_write_service::insert_record(
        &mut connection,
        &NewClipboardRecord {
            id: &id,
            item_type: "image",
            title: &title,
            preview_text: &preview_text,
            normalized_text: "",
            source_app: &source_app,
            source_window: source_window.as_deref(),
            hash: &hash,
            size_bytes: stored_blob.size_bytes,
            created_at: &now,
            sync_id: &sync_id,
            device_id: &device_id,
        },
        ClipboardContent::Image {
            blob: &stored_blob,
            thumbnail_size,
            sync_blobs: &sync_blobs,
        },
        &snapshot.formats,
    )?;
    // From this point the files are referenced by committed rows.
    pending_files.commit();
    if !sync_blobs.is_empty() {
        logger::info(
            app,
            "image_sync_blobs_prepared",
            format!(
                "item_id={id} count={} mode={}",
                sync_blobs.len(),
                settings.image_sync.mode,
            ),
        );
    }

    let item = load_item(&connection, &id)?;
    maybe_enforce_history_retention(&mut connection, settings)?;
    logger::info(app, "clipboard_stored", format!("item_id={id} type=image"));
    Ok(Some(item))
}

fn source_app_from_snapshot(snapshot: &ClipboardSnapshot) -> String {
    snapshot
        .source_app
        .as_deref()
        .map(str::trim)
        .filter(|source_app| !source_app.is_empty())
        .unwrap_or("Windows Clipboard")
        .to_string()
}

fn title_from_text(value: &str) -> String {
    preview_from_text(value)
}

fn preview_from_text(value: &str) -> String {
    let preview = value
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .chars()
        .take(140)
        .collect::<String>();

    if preview.is_empty() {
        "Untitled text".into()
    } else {
        preview
    }
}

fn item_type_as_str(item_type: &ClipboardItemType) -> &'static str {
    match item_type {
        ClipboardItemType::Text => "text",
        ClipboardItemType::Link => "link",
        ClipboardItemType::Image => "image",
        ClipboardItemType::Code => "code",
    }
}

fn current_timestamp() -> Result<String, CliplyError> {
    format_timestamp(OffsetDateTime::now_utc())
}

fn format_timestamp(value: OffsetDateTime) -> Result<String, CliplyError> {
    value
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::{find_existing_item_id, load_items, search_items};
    use crate::services::clipboard_retention_service::{
        apply_history_retention_policy, HistoryRetentionPolicy,
    };
    use rusqlite::{params, Connection};

    #[test]
    fn retention_preserves_pinned_items() {
        let mut connection = setup_retention_connection();
        insert_retention_item(&connection, "old-pinned", true, "2026-01-01T00:00:00Z");
        insert_retention_item(&connection, "old-normal", false, "2026-01-01T00:00:00Z");

        let result = apply_history_retention_policy(
            &mut connection,
            &HistoryRetentionPolicy {
                max_history_items: 100,
                auto_delete_before: Some("2026-02-01T00:00:00Z".to_string()),
                updated_at: "2026-05-04T00:00:00Z".to_string(),
            },
        )
        .expect("retention should run");

        assert_eq!(result.deleted_items, 1);
        assert_eq!(is_deleted(&connection, "old-pinned"), 0);
        assert_eq!(is_deleted(&connection, "old-normal"), 1);
        assert_eq!(fts_count(&connection, "old-pinned"), 1);
        assert_eq!(fts_count(&connection, "old-normal"), 0);
    }

    #[test]
    fn retention_trims_overflow_by_copied_at() {
        let mut connection = setup_retention_connection();
        insert_retention_item(&connection, "newest", false, "2026-05-04T10:00:00Z");
        insert_retention_item(&connection, "middle", false, "2026-05-04T09:00:00Z");
        insert_retention_item(&connection, "oldest", false, "2026-05-04T08:00:00Z");
        insert_retention_item(&connection, "pinned-old", true, "2026-01-01T00:00:00Z");

        let result = apply_history_retention_policy(
            &mut connection,
            &HistoryRetentionPolicy {
                max_history_items: 2,
                auto_delete_before: None,
                updated_at: "2026-05-04T11:00:00Z".to_string(),
            },
        )
        .expect("retention should run");

        assert_eq!(result.deleted_items, 1);
        assert_eq!(is_deleted(&connection, "newest"), 0);
        assert_eq!(is_deleted(&connection, "middle"), 0);
        assert_eq!(is_deleted(&connection, "oldest"), 1);
        assert_eq!(is_deleted(&connection, "pinned-old"), 0);
        assert_eq!(fts_count(&connection, "oldest"), 0);
    }

    #[test]
    fn retention_deduplicates_age_and_overflow_matches() {
        let mut connection = setup_retention_connection();
        insert_retention_item(&connection, "newest", false, "2026-05-04T10:00:00Z");
        insert_retention_item(
            &connection,
            "expired-overflow",
            false,
            "2026-01-01T00:00:00Z",
        );

        let result = apply_history_retention_policy(
            &mut connection,
            &HistoryRetentionPolicy {
                max_history_items: 1,
                auto_delete_before: Some("2026-02-01T00:00:00Z".to_string()),
                updated_at: "2026-05-04T11:00:00Z".to_string(),
            },
        )
        .expect("retention should run");

        assert_eq!(result.deleted_items, 1);
        assert_eq!(is_deleted(&connection, "newest"), 0);
        assert_eq!(is_deleted(&connection, "expired-overflow"), 1);
        assert_eq!(fts_count(&connection, "expired-overflow"), 0);
    }

    #[test]
    fn list_items_respects_limit_and_filter() {
        let connection = setup_retention_connection();
        insert_retention_item(&connection, "one", false, "2026-05-04T10:00:00Z");
        insert_retention_item(&connection, "two", false, "2026-05-04T09:00:00Z");
        insert_typed_item(
            &connection,
            "link-one",
            "link",
            false,
            "https://example.test",
            "2026-05-04T08:00:00Z",
        );

        let limited = load_items(&connection, "", false, 2, 0).expect("items should load");
        assert_eq!(limited.len(), 2);

        let links = load_items(&connection, "link", false, 10, 0).expect("links should load");
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].id, "link-one");
    }

    #[test]
    fn search_items_respects_query_filter_and_limit() {
        let connection = setup_retention_connection();
        insert_typed_item(
            &connection,
            "alpha",
            "text",
            false,
            "Cliply alpha search target",
            "2026-05-04T10:00:00Z",
        );
        insert_typed_item(
            &connection,
            "beta",
            "text",
            false,
            "Cliply alpha second target",
            "2026-05-04T09:00:00Z",
        );
        insert_typed_item(
            &connection,
            "link-alpha",
            "link",
            false,
            "Cliply alpha link",
            "2026-05-04T08:00:00Z",
        );

        let text_results =
            search_items(&connection, "alpha", "text", false, 1, 0).expect("search should load");
        assert_eq!(text_results.len(), 1);
        assert_eq!(text_results[0].item_type, super::ClipboardItemType::Text);
    }

    #[test]
    fn duplicate_lookup_ignores_deleted_items() {
        let connection = setup_retention_connection();
        insert_retention_item(&connection, "active", false, "2026-05-04T10:00:00Z");
        insert_retention_item(&connection, "deleted", false, "2026-05-04T09:00:00Z");
        connection
            .execute(
                "UPDATE clipboard_items SET hash = 'same-hash' WHERE id IN ('active', 'deleted')",
                [],
            )
            .expect("hash should update");
        connection
            .execute(
                "UPDATE clipboard_items
                 SET is_deleted = 1,
                     deleted_at = '2026-05-04T09:30:00Z'
                 WHERE id = 'deleted'",
                [],
            )
            .expect("deleted flag should update");

        let existing =
            find_existing_item_id(&connection, "same-hash").expect("duplicate lookup should run");
        assert_eq!(existing.as_deref(), Some("active"));
    }

    #[test]
    fn retention_soft_delete_writes_sync_event() {
        let mut connection = setup_retention_connection();
        insert_retention_item(&connection, "old-normal", false, "2026-01-01T00:00:00Z");

        let result = apply_history_retention_policy(
            &mut connection,
            &HistoryRetentionPolicy {
                max_history_items: 100,
                auto_delete_before: Some("2026-02-01T00:00:00Z".to_string()),
                updated_at: "2026-05-04T00:00:00Z".to_string(),
            },
        )
        .expect("retention should soft delete");

        assert_eq!(result.deleted_items, 1);
        assert_eq!(is_deleted(&connection, "old-normal"), 1);
        assert_eq!(
            deleted_at(&connection, "old-normal").as_deref(),
            Some("2026-05-04T00:00:00Z")
        );
        assert_eq!(sync_event_count(&connection, "item_deleted"), 1);
    }

    fn setup_retention_connection() -> Connection {
        let connection = Connection::open_in_memory().expect("in-memory sqlite should open");
        connection
            .execute_batch(
                "
                CREATE TABLE clipboard_items (
                  id TEXT PRIMARY KEY,
                  type TEXT NOT NULL,
                  title TEXT,
                  preview_text TEXT,
                  normalized_text TEXT,
                  source_app TEXT,
                  source_window TEXT,
                  hash TEXT NOT NULL,
                  size_bytes INTEGER DEFAULT 0,
                  is_pinned INTEGER DEFAULT 0,
                  is_favorite INTEGER DEFAULT 0,
                  is_deleted INTEGER DEFAULT 0,
                  sensitive_score INTEGER DEFAULT 0,
                  copied_at TEXT NOT NULL,
                  created_at TEXT NOT NULL,
                  updated_at TEXT NOT NULL,
                  used_count INTEGER DEFAULT 0,
                  sync_id TEXT,
                  device_id TEXT,
                  revision INTEGER DEFAULT 1,
                  deleted_at TEXT NULL,
                  sync_status TEXT DEFAULT 'pending',
                  last_synced_at TEXT NULL
                );

                CREATE VIRTUAL TABLE clipboard_items_fts USING fts5(
                  item_id UNINDEXED,
                  title,
                  preview_text,
                  normalized_text,
                  source_app
                );

                CREATE TABLE clipboard_formats (
                  id TEXT PRIMARY KEY,
                  item_id TEXT NOT NULL,
                  format_name TEXT NOT NULL,
                  mime_type TEXT,
                  data_kind TEXT NOT NULL,
                  data_text TEXT,
                  data_path TEXT,
                  size_bytes INTEGER DEFAULT 0,
                  priority INTEGER DEFAULT 0,
                  created_at TEXT NOT NULL
                );

                CREATE TABLE clipboard_tags (
                  item_id TEXT NOT NULL,
                  tag TEXT NOT NULL,
                  created_at TEXT NOT NULL
                );

                CREATE TABLE sync_events (
                  id TEXT PRIMARY KEY,
                  item_id TEXT,
                  event_type TEXT NOT NULL,
                  payload_json TEXT,
                  created_at TEXT NOT NULL,
                  synced_at TEXT NULL
                );
                ",
            )
            .expect("retention schema should initialize");
        connection
    }

    fn insert_retention_item(connection: &Connection, id: &str, is_pinned: bool, copied_at: &str) {
        connection
            .execute(
                "INSERT INTO clipboard_items (
                    id, type, title, preview_text, normalized_text, source_app,
                    hash, is_pinned, copied_at, created_at, updated_at
                 ) VALUES (?1, 'text', ?1, ?1, ?1, 'Test', ?1, ?2, ?3, ?3, ?3)",
                params![id, if is_pinned { 1 } else { 0 }, copied_at],
            )
            .expect("retention item should insert");

        connection
            .execute(
                "INSERT INTO clipboard_items_fts (
                    item_id, title, preview_text, normalized_text, source_app
                 ) VALUES (?1, ?1, ?1, ?1, 'Test')",
                params![id],
            )
            .expect("retention fts row should insert");
    }

    fn insert_typed_item(
        connection: &Connection,
        id: &str,
        item_type: &str,
        is_pinned: bool,
        text: &str,
        copied_at: &str,
    ) {
        connection
            .execute(
                "INSERT INTO clipboard_items (
                    id, type, title, preview_text, normalized_text, source_app,
                    hash, is_pinned, copied_at, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?3, ?3, 'Test', ?1, ?4, ?5, ?5, ?5)",
                params![
                    id,
                    item_type,
                    text,
                    if is_pinned { 1 } else { 0 },
                    copied_at
                ],
            )
            .expect("typed item should insert");

        connection
            .execute(
                "INSERT INTO clipboard_items_fts (
                    item_id, title, preview_text, normalized_text, source_app
                 ) VALUES (?1, ?2, ?2, ?2, 'Test')",
                params![id, text],
            )
            .expect("typed fts row should insert");
    }

    fn is_deleted(connection: &Connection, id: &str) -> i64 {
        connection
            .query_row(
                "SELECT is_deleted FROM clipboard_items WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .expect("retention item should exist")
    }

    fn fts_count(connection: &Connection, id: &str) -> i64 {
        connection
            .query_row(
                "SELECT COUNT(*) FROM clipboard_items_fts WHERE item_id = ?1",
                params![id],
                |row| row.get(0),
            )
            .expect("fts count should load")
    }

    fn deleted_at(connection: &Connection, id: &str) -> Option<String> {
        connection
            .query_row(
                "SELECT deleted_at FROM clipboard_items WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .expect("retention item should exist")
    }

    fn sync_event_count(connection: &Connection, event_type: &str) -> i64 {
        connection
            .query_row(
                "SELECT COUNT(*) FROM sync_events WHERE event_type = ?1",
                params![event_type],
                |row| row.get(0),
            )
            .expect("sync event count should load")
    }
}
