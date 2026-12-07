use crate::error::CliplyError;
use crate::models::clipboard_item::{ClipboardFormatDto, ClipboardItemDto, ClipboardItemType};
use crate::services::sync_blob_service;
use rusqlite::{params, Connection, Row};
use std::collections::HashMap;

/// The content check uses the (item_id, data_kind, priority) index and stops at
/// the first usable format. Its work follows the returned page, rather than
/// materializing all formats, including those belonging to old tombstones.
const LIST_ITEMS_SQL: &str = "SELECT clipboard_items.id, clipboard_items.type,
        COALESCE(clipboard_items.title, ''), COALESCE(clipboard_items.preview_text, ''),
        COALESCE(clipboard_items.source_app, ''), clipboard_items.source_window,
        clipboard_items.copied_at, clipboard_items.created_at,
        COALESCE(clipboard_items.size_bytes, 0), clipboard_items.is_pinned,
        COALESCE(clipboard_items.sensitive_score, 0),
        NOT EXISTS (
            SELECT 1 FROM clipboard_formats cf
            WHERE cf.item_id = clipboard_items.id
              AND cf.data_kind IN ('text', 'html', 'image_file')
              AND (COALESCE(cf.data_text, '') <> '' OR COALESCE(cf.data_path, '') <> '')
        )
 FROM clipboard_items
 WHERE clipboard_items.is_deleted = 0
   AND clipboard_items.deleted_at IS NULL
   AND (?1 = '' OR clipboard_items.type = ?1)
   AND (?2 = 0 OR clipboard_items.is_pinned = 1)
 ORDER BY clipboard_items.is_pinned DESC, clipboard_items.copied_at DESC
 LIMIT ?3 OFFSET ?4";

pub(crate) fn load_items(
    connection: &Connection,
    item_type: &str,
    pinned_only: bool,
    limit: i64,
    offset: i64,
) -> Result<Vec<ClipboardItemDto>, CliplyError> {
    let mut statement = connection.prepare(LIST_ITEMS_SQL)?;

    let pinned_only = if pinned_only { 1 } else { 0 };
    let rows = statement.query_map(params![item_type, pinned_only, limit, offset], map_item_row)?;

    collect_items(connection, rows)
}

pub(crate) fn load_recent_items(
    connection: &Connection,
    pinned_only: bool,
    limit: i64,
) -> Result<Vec<ClipboardItemDto>, CliplyError> {
    // Change ordering before LIMIT, not just the already-truncated frontend page.
    let sql = LIST_ITEMS_SQL.replace("clipboard_items.is_pinned DESC, ", "");
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map(params!["", pinned_only, limit, 0], map_item_row)?;
    collect_items(connection, rows)
}

pub(crate) fn search_recent_items(
    connection: &Connection,
    query: &str,
    pinned_only: bool,
    limit: i64,
) -> Result<Vec<ClipboardItemDto>, CliplyError> {
    search_items_in_order(connection, query, "", pinned_only, limit, 0, true)
}

pub(crate) fn load_item(
    connection: &Connection,
    id: &str,
) -> Result<ClipboardItemDto, CliplyError> {
    let mut item = connection.query_row(
        "SELECT id, type, COALESCE(title, ''), COALESCE(preview_text, ''),
                COALESCE(source_app, ''), source_window, copied_at, created_at,
                COALESCE(size_bytes, 0), is_pinned, COALESCE(sensitive_score, 0),
                NOT EXISTS (
                    SELECT 1 FROM clipboard_formats cf
                    WHERE cf.item_id = clipboard_items.id
                      AND cf.data_kind IN ('text', 'html', 'image_file')
                      AND (COALESCE(cf.data_text, '') <> '' OR COALESCE(cf.data_path, '') <> '')
                )
         FROM clipboard_items
         WHERE id = ?1 AND is_deleted = 0 AND deleted_at IS NULL",
        params![id],
        |row| {
            let item_type: String = row.get(1)?;
            Ok(ClipboardItemDto {
                id: row.get(0)?,
                item_type: parse_item_type(&item_type),
                title: row.get(2)?,
                preview_text: row.get(3)?,
                source_app: row.get(4)?,
                source_window: row.get(5)?,
                copied_at: row.get(6)?,
                created_at: row.get(7)?,
                relative_time: String::new(),
                size_bytes: row.get(8)?,
                is_pinned: row.get::<_, i64>(9)? == 1,
                sensitive_score: row.get(10)?,
                is_redacted: row.get::<_, i64>(11)? == 1,
                tags: Vec::new(),
                thumbnail_path: None,
            })
        },
    )?;
    item.tags = load_tags(connection, &item.id)?;
    item.thumbnail_path = load_image_path(connection, &item.id, true)?;
    hydrate_image_display_size(connection, &mut item)?;
    Ok(item)
}

