use crate::error::CliplyError;
use crate::models::settings::CliplyImageSyncSettings;
use crate::platform::ImageSnapshot;
use crate::services::hash_service;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::DynamicImage;
use std::fs;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Manager};
use time::macros::format_description;
use time::OffsetDateTime;

#[derive(Debug, Clone)]
pub struct StoredImageBlob {
    pub image_path: PathBuf,
    pub thumbnail_path: PathBuf,
    pub size_bytes: i64,
    pub extension: String,
    pub mime_type: String,
}

#[derive(Debug, Clone)]
pub struct PreparedSyncImageBlob {
    pub blob_type: String,
    pub local_path: PathBuf,
    pub size_bytes: i64,
    pub hash: String,
}

/// Owns only newly created files until their preparation or database write succeeds.
#[derive(Default)]
pub(crate) struct PendingBlobFiles {
    paths: Vec<PathBuf>,
}

impl PendingBlobFiles {
    fn reserve(&mut self, path: &Path) -> Result<(), CliplyError> {
        // Never overwrite or remove an existing file, even on an id collision.
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        self.track_created(path);
        Ok(())
    }

    pub(crate) fn track_created(&mut self, path: &Path) {
        self.paths.push(path.to_path_buf());
    }

    pub(crate) fn commit(mut self) {
        self.paths.clear();
    }
}

impl Drop for PendingBlobFiles {
    fn drop(&mut self) {
        for path in &self.paths {
            let _ = fs::remove_file(path);
        }
    }
}

pub fn store_image(
    app: &AppHandle,
    id: &str,
    image: &ImageSnapshot,
) -> Result<StoredImageBlob, CliplyError> {
    let image_dir = blob_dir(app, "images")?;
    let thumbnail_dir = blob_dir(app, "thumbnails")?;
    store_image_in(&image_dir, &thumbnail_dir, id, image)
}

fn store_image_in(
    image_dir: &Path,
    thumbnail_dir: &Path,
    id: &str,
    image: &ImageSnapshot,
) -> Result<StoredImageBlob, CliplyError> {
    let thumbnail_path = thumbnail_dir.join(format!("{id}.png"));
    let mut pending = PendingBlobFiles::default();
    pending.reserve(&thumbnail_path)?;

    // Decode once from memory: the same decoded image feeds both the PNG on
    // disk (a fraction of the raw BMP size) and the thumbnail, instead of
    // writing the BMP and re-reading it from disk to thumbnail it.
    match image::load_from_memory(&image.bytes) {
        Ok(decoded) => {
            let image_path = image_dir.join(format!("{id}.png"));
            pending.reserve(&image_path)?;
            decoded
                .save(&image_path)
                .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))?;
            let size_bytes = fs::metadata(&image_path)
                .map(|metadata| metadata.len() as i64)
                .unwrap_or(image.bytes.len() as i64);
            write_thumbnail_from_image(&decoded, &thumbnail_path)?;
            pending.commit();
            Ok(StoredImageBlob {
                image_path,
                thumbnail_path,
                size_bytes,
                extension: "png".to_string(),
                mime_type: "image/png".to_string(),
            })
        }
        // Unknown encoding: keep the original bytes untouched so nothing is lost.
        Err(_) => {
            let image_path = image_dir.join(format!("{id}.{}", image.extension));
            pending.reserve(&image_path)?;
            fs::write(&image_path, &image.bytes)?;
            write_thumbnail(&image_path, &thumbnail_path)?;
            pending.commit();
            Ok(StoredImageBlob {
                image_path,
                thumbnail_path,
                size_bytes: image.bytes.len() as i64,
                extension: image.extension.clone(),
                mime_type: image.mime_type.clone(),
            })
        }
    }
}

pub fn prepare_image_sync_blobs(
    app: &AppHandle,
    id: &str,
    original_path: &Path,
    original_size_bytes: i64,
    settings: &CliplyImageSyncSettings,
) -> Result<Vec<PreparedSyncImageBlob>, CliplyError> {
    let mode = normalized_image_sync_mode(settings.mode.as_str());
    if mode == "metadata-only" {
        return Ok(Vec::new());
    }

    let sync_dir = blob_dir(app, "sync-images")?;
    prepare_image_sync_blobs_in(&sync_dir, id, original_path, original_size_bytes, settings)
}

