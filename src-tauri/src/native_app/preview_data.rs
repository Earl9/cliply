use super::*;
use crate::models::clipboard_item::ClipboardItemType;

pub(super) fn item(index: usize) -> ClipboardItemDto {
    let examples = [
        (
            "欢迎使用 Cliply",
            "保存和管理复制的文本、链接及图片。",
            "文本编辑器",
            ClipboardItemType::Text,
        ),
        (
            "项目文档",
            "https://github.com/DEEIX-AI/cpui",
            "浏览器",
            ClipboardItemType::Link,
        ),
        (
            "Rust 异步消息",
            "let message = receiver.try_recv()?;",
            "Visual Studio Code",
            ClipboardItemType::Code,
        ),
    ];
    let (title, text, source, kind) = &examples[index % examples.len()];
    ClipboardItemDto {
        id: format!("item-{index}"),
        item_type: kind.clone(),
        title: (*title).into(),
        preview_text: (*text).into(),
        source_app: (*source).into(),
        source_window: None,
        copied_at: "2026-12-05 10:00".into(),
        created_at: "2026-12-05 10:00".into(),
        relative_time: "刚刚".into(),
        size_bytes: 128,
        is_pinned: index == 0,
        sensitive_score: 0,
        is_redacted: false,
        tags: vec![],
        thumbnail_path: None,
    }
}

pub(super) fn state(mode: WindowPresentation) -> CliplyApp {
    let host = Arc::new(NativeHost::default());
    let (app, events) = AppContext::new(
        std::env::temp_dir().join("cliply-offscreen-unused"),
        host.clone(),
    );
    let settings = CliplySettings {
        default_window_presentation: mode,
        ..Default::default()
    };
    let mut state = CliplyApp::state(app, host, events, settings).unwrap();
    state.items = (0..40).map(item).collect();
    state.sync.accept(
        crate::services::remote_sync_service::RemoteSyncStatus {
            provider: crate::services::sync_storage_provider::SyncProviderConfig::Disabled,
            saved_provider_configs: Default::default(),
            manifest_exists: false,
            last_synced_at: None,
            last_status: None,
            last_error: None,
            snapshot_count: 0,
            auto_sync_enabled: false,
            auto_sync_interval_minutes: 15,
            sync_password_saved: false,
            sync_password_updated_at: None,
            last_auto_sync_at: None,
            pending_item_count: 0,
            pending_tombstone_count: 0,
            pending_event_count: 0,
            pending_blob_count: 0,
            full_export_required: false,
            last_queue_abandoned_at: None,
            last_abandoned_item_count: 0,
            last_abandoned_tombstone_count: 0,
            last_abandoned_event_count: 0,
            last_abandoned_blob_count: 0,
        },
        true,
    );
    state.selected = Some("item-0".into());
    state.detail = Some(ClipboardItemDetailDto { item: item(0), full_text: Some("剪贴板历史记录管理。\n\n可通过搜索查找历史记录、固定常用内容，或按 Enter 粘贴至目标应用。\n\n历史记录默认保存在本地。".into()), thumbnail_path: None, image_path: None, image_width: None, image_height: None, formats: vec![] });
    state
}

/// 图片只在内存中合成，四角标记和中心正圆用于检查裁切、拉伸与透明背景。
pub(super) fn image_state(width: u32, height: u32) -> CliplyApp {
    let transparent = width <= 80 && height <= 80;
    let edge = (width.min(height) / 6).max(2);
    let radius = i64::from(width.min(height) / 4);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let dx = i64::from(x) - i64::from(width / 2);
            let dy = i64::from(y) - i64::from(height / 2);
            let color = if x < edge && y < edge {
                [226, 72, 72, 255]
            } else if x >= width - edge && y < edge {
                [42, 161, 106, 255]
            } else if x < edge && y >= height - edge {
                [224, 159, 30, 255]
            } else if x >= width - edge && y >= height - edge {
                [144, 86, 209, 255]
            } else if dx * dx + dy * dy <= radius * radius {
                [44, 114, 218, 255]
            } else if transparent {
                [0, 0, 0, 0]
            } else {
                [239, 244, 250, 255]
            };
            pixels.extend_from_slice(&color);
        }
    }
    let bitmap = cpui::Bitmap::from_rgba(width, height, pixels).unwrap();
    let mut state = state(WindowPresentation::Manager);
    let label = if transparent {
        "小尺寸透明图片"
    } else if width > height {
        "横向图片"
    } else {
        "纵向图片"
    };
    let mut record = item(0);
    record.item_type = ClipboardItemType::Image;
    record.title = format!("图片比例检查 · {label}");
    record.preview_text = format!("{width} × {height} · 四角标记与中心正圆");
    record.size_bytes = i64::from(width) * i64::from(height) * 4;
    record.source_app = "隔离预览".into();
    let thumbnail_key = format!("preview-memory://{width}x{height}");
    record.thumbnail_path = Some(thumbnail_key.clone());
    state.images.accept(thumbnail_key, Ok(bitmap.clone()));
    state.images.preview = Some(bitmap);
    state.images.zoom = 1.0;
    state.items[0] = record.clone();
    state.detail = Some(ClipboardItemDetailDto {
        item: record,
        full_text: None,
        thumbnail_path: None,
        image_path: None,
        image_width: Some(width),
        image_height: Some(height),
        formats: vec![],
    });
    state.list_running = true;
    state.loading = false;
    state
}