pub(crate) fn load_formats(
    connection: &Connection,
    item_id: &str,
) -> Result<Vec<ClipboardFormatDto>, CliplyError> {
    let mut statement = connection.prepare(
        "SELECT format_name, mime_type, data_kind, COALESCE(size_bytes, 0)
         FROM clipboard_formats
         WHERE item_id = ?1
         ORDER BY priority DESC, created_at ASC",
    )?;

    let rows = statement.query_map(params![item_id], |row| {
        Ok(ClipboardFormatDto {
            format_name: row.get(0)?,
            mime_type: row.get(1)?,
            data_kind: row.get(2)?,
            size_bytes: row.get(3)?,
        })
    })?;

    let mut formats = Vec::new();
    for row in rows {
        formats.push(row?);
    }

    Ok(formats)
}

fn hydrate_image_display_size(
    connection: &Connection,
    item: &mut ClipboardItemDto,
) -> Result<(), CliplyError> {
    if item.item_type != ClipboardItemType::Image {
        return Ok(());
    }

    if let Some(size_bytes) = sync_blob_service::available_image_display_size(connection, &item.id)?
    {
        item.size_bytes = size_bytes;
    }

    Ok(())
}

pub(crate) fn load_full_text(
    connection: &Connection,
    item_id: &str,
) -> Result<Option<String>, CliplyError> {
    let mut statement = connection.prepare(
        "SELECT data_text
         FROM clipboard_formats
         WHERE item_id = ?1 AND data_kind IN ('text', 'html')
         ORDER BY priority DESC, created_at ASC
         LIMIT 1",
    )?;

    let result = statement.query_row(params![item_id], |row| row.get(0));
    match result {
        Ok(value) => Ok(value),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub(crate) fn load_image_path(
    connection: &Connection,
    item_id: &str,
    thumbnail: bool,
) -> Result<Option<String>, CliplyError> {
    let primary_result = if thumbnail {
        query_image_path(
            connection,
            "SELECT data_path
             FROM clipboard_formats
             WHERE item_id = ?1
               AND data_kind = 'image_file'
               AND format_name = 'thumbnail/png'
               AND data_path IS NOT NULL
             ORDER BY priority DESC, created_at ASC
             LIMIT 1",
            item_id,
        )
    } else {
        query_image_path(
            connection,
            "SELECT data_path
             FROM clipboard_formats
             WHERE item_id = ?1
               AND data_kind = 'image_file'
               AND format_name <> 'thumbnail/png'
               AND data_path IS NOT NULL
             ORDER BY priority DESC, created_at ASC
             LIMIT 1",
            item_id,
        )
    };

    match primary_result? {
        Some(value) if std::path::Path::new(&value).exists() => Ok(Some(value)),
        Some(_) | None => load_sync_blob_image_path(connection, item_id, thumbnail),
    }
}

fn query_image_path(
    connection: &Connection,
    sql: &str,
    item_id: &str,
) -> Result<Option<String>, CliplyError> {
    match connection.query_row(sql, params![item_id], |row| row.get::<_, String>(0)) {
        Ok(value) => Ok(Some(value)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn load_sync_blob_image_path(
    connection: &Connection,
    item_id: &str,
    thumbnail: bool,
) -> Result<Option<String>, CliplyError> {
    let blob_types = if thumbnail {
        ["preview", "compressed", "original"]
    } else {
        ["original", "compressed", "preview"]
    };
    let result = connection.query_row(
        "SELECT local_path
         FROM sync_blobs
         WHERE item_id = ?1
           AND blob_type IN (?2, ?3, ?4)
           AND local_path IS NOT NULL
           AND deleted_at IS NULL
         ORDER BY CASE blob_type
           WHEN ?2 THEN 0
           WHEN ?3 THEN 1
           ELSE 2
         END,
         created_at DESC
         LIMIT 1",
        params![item_id, blob_types[0], blob_types[1], blob_types[2]],
        |row| row.get::<_, String>(0),
    );

    match result {
        Ok(value) if std::path::Path::new(&value).exists() => Ok(Some(value)),
        Ok(_) => Ok(None),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(error) if is_missing_sync_blobs_table(&error) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn is_missing_sync_blobs_table(error: &rusqlite::Error) -> bool {
    matches!(
        error,
        rusqlite::Error::SqliteFailure(_, Some(message))
            if message.contains("no such table: sync_blobs")
    )
}

pub(crate) fn image_dimensions_from_preview(preview_text: &str) -> (Option<u32>, Option<u32>) {
    let parts = preview_text.split_whitespace().collect::<Vec<_>>();
    if parts.len() < 4 || !matches!(parts[0], "Image" | "图片") || !matches!(parts[2], "x" | "×")
    {
        return (None, None);
    }

    let width = parts[1].parse::<u32>().ok();
    let height = parts[3].parse::<u32>().ok();
    (width, height)
}

fn load_tags(connection: &Connection, item_id: &str) -> Result<Vec<String>, CliplyError> {
    let mut statement =
        connection.prepare("SELECT tag FROM clipboard_tags WHERE item_id = ?1 ORDER BY tag ASC")?;
    let rows = statement.query_map(params![item_id], |row| row.get(0))?;

    let mut tags = Vec::new();
    for row in rows {
        tags.push(row?);
    }

    Ok(tags)
}

fn parse_item_type(value: &str) -> ClipboardItemType {
    match value {
        "link" => ClipboardItemType::Link,
        "image" => ClipboardItemType::Image,
        "code" => ClipboardItemType::Code,
        _ => ClipboardItemType::Text,
    }
}

pub(crate) fn find_existing_item_id(
    connection: &Connection,
    hash: &str,
) -> Result<Option<String>, CliplyError> {
    let result = connection.query_row(
        "SELECT id FROM clipboard_items WHERE hash = ?1 AND is_deleted = 0 AND deleted_at IS NULL LIMIT 1",
        params![hash],
        |row| row.get(0),
    );

    match result {
        Ok(id) => Ok(Some(id)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub(crate) fn search_items(
    connection: &Connection,
    query: &str,
    item_type: &str,
    pinned_only: bool,
    limit: i64,
    offset: i64,
) -> Result<Vec<ClipboardItemDto>, CliplyError> {
    search_items_in_order(
        connection,
        query,
        item_type,
        pinned_only,
        limit,
        offset,
        false,
    )
}

fn search_items_in_order(
    connection: &Connection,
    query: &str,
    item_type: &str,
    pinned_only: bool,
    limit: i64,
    offset: i64,
    recent_first: bool,
) -> Result<Vec<ClipboardItemDto>, CliplyError> {
    let pinned_order = if recent_first {
        ""
    } else {
        "ci.is_pinned DESC, "
    };
    let pinned_only = if pinned_only { 1 } else { 0 };
    // The stored columns keep their original casing, but SQLite LIKE is already
    // case-insensitive for ASCII and CJK has no case, so the query (lowercased
    // by normalize_query) can match directly without per-row lower() calls.
    let like_query = format!("%{}%", escape_like(query));

    if let Some(fts_query) = build_fts_query(query) {
        let mut statement = connection.prepare(
            &"SELECT ci.id, ci.type, COALESCE(ci.title, ''),
                    COALESCE(ci.preview_text, ''), COALESCE(ci.source_app, ''),
                    ci.source_window, ci.copied_at, ci.created_at,
                    COALESCE(ci.size_bytes, 0), ci.is_pinned, COALESCE(ci.sensitive_score, 0),
                    NOT EXISTS (
                        SELECT 1 FROM clipboard_formats cf
                        WHERE cf.item_id = ci.id
                          AND cf.data_kind IN ('text', 'html', 'image_file')
                          AND (COALESCE(cf.data_text, '') <> '' OR COALESCE(cf.data_path, '') <> '')
                    )
             FROM clipboard_items ci
             WHERE ci.is_deleted = 0
               AND ci.deleted_at IS NULL
               AND (?3 = '' OR ci.type = ?3)
               AND (?4 = 0 OR ci.is_pinned = 1)
               AND (
                    ci.id IN (
                        SELECT item_id
                        FROM clipboard_items_fts
                        WHERE clipboard_items_fts MATCH ?1
                    )
                    OR COALESCE(ci.title, '') LIKE ?2 ESCAPE '\\'
                    OR COALESCE(ci.preview_text, '') LIKE ?2 ESCAPE '\\'
                    OR COALESCE(ci.normalized_text, '') LIKE ?2 ESCAPE '\\'
                    OR COALESCE(ci.source_app, '') LIKE ?2 ESCAPE '\\'
                    OR COALESCE(ci.source_window, '') LIKE ?2 ESCAPE '\\'
                    OR EXISTS (
                        SELECT 1
                        FROM clipboard_tags tag
                        WHERE tag.item_id = ci.id
                          AND tag.tag LIKE ?2 ESCAPE '\\'
                    )
               )
             ORDER BY ci.is_pinned DESC, ci.copied_at DESC
             LIMIT ?5 OFFSET ?6"
                .replace("ci.is_pinned DESC, ", pinned_order),
        )?;

        let rows = statement.query_map(
            params![fts_query, like_query, item_type, pinned_only, limit, offset],
            map_item_row,
        )?;

        return collect_items(connection, rows);
    }

    let mut statement = connection.prepare(
        &"SELECT ci.id, ci.type, COALESCE(ci.title, ''),
                COALESCE(ci.preview_text, ''), COALESCE(ci.source_app, ''),
                ci.source_window, ci.copied_at, ci.created_at,
                COALESCE(ci.size_bytes, 0), ci.is_pinned, COALESCE(ci.sensitive_score, 0),
                NOT EXISTS (
                    SELECT 1 FROM clipboard_formats cf
                    WHERE cf.item_id = ci.id
                      AND cf.data_kind IN ('text', 'html', 'image_file')
                      AND (COALESCE(cf.data_text, '') <> '' OR COALESCE(cf.data_path, '') <> '')
                )
         FROM clipboard_items ci
         WHERE ci.is_deleted = 0
           AND ci.deleted_at IS NULL
           AND (?2 = '' OR ci.type = ?2)
           AND (?3 = 0 OR ci.is_pinned = 1)
           AND (
                COALESCE(ci.title, '') LIKE ?1 ESCAPE '\\'
                OR COALESCE(ci.preview_text, '') LIKE ?1 ESCAPE '\\'
                OR COALESCE(ci.normalized_text, '') LIKE ?1 ESCAPE '\\'
                OR COALESCE(ci.source_app, '') LIKE ?1 ESCAPE '\\'
                OR COALESCE(ci.source_window, '') LIKE ?1 ESCAPE '\\'
                OR EXISTS (
                    SELECT 1
                    FROM clipboard_tags tag
                    WHERE tag.item_id = ci.id
                      AND tag.tag LIKE ?1 ESCAPE '\\'
                )
           )
         ORDER BY ci.is_pinned DESC, ci.copied_at DESC
         LIMIT ?4 OFFSET ?5"
            .replace("ci.is_pinned DESC, ", pinned_order),
    )?;

    let rows = statement.query_map(
        params![like_query, item_type, pinned_only, limit, offset],
        map_item_row,
    )?;

    collect_items(connection, rows)
}

fn collect_items<I>(connection: &Connection, rows: I) -> Result<Vec<ClipboardItemDto>, CliplyError>
where
    I: IntoIterator<Item = rusqlite::Result<ClipboardItemDto>>,
{
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }

    hydrate_items_batch(connection, &mut items)?;
    Ok(items)
}

/// Fills tags, thumbnail paths, and image display sizes for a whole page of
/// items with three batched queries instead of 3-5 queries per row.
fn hydrate_items_batch(
    connection: &Connection,
    items: &mut [ClipboardItemDto],
) -> Result<(), CliplyError> {
    if items.is_empty() {
        return Ok(());
    }

    let ids: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
    let mut tags_by_item = load_tags_batch(connection, &ids)?;
    let format_paths = load_image_format_paths_batch(connection, &ids)?;
    let blob_paths = load_sync_blob_paths_batch(connection, &ids)?;

    for item in items.iter_mut() {
        item.tags = tags_by_item.remove(item.id.as_str()).unwrap_or_default();
        let formats = format_paths.get(item.id.as_str());
        let blobs = blob_paths.get(item.id.as_str());
        item.thumbnail_path = resolve_thumbnail_path(formats, blobs);
        if item.item_type == ClipboardItemType::Image {
            if let Some(size_bytes) = resolve_image_display_size(formats, blobs) {
                item.size_bytes = size_bytes;
            }
        }
    }

    Ok(())
}

#[derive(Default)]
struct ItemImagePaths {
    thumbnail_paths: Vec<String>,
    image_paths: Vec<(String, i64)>,
}

#[derive(Default)]
struct ItemBlobPaths {
    // (blob_type, local_path, size_bytes) ordered preview -> compressed -> original
    blobs: Vec<(String, String, i64)>,
}

fn in_clause_chunks<'a>(ids: &'a [&'a str]) -> impl Iterator<Item = &'a [&'a str]> {
    ids.chunks(200)
}

fn load_tags_batch(
    connection: &Connection,
    ids: &[&str],
) -> Result<HashMap<String, Vec<String>>, CliplyError> {
    let mut tags_by_item: HashMap<String, Vec<String>> = HashMap::new();
    for chunk in in_clause_chunks(ids) {
        let placeholders = vec!["?"; chunk.len()].join(",");
        let sql = format!(
            "SELECT item_id, tag FROM clipboard_tags
             WHERE item_id IN ({placeholders})
             ORDER BY tag ASC"
        );
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map(rusqlite::params_from_iter(chunk.iter()), |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (item_id, tag) = row?;
            tags_by_item.entry(item_id).or_default().push(tag);
        }
    }

    Ok(tags_by_item)
}

fn load_image_format_paths_batch(
    connection: &Connection,
    ids: &[&str],
) -> Result<HashMap<String, ItemImagePaths>, CliplyError> {
    let mut paths_by_item: HashMap<String, ItemImagePaths> = HashMap::new();
    for chunk in in_clause_chunks(ids) {
        let placeholders = vec!["?"; chunk.len()].join(",");
        let sql = format!(
            "SELECT item_id, format_name, data_path, COALESCE(size_bytes, 0)
             FROM clipboard_formats
             WHERE item_id IN ({placeholders})
               AND data_kind = 'image_file'
               AND data_path IS NOT NULL
             ORDER BY priority DESC, created_at ASC"
        );
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map(rusqlite::params_from_iter(chunk.iter()), |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?;
        for row in rows {
            let (item_id, format_name, data_path, size_bytes) = row?;
            let entry = paths_by_item.entry(item_id).or_default();
            if format_name == "thumbnail/png" {
                entry.thumbnail_paths.push(data_path);
            } else {
                entry.image_paths.push((data_path, size_bytes));
            }
        }
    }

    Ok(paths_by_item)
}

fn load_sync_blob_paths_batch(
    connection: &Connection,
    ids: &[&str],
) -> Result<HashMap<String, ItemBlobPaths>, CliplyError> {
    let mut blobs_by_item: HashMap<String, ItemBlobPaths> = HashMap::new();
    for chunk in in_clause_chunks(ids) {
        let placeholders = vec!["?"; chunk.len()].join(",");
        let sql = format!(
            "SELECT item_id, blob_type, local_path, COALESCE(size_bytes, 0)
             FROM sync_blobs
             WHERE item_id IN ({placeholders})
               AND blob_type IN ('preview', 'compressed', 'original')
               AND local_path IS NOT NULL
               AND COALESCE(local_path, '') <> ''
               AND deleted_at IS NULL
             ORDER BY CASE blob_type
               WHEN 'preview' THEN 0
               WHEN 'compressed' THEN 1
               ELSE 2
             END,
             created_at DESC"
        );
        let mut statement = match connection.prepare(&sql) {
            Ok(statement) => statement,
            Err(error) if is_missing_sync_blobs_table_prepare(&error) => return Ok(blobs_by_item),
            Err(error) => return Err(error.into()),
        };
        let rows = statement.query_map(rusqlite::params_from_iter(chunk.iter()), |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?;
        for row in rows {
            let (item_id, blob_type, local_path, size_bytes) = row?;
            blobs_by_item
                .entry(item_id)
                .or_default()
                .blobs
                .push((blob_type, local_path, size_bytes));
        }
    }

    Ok(blobs_by_item)
}

fn is_missing_sync_blobs_table_prepare(error: &rusqlite::Error) -> bool {
    matches!(
        error,
        rusqlite::Error::SqliteFailure(_, Some(message))
            if message.contains("no such table: sync_blobs")
    )
}

fn resolve_thumbnail_path(
    formats: Option<&ItemImagePaths>,
    blobs: Option<&ItemBlobPaths>,
) -> Option<String> {
    if let Some(formats) = formats {
        for path in &formats.thumbnail_paths {
            if std::path::Path::new(path).exists() {
                return Some(path.clone());
            }
        }
    }

    // Fallback: smallest available sync blob (already ordered preview-first).
    if let Some(blobs) = blobs {
        for (_, path, _) in &blobs.blobs {
            if std::path::Path::new(path).exists() {
                return Some(path.clone());
            }
        }
    }

    None
}

fn resolve_image_display_size(
    formats: Option<&ItemImagePaths>,
    blobs: Option<&ItemBlobPaths>,
) -> Option<i64> {
    if let Some(formats) = formats {
        for (path, stored_size) in &formats.image_paths {
            if std::path::Path::new(path).exists() {
                let actual = std::fs::metadata(path)
                    .map(|metadata| metadata.len() as i64)
                    .unwrap_or(*stored_size);
                return Some(actual.max(0));
            }
        }
    }

    if let Some(blobs) = blobs {
        // Display size prefers original -> compressed -> preview.
        let mut ordered: Vec<&(String, String, i64)> = blobs.blobs.iter().collect();
        ordered.sort_by_key(|(blob_type, _, _)| match blob_type.as_str() {
            "original" => 0,
            "compressed" => 1,
            _ => 2,
        });
        for (_, path, stored_size) in ordered {
            if std::path::Path::new(path).exists() {
                let actual = std::fs::metadata(path)
                    .map(|metadata| metadata.len() as i64)
                    .unwrap_or(*stored_size);
                return Some(actual.max(0));
            }
        }
    }

    None
}

fn map_item_row(row: &Row<'_>) -> rusqlite::Result<ClipboardItemDto> {
    let id: String = row.get(0)?;
    let item_type: String = row.get(1)?;
    Ok(ClipboardItemDto {
        tags: Vec::new(),
        id,
        item_type: parse_item_type(&item_type),
        title: row.get(2)?,
        preview_text: row.get(3)?,
        source_app: row.get(4)?,
        source_window: row.get(5)?,
        copied_at: row.get(6)?,
        created_at: row.get(7)?,
        relative_time: String::new(),
        size_bytes: row.get(8)?,
        is_pinned: row.get::<_, i64>(9)? == 1,
        sensitive_score: row.get(10)?,
        is_redacted: row.get::<_, i64>(11)? == 1,
        thumbnail_path: None,
    })
}

fn build_fts_query(query: &str) -> Option<String> {
    let terms = query
        .split_whitespace()
        .filter_map(|term| {
            let sanitized = term
                .chars()
                .filter(|character| character.is_alphanumeric() || *character == '_')
                .collect::<String>();
            if sanitized.is_empty() {
                None
            } else {
                Some(format!("\"{}\"", sanitized.replace('"', "\"\"")))
            }
        })
        .collect::<Vec<_>>();

    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" AND "))
    }
}

fn escape_like(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

#[cfg(test)]
mod perf_probe {
    use rusqlite::Connection;
    use std::time::Instant;

    // The aggregate plan is retained only as a regression baseline.
    const SCHEMA_A: &str = "SELECT clipboard_items.id, clipboard_items.type,
        COALESCE(clipboard_items.title, ''), COALESCE(clipboard_items.preview_text, ''),
        COALESCE(clipboard_items.source_app, ''), clipboard_items.source_window,
        clipboard_items.copied_at, clipboard_items.created_at,
        COALESCE(clipboard_items.size_bytes, 0), clipboard_items.is_pinned,
        COALESCE(clipboard_items.sensitive_score, 0),
        CASE WHEN cf_content.item_id IS NULL THEN 1 ELSE 0 END
 FROM clipboard_items
 LEFT JOIN (
     SELECT item_id
     FROM clipboard_formats
     WHERE data_kind IN ('text', 'html', 'image_file')
       AND (COALESCE(data_text, '') <> '' OR COALESCE(data_path, '') <> '')
     GROUP BY item_id
 ) AS cf_content ON cf_content.item_id = clipboard_items.id
 WHERE clipboard_items.is_deleted = 0
   AND clipboard_items.deleted_at IS NULL
   AND (?1 = '' OR clipboard_items.type = ?1)
   AND (?2 = 0 OR clipboard_items.is_pinned = 1)
 ORDER BY clipboard_items.is_pinned DESC, clipboard_items.copied_at DESC
 LIMIT ?3 OFFSET ?4";

    // Always measure the production query.
    const SCHEMA_B: &str = super::LIST_ITEMS_SQL;

    fn plan(conn: &Connection, sql: &str) -> Vec<String> {
        let mut stmt = conn
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .expect("prepare plan");
        let rows = stmt
            .query_map(rusqlite::params!["", 0i64, 200i64, 0i64], |row| {
                row.get::<_, String>(3)
            })
            .expect("query plan");
        rows.map(|row| row.expect("plan row")).collect()
    }

    /// 逐行导出全部列（含顺序），用于比较两种写法是否严格等价——
    /// 聚合校验和只能覆盖被累加的那一列，无法发现「多出/缺少整行」的偏差。
    fn dump_rows(conn: &Connection, sql: &str, type_filter: &str, pinned: i64) -> Vec<String> {
        let mut stmt = conn.prepare(sql).expect("prepare dump");
        let rows = stmt
            .query_map(
                rusqlite::params![type_filter, pinned, 200i64, 0i64],
                |row| {
                    let mut cells = Vec::with_capacity(12);
                    for index in 0..12 {
                        let cell: rusqlite::types::Value = row.get(index)?;
                        cells.push(format!("{cell:?}"));
                    }
                    Ok(cells.join("|"))
                },
            )
            .expect("query dump");
        rows.map(|row| row.expect("dump row")).collect()
    }

    /// 返回 (校验和, 单次耗时微秒)
    fn run(conn: &Connection, sql: &str, iterations: u32) -> (i64, u128) {
        let start = Instant::now();
        let mut checksum = 0i64;

        for _ in 0..iterations {
            let mut stmt = conn.prepare_cached(sql).expect("prepare");
            let mut rows = stmt
                .query(rusqlite::params!["", 0i64, 200i64, 0i64])
                .expect("query");
            while let Some(row) = rows.next().expect("row") {
                let flag: i64 = row.get(11).expect("flag");
                checksum += flag;
            }
        }

        (
            checksum,
            start.elapsed().as_micros() / u128::from(iterations),
        )
    }

    fn vm_steps(conn: &Connection, sql: &str) -> i32 {
        let mut statement = conn.prepare(sql).unwrap();
        {
            let mut rows = statement
                .query(rusqlite::params!["", 0i64, 200i64, 0i64])
                .unwrap();
            while rows.next().unwrap().is_some() {}
        }
        statement.get_status(rusqlite::StatementStatus::VmStep)
    }

    #[test]
    fn compare_list_query_plans() {
        let conn = Connection::open_in_memory().expect("open");
        conn.execute_batch(include_str!("../db/migrations/001_init.sql"))
            .expect("schema");
        conn.execute_batch(
            "ALTER TABLE clipboard_items ADD COLUMN deleted_at TEXT;
             CREATE INDEX idx_clipboard_items_active_order
               ON clipboard_items(is_pinned DESC, copied_at DESC)
               WHERE is_deleted = 0 AND deleted_at IS NULL;",
        )
        .expect("extra schema");

        // 5000 条记录，其中每 5 条有 1 条没有任何可用内容（is_redacted），
        // 其余各有 2 条格式记录 -> 约 8000 行 clipboard_formats。
        {
            let tx = conn.unchecked_transaction().expect("tx");
            for i in 0..5000 {
                tx.execute(
                    "INSERT INTO clipboard_items (id, type, title, preview_text, source_app,
                        hash, size_bytes, is_pinned, sensitive_score, copied_at, created_at,
                        updated_at, is_deleted, deleted_at)
                     VALUES (?1, 'text', ?2, ?2, 'app', ?2, 10, ?3, 0, ?4, ?4, ?4, 0, NULL)",
                    rusqlite::params![
                        format!("item-{i}"),
                        format!("title {i}"),
                        if i % 7 == 0 { 1i64 } else { 0i64 },
                        format!("2026-01-01T00:00:{:02}Z", i % 60),
                    ],
                )
                .expect("insert item");

                if i % 5 != 0 {
                    for kind in ["text", "html"] {
                        tx.execute(
                            "INSERT INTO clipboard_formats (id, item_id, format_name, mime_type,
                                data_kind, data_text, data_path, size_bytes, priority, created_at)
                             VALUES (?1, ?2, ?3, 'text/plain', ?3, ?4, NULL, 10, 0, '2026-01-01T00:00:00Z')",
                            rusqlite::params![
                                format!("fmt-{i}-{kind}"),
                                format!("item-{i}"),
                                kind,
                                format!("body {i}"),
                            ],
                        )
                        .expect("insert format");
                    }
                }
            }
            tx.commit().expect("commit");
        }

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM clipboard_formats", [], |row| {
                row.get(0)
            })
            .expect("count");
        println!("PROBE formats_rows={count}");

        println!("PROBE plan_A:");
        for line in plan(&conn, SCHEMA_A) {
            println!("PROBE   {line}");
        }
        let plan_b = plan(&conn, SCHEMA_B);
        println!("PROBE plan_B:");
        for line in &plan_b {
            println!("PROBE   {line}");
        }

        let steps_a = vm_steps(&conn, SCHEMA_A);
        let steps_b = vm_steps(&conn, SCHEMA_B);
        println!("PROBE vm_steps_aggregate={steps_a} vm_steps_indexed={steps_b}");
        assert!(
            steps_b * 4 < steps_a,
            "page query must not process every format: {steps_b} vs {steps_a}"
        );

        // 预热
        let _ = run(&conn, SCHEMA_A, 5);
        let _ = run(&conn, SCHEMA_B, 5);

        let (sum_a, us_a) = run(&conn, SCHEMA_A, 200);
        let (sum_b, us_b) = run(&conn, SCHEMA_B, 200);
        println!("PROBE result_A sum={sum_a} us_per_query={us_a}");
        println!("PROBE result_B sum={sum_b} us_per_query={us_b}");

        assert_eq!(sum_a, sum_b, "两种写法必须返回相同结果");

        // 逐行、逐列比较：JOIN 聚合改写必须与 NOT EXISTS 写法返回完全相同的行集。
        // ORDER BY 的并列键（秒级 copied_at）在不同计划下不保证顺序一致，
        // 故比较行多重集（数量 + 每列取值），而不是绝对顺序。
        for (type_filter, pinned) in [("", 0i64), ("text", 0i64), ("", 1i64)] {
            let mut rows_a = dump_rows(&conn, SCHEMA_A, type_filter, pinned);
            let mut rows_b = dump_rows(&conn, SCHEMA_B, type_filter, pinned);
            assert_eq!(
                rows_a.len(),
                200,
                "LIMIT 200 应返回 200 行 (type={type_filter:?}, pinned={pinned})"
            );
            rows_a.sort();
            rows_b.sort();
            assert_eq!(
                rows_a, rows_b,
                "两种写法的结果集必须逐行、逐列相同 (type={type_filter:?}, pinned={pinned})"
            );
        }
    }
}

#[cfg(test)]
mod recent_order_tests {
    use super::*;

    fn database() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(include_str!("../db/migrations/001_init.sql"))
            .unwrap();
        connection
            .execute_batch(include_str!("../db/migrations/002_fts.sql"))
            .unwrap();
        connection
            .execute_batch("ALTER TABLE clipboard_items ADD COLUMN deleted_at TEXT;")
            .unwrap();
        for (id, pinned, copied) in [
            ("pinned-old", true, "2026-01-01T00:00:00Z"),
            ("recent", false, "2026-11-11T00:00:00Z"),
            ("pinned-new", true, "2026-02-01T00:00:00Z"),
        ] {
            connection.execute("INSERT INTO clipboard_items (id,type,title,preview_text,source_app,hash,size_bytes,is_pinned,sensitive_score,copied_at,created_at,updated_at,is_deleted) VALUES (?1,'text','match %','match %','synthetic',?1,10,?2,0,?3,?3,?3,0)", params![id,pinned,copied]).unwrap();
            connection
                .execute(
                    "INSERT INTO clipboard_items_fts (item_id, title) VALUES (?1, 'indexonly')",
                    [id],
                )
                .unwrap();
        }
        connection
    }

    #[test]
    fn recent_order_is_applied_before_limit_and_keeps_manager_order() {
        let connection = database();
        assert_eq!(
            load_recent_items(&connection, false, 1).unwrap()[0].id,
            "recent"
        );
        assert_eq!(
            load_items(&connection, "", false, 1, 0).unwrap()[0].id,
            "pinned-new"
        );
        let pins = load_recent_items(&connection, true, 10).unwrap();
        assert_eq!(
            pins.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(),
            ["pinned-new", "pinned-old"]
        );
    }

    #[test]
    fn recent_search_orders_both_fts_and_literal_fallback_before_limit() {
        let connection = database();
        for query in ["indexonly", "match", "%"] {
            assert_eq!(
                search_recent_items(&connection, query, false, 1).unwrap()[0].id,
                "recent"
            );
            assert_eq!(
                search_items(&connection, query, "", false, 1, 0).unwrap()[0].id,
                "pinned-new"
            );
            assert_eq!(
                search_recent_items(&connection, query, true, 1).unwrap()[0].id,
                "pinned-new"
            );
        }
    }
}