fn prepare_image_sync_blobs_in(
    sync_dir: &Path,
    id: &str,
    original_path: &Path,
    original_size_bytes: i64,
    settings: &CliplyImageSyncSettings,
) -> Result<Vec<PreparedSyncImageBlob>, CliplyError> {
    let mode = normalized_image_sync_mode(settings.mode.as_str());
    let max_size_bytes = i64::from(settings.max_image_size_mb.clamp(1, 512)) * 1024 * 1024;
    let mut blobs = Vec::new();
    let mut pending = PendingBlobFiles::default();

    if matches!(mode, "original" | "original-with-preview") && original_size_bytes <= max_size_bytes
    {
        let original_blob = if settings.strip_metadata {
            let output_path = sync_dir.join(format!("{id}-original.png"));
            pending.reserve(&output_path)?;
            write_png_variant(original_path, &output_path, None)?;
            read_prepared_blob("original", output_path)?
        } else {
            read_prepared_blob("original", original_path.to_path_buf())?
        };
        if original_blob.size_bytes <= max_size_bytes {
            blobs.push(original_blob);
        } else if settings.strip_metadata {
            let _ = fs::remove_file(&original_blob.local_path);
        }
    }

    if matches!(mode, "compressed" | "original-with-preview") {
        let blob_type = if mode == "compressed" {
            "compressed"
        } else {
            "preview"
        };
        let output_path = sync_dir.join(format!("{id}-{blob_type}.jpg"));
        pending.reserve(&output_path)?;
        write_jpeg_variant(
            original_path,
            &output_path,
            Some(settings.max_dimension.clamp(256, 8192)),
            settings.quality.clamp(40, 95),
        )?;
        let compressed_blob = read_prepared_blob(blob_type, output_path)?;
        if compressed_blob.size_bytes <= max_size_bytes {
            blobs.push(compressed_blob);
        } else {
            let _ = fs::remove_file(&compressed_blob.local_path);
        }
    }

    pending.commit();
    Ok(blobs)
}

fn blob_dir(app: &AppHandle, child: &str) -> Result<PathBuf, CliplyError> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))?;
    let dir = app_data_dir.join("blobs").join(child);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Copies a stored image blob to a short-lived, friendly-named file in the
/// system temp directory. The copy is what Cliply publishes as CF_HDROP and
/// path text when pasting image items, so external apps never touch (or move)
/// the internal blob itself.
pub fn materialize_clipboard_image_copy(
    source_path: &Path,
    item_id: &str,
) -> Result<PathBuf, CliplyError> {
    let export_dir = std::env::temp_dir().join("Cliply").join("clipboard");
    fs::create_dir_all(&export_dir)?;

    let extension = source_path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| "png".to_string());
    let stamp_format = format_description!("[year][month][day]-[hour][minute][second]");
    let stamp = OffsetDateTime::now_utc()
        .format(&stamp_format)
        .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))?;
    let short_id: String = item_id
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .take(8)
        .collect();
    let destination = export_dir.join(format!("Cliply-{stamp}-{short_id}.{extension}"));

    fs::copy(source_path, &destination)?;
    Ok(destination)
}

/// Removes clipboard image copies older than `max_age`. Returns how many
/// files were removed; failures are ignored because the system temp directory
/// is reclaimed anyway.
pub fn cleanup_clipboard_image_copies(max_age: Duration) -> usize {
    let export_dir = std::env::temp_dir().join("Cliply").join("clipboard");
    let Ok(entries) = fs::read_dir(&export_dir) else {
        return 0;
    };
    let cutoff = SystemTime::now()
        .checked_sub(max_age)
        .unwrap_or(SystemTime::UNIX_EPOCH);

    let mut removed = 0;
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        let expired = metadata
            .modified()
            .ok()
            .map(|modified| modified < cutoff)
            .unwrap_or(false);
        if expired && fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }

    removed
}

fn write_thumbnail(image_path: &Path, thumbnail_path: &Path) -> Result<(), CliplyError> {
    let image = image::open(image_path)
        .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))?;
    write_thumbnail_from_image(&image, thumbnail_path)
}

fn write_thumbnail_from_image(
    image: &DynamicImage,
    thumbnail_path: &Path,
) -> Result<(), CliplyError> {
    // Triangle is visually equivalent at thumbnail size and much cheaper than
    // Lanczos3 for multi-megapixel screenshots.
    let thumbnail = image.resize(360, 260, FilterType::Triangle);
    thumbnail
        .save(thumbnail_path)
        .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))?;
    Ok(())
}

fn normalized_image_sync_mode(mode: &str) -> &'static str {
    match mode {
        "compressed" => "compressed",
        "original" => "original",
        "original-with-preview" => "original-with-preview",
        _ => "metadata-only",
    }
}

fn write_png_variant(
    input_path: &Path,
    output_path: &Path,
    max_dimension: Option<u32>,
) -> Result<(), CliplyError> {
    let image = resized_image(input_path, max_dimension)?;
    image
        .save(output_path)
        .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))?;
    Ok(())
}

fn write_jpeg_variant(
    input_path: &Path,
    output_path: &Path,
    max_dimension: Option<u32>,
    quality: u8,
) -> Result<(), CliplyError> {
    let image = resized_image(input_path, max_dimension)?;
    let file = File::create(output_path)?;
    let mut encoder = JpegEncoder::new_with_quality(file, quality);
    encoder
        .encode_image(&image)
        .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))?;
    Ok(())
}

fn resized_image(
    input_path: &Path,
    max_dimension: Option<u32>,
) -> Result<DynamicImage, CliplyError> {
    let image = image::open(input_path)
        .map_err(|error| CliplyError::StorageUnavailable(error.to_string()))?;
    let Some(max_dimension) = max_dimension else {
        return Ok(image);
    };

    if image.width() <= max_dimension && image.height() <= max_dimension {
        return Ok(image);
    }

    Ok(image.resize(max_dimension, max_dimension, FilterType::Lanczos3))
}

fn read_prepared_blob(
    blob_type: &str,
    local_path: PathBuf,
) -> Result<PreparedSyncImageBlob, CliplyError> {
    let bytes = fs::read(&local_path)?;
    Ok(PreparedSyncImageBlob {
        blob_type: blob_type.to_string(),
        local_path,
        size_bytes: bytes.len() as i64,
        hash: hash_service::stable_bytes_hash(&bytes),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_thumbnail_removes_both_partial_files() {
        let root = std::env::temp_dir().join(format!("cliply-blob-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let image = ImageSnapshot {
            width: 1,
            height: 1,
            bytes: vec![0, 1, 2],
            mime_type: "image/bmp".into(),
            extension: "bmp".into(),
        };
        assert!(store_image_in(&root, &root, "bad", &image).is_err());
        assert!(!root.join("bad.bmp").exists());
        assert!(!root.join("bad.png").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_sync_preparation_preserves_input_and_removes_new_variants() {
        for strip_metadata in [false, true] {
            let root = std::env::temp_dir()
                .join(format!("cliply-sync-blob-test-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&root).unwrap();
            let original = root.join("input.png");
            DynamicImage::new_rgb8(2, 2).save(&original).unwrap();
            let input = fs::read(&original).unwrap();
            // A preexisting destination forces failure after preparing the original.
            let occupied = root.join("item-preview.jpg");
            fs::write(&occupied, b"keep").unwrap();
            let settings = CliplyImageSyncSettings {
                mode: "original-with-preview".into(),
                strip_metadata,
                ..Default::default()
            };
            assert!(prepare_image_sync_blobs_in(
                &root,
                "item",
                &original,
                input.len() as i64,
                &settings
            )
            .is_err());
            assert_eq!(fs::read(&original).unwrap(), input);
            assert_eq!(fs::read(&occupied).unwrap(), b"keep");
            assert!(!root.join("item-original.png").exists());
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn file_ownership_is_released_only_on_commit() {
        let root =
            std::env::temp_dir().join(format!("cliply-pending-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("file");
        {
            let mut pending = PendingBlobFiles::default();
            pending.reserve(&path).unwrap();
            fs::write(&path, b"partial").unwrap();
        }
        assert!(!path.exists());
        let mut pending = PendingBlobFiles::default();
        pending.reserve(&path).unwrap();
        pending.commit();
        assert!(path.exists());
        fs::remove_dir_all(root).unwrap();
    }
}
