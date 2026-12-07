use super::{CliplyApp, ItemAction, ViewMessage};
use crate::models::clipboard_item::ClipboardItemType;
use cpui::{Bitmap, IconName, Key, Rect, Sizing, Ui};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Default)]
pub(super) struct Images {
    cache: HashMap<String, Option<Bitmap>>,
    order: VecDeque<String>,
    pending: HashSet<String>,
    pub preview: Option<Bitmap>,
    pub preview_error: Option<String>,
    pub zoom: f64,
    pub viewer_requested: bool,
}

impl Images {
    pub fn accept(&mut self, path: String, result: Result<Bitmap, String>) {
        self.pending.remove(&path);
        self.order.push_back(path.clone());
        self.cache.insert(path, result.ok());
        while self.order.len() > 64 {
            if let Some(path) = self.order.pop_front() {
                self.cache.remove(&path);
            }
        }
    }
}

fn decode(path: &str, dimension: u32) -> Result<Bitmap, String> {
    let mut reader = image::ImageReader::open(path)
        .map_err(|error| format!("无法打开图片：{error}"))?
        .with_guessed_format()
        .map_err(|error| format!("无法识别图片：{error}"))?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let original = reader
        .decode()
        .map_err(|error| format!("无法解码图片：{error}"))?;
    // thumbnail 也会放大小图；只对超过解码预览上限的图片执行缩小。
    let image = if original.width() > dimension || original.height() > dimension {
        original.thumbnail(dimension, dimension).to_rgba8()
    } else {
        original.to_rgba8()
    };
    Bitmap::from_rgba(image.width(), image.height(), image.into_raw())
        .ok_or_else(|| "图片像素数据无效".into())
}

/// 同时约束宽高，完整展示图片；小图保持原始大小，避免默认放大变糊。
fn fitted_size(image: &Bitmap, width: f32, height: f32) -> (f32, f32) {
    let (source_width, source_height) = image.size();
    let (source_width, source_height) = (source_width.max(1) as f32, source_height.max(1) as f32);
    let scale = (width.max(1.0) / source_width)
        .min(height.max(1.0) / source_height)
        .min(1.0);
    (source_width * scale, source_height * scale)
}

fn checkerboard(ui: &mut Ui<'_>) {
    ui.canvas(Sizing::FILL, Sizing::FILL).paint(|p| {
        let (width, height) = p.size();
        let theme = *p.theme();
        p.rect(Rect::new(0.0, 0.0, width, height), theme.surface);
        for row in 0..(height / 12.0).ceil() as u32 {
            for column in 0..(width / 12.0).ceil() as u32 {
                if (row + column) % 2 == 0 {
                    p.rect(
                        Rect::new(column as f32 * 12.0, row as f32 * 12.0, 12.0, 12.0),
                        theme.muted,
                    );
                }
            }
        }
    });
}

fn code_preview(text: &str) -> (&str, bool) {
    let (mut units, mut lines) = (0, 1);
    for (offset, ch) in text.char_indices() {
        if units + ch.len_utf16() > 32_768 || (ch == '\n' && lines == 300) {
            return (&text[..offset], true);
        }
        units += ch.len_utf16();
        if ch == '\n' {
            lines += 1;
        }
    }
    (text, false)
}

impl CliplyApp {
    pub(super) fn load_image(&mut self) {
        self.images.preview = None;
        self.images.preview_error = None;
        let Some(detail) = &self.detail else {
            return;
        };
        let Some(path) = detail
            .image_path
            .as_ref()
            .or(detail.thumbnail_path.as_ref())
            .cloned()
        else {
            if detail.item.item_type == ClipboardItemType::Image {
                self.images.preview_error = Some("当前设备未保存此图片".into());
            }
            return;
        };
        let id = detail.item.id.clone();
        let request = self.detail_request;
        if let Err(error) = self.tasks.submit(move |_| {
            Ok(ViewMessage::Image {
                id,
                request,
                result: decode(&path, 4096),
            })
        }) {
            self.images.preview_error = Some(error);
        }
    }

    pub(super) fn list(&mut self, ui: &mut Ui<'_>) {
        if self.items.is_empty() {
            ui.column().fill().p(20).gap(8).children(|ui| {
                ui.text(if self.loading {
                    "正在加载…"
                } else if self.query.is_empty() {
                    "暂无剪贴板记录"
                } else {
                    "未找到匹配记录"
                })
                .text_size(16);
                ui.text(if self.settings.pause_monitoring {
                    "剪贴板监听已暂停，可通过系统托盘或设置恢复。"
                } else {
                    "复制的文本、链接和图片将按保存设置记录于此。"
                })
                .muted();
                if (!self.query.is_empty() || !self.filter.is_empty() || self.pinned_only)
                    && ui.button("重置搜索与筛选").outline().clicked()
                {
                    self.reset_filters();
                }
            });
            return;
        }
        let mut selected = None;
        let mut action = None;
        let mut menu_action = None;
        let mut thumbnails = Vec::new();
        let theme = ui.theme();
        let search_focused = self
            .search_response
            .as_ref()
            .is_some_and(|response| response.focused());
        let list = ui
            .list(self.items.len())
            .row_height(84)
            .fill()
            .show(|ui, index| {
                let item = &self.items[index];
                ui.key(&item.id, |ui| {
                    let is_selected = self.selected.as_ref() == Some(&item.id);
                    let title = if item.is_redacted {
                        "内容已隐藏"
                    } else if item.title.is_empty() {
                        &item.preview_text
                    } else {
                        &item.title
                    };
                    let title = single_line(title, 160);
                    let (kind, icon) = item_kind(&item.item_type);
                    ui.column().fill().px(8).py(3).children(|ui| {
                        ui.stack().fill().children(|ui| {
                            // 整行共享点击、右键与键盘焦点，文字和缩略图不抢占事件。
                            let response = ui
                                .canvas(Sizing::FILL, Sizing::FILL)
                                .keys(&[Key::Space])
                                .rounded(8)
                                .aria_role(cpui::accesskit::Role::Button)
                                .aria_label(format!("{title}，{kind}，{}", item.source_app))
                                .aria_value(if is_selected {
                                    "已选中"
                                } else {
                                    "未选中"
                                })
                                .paint(|p| {
                                    let (width, height) = p.size();
                                    let background = if is_selected {
                                        theme.surface.mix(theme.accent, 0.10).alpha(0.90)
                                    } else if p.response().hovered() {
                                        theme.muted
                                    } else {
                                        theme.surface.alpha(if theme.is_dark() {
                                            0.84
                                        } else {
                                            0.68
                                        })
                                    };
                                    p.rounded(Rect::new(0.0, 0.0, width, height), 8.0, background);
                                    if is_selected {
                                        p.rounded(
                                            Rect::new(0.0, 15.0, 3.0, (height - 30.0).max(0.0)),
                                            1.5,
                                            theme.accent,
                                        );
                                    }
                                });
                            ui.row()
                                .fill()
                                .px(12)
                                .py(9)
                                .gap(10)
                                .items_center()
                                .children(|ui| {
                                    if let Some(path) = &item.thumbnail_path {
                                        if let Some(Some(bitmap)) = self.images.cache.get(path) {
                                            let (width, height) = fitted_size(bitmap, 36.0, 36.0);
                                            ui.column().w(36).h(36).center().children(|ui| {
                                                ui.image(bitmap).size(width, height);
                                            });
                                        } else {
                                            ui.icon(icon)
                                                .size(24)
                                                .text_color(theme.muted_foreground);
                                            if !self.images.cache.contains_key(path)
                                                && !self.images.pending.contains(path)
                                            {
                                                thumbnails.push(path.clone());
                                            }
                                        }
                                    } else {
                                        ui.icon(icon).size(20).text_color(theme.muted_foreground);
                                    }
                                    ui.column().w_fill().gap(3).children(|ui| {
                                        ui.text(&title).w_fill().font_semibold().truncate();
                                        if !item.is_redacted {
                                            ui.text(single_line(&item.preview_text, 200))
                                                .w_fill()
                                                .text_size(12)
                                                .muted()
                                                .truncate();
                                        }
                                        ui.row().w_fill().gap(8).children(|ui| {
                                            ui.text(format!("{kind} · {}", item.source_app))
                                                .w_fill()
                                                .text_size(12)
                                                .muted()
                                                .truncate();
                                            ui.text(&item.relative_time).text_size(12).muted();
                                        });
                                    });
                                    ui.column().gap(2).children(|ui| {
                                        let pin = ui
                                            .button(if item.is_pinned {
                                                "取消固定"
                                            } else {
                                                "固定"
                                            })
                                            .icon(IconName::Pin)
                                            .icon_only()
                                            .small()
                                            .tooltip(if item.is_pinned {
                                                "取消固定"
                                            } else {
                                                "固定记录"
                                            });
                                        let pin = if item.is_pinned {
                                            pin.primary()
                                        } else {
                                            pin.ghost()
                                        };
                                        if pin.clicked() {
                                            selected = Some(item.id.clone());
                                            action = Some(ItemAction::Pin);
                                        }
                                        let more = ui
                                            .button("记录操作")
                                            .icon(IconName::More)
                                            .icon_only()
                                            .small()
                                            .ghost()
                                            .tooltip("记录操作")
                                            .response();
                                        ui.dropdown_menu(&more).children(|ui| {
                                            if let Some(action) =
                                                super::menus::record_menu(ui, item)
                                            {
                                                menu_action = Some((item.clone(), action));
                                            }
                                        });
                                    });
                                });
                            if self.scroll_selection && is_selected && !search_focused {
                                ui.focus(&response);
                            }
                            if response.focused() && ui.input().keys.contains(&Key::Tab) {
                                selected = Some(item.id.clone());
                            }
                            if response.clicked()
                                || response.secondary_clicked()
                                || ui.key_pressed_on(&response, Key::Space)
                            {
                                selected = Some(item.id.clone());
                            }
                            // 两种模式均在完整双击释放后粘贴，避免第一次点击就隐藏，
                            // 使第二次点击落到面板后方的其他应用。
                            if response.double_clicked() {
                                selected = Some(item.id.clone());
                                action = Some(if ui.input().shift {
                                    ItemAction::PastePlain
                                } else {
                                    ItemAction::Paste
                                });
                            }
                            ui.context_menu(&response).children(|ui| {
                                if let Some(action) = super::menus::record_menu(ui, item) {
                                    menu_action = Some((item.clone(), action));
                                }
                            });
                        });
                    });
                });
            });
        self.list_response = Some(list);
        if self.scroll_selection {
            self.scroll_selection = false;
            if let Some(index) = self
                .items
                .iter()
                .position(|item| self.selected.as_ref() == Some(&item.id))
            {
                ui.scroll_to_row(&list, index);
            }
        }
        for path in thumbnails {
            self.images.pending.insert(path.clone());
            let task_path = path.clone();
            if let Err(error) = self.tasks.submit(move |_| {
                Ok(ViewMessage::Thumbnail {
                    path: task_path.clone(),
                    result: decode(&task_path, 96),
                })
            }) {
                self.images.pending.remove(&path);
                self.error = Some(error);
            }
        }
        if let Some(id) = selected {
            self.select(id);
        }
        if let Some(action) = action {
            self.perform(action);
        }
        if let Some((item, action)) = menu_action {
            self.record_menu_action(ui, item, action);
        }
    }

    pub(super) fn detail(&mut self, ui: &mut Ui<'_>) {
        let inset = if ui.available_width() < 600.0 { 16 } else { 24 };
        let mut retry = false;
        ui.scroll().fill().p(inset).gap(12).children(|ui| {
            if let Some(detail) = &self.detail {
                ui.row().w_fill().gap(8).children(|ui| {
                    let (kind, icon) = item_kind(&detail.item.item_type);
                    ui.badge(kind).icon(icon);
                    if detail.item.is_pinned {
                        ui.badge("已固定").icon(IconName::Pin);
                    }
                    ui.spacer();
                    ui.text(&detail.item.relative_time).text_size(12).muted();
                });
                ui.text(&detail.item.title)
                    .text_size(20)
                    .font_semibold()
                    .selectable();
                ui.text(format!("来源应用：{}", detail.item.source_app))
                    .text_size(12)
                    .muted();
                if detail.item.is_redacted {
                    ui.alert("此记录仅包含摘要信息，当前设备未保存可粘贴的原始内容。");
                }
                if detail.item.sensitive_score > 0 {
                    ui.alert("此记录可能包含敏感信息，请在复制或同步前确认内容。");
                }
                ui.separator();
                let mut open_image = false;
                ui.row().w_fill().gap(8).items_center().children(|ui| {
                    ui.text("内容预览").text_size(12).font_semibold();
                    ui.spacer();
                    if self.images.preview.is_some() {
                        open_image = ui.button("查看图片").small().outline().clicked();
                    }
                    if let Some(format) = detail.formats.first() {
                        ui.text(&format.format_name)
                            .text_size(11)
                            .muted()
                            .truncate();
                    }
                });
                if let Some(image) = &self.images.preview {
                    let preview_height = (ui.window_size().1 - 380.0).clamp(160.0, 300.0);
                    let (width, height) =
                        fitted_size(image, ui.available_width() - 24.0, preview_height - 24.0);
                    let clicked = ui
                        .stack()
                        .w_fill()
                        .h(preview_height)
                        .rounded(8)
                        .overflow_hidden()
                        .children(|ui| {
                            checkerboard(ui);
                            ui.column().fill().center().children(|ui| {
                                ui.image(image)
                                    .size(width, height)
                                    .alt("图片内容预览")
                                    .response()
                                    .clicked()
                            })
                        });
                    if clicked || open_image {
                        self.images.zoom = 1.0;
                        self.images.viewer_requested = true;
                        ui.open_dialog("image-viewer");
                    }
                } else if detail.item.item_type == ClipboardItemType::Image {
                    ui.text(self.images.preview_error.as_deref().unwrap_or(
                        if detail.image_path.is_some() {
                            "正在加载图片…"
                        } else {
                            "当前设备未保存此图片"
                        },
                    ))
                    .muted();
                    if self.images.preview_error.is_some() {
                        retry = ui.button("重新加载图片").outline().clicked();
                    }
                } else {
                    let text = detail
                        .full_text
                        .as_deref()
                        .unwrap_or(&detail.item.preview_text);
                    let theme = ui.theme();
                    ui.column()
                        .w_fill()
                        .min_h(96)
                        .p(16)
                        .bg(theme
                            .surface
                            .alpha(if theme.is_dark() { 0.92 } else { 0.86 }))
                        .border(1, theme.border)
                        .rounded(8)
                        .children(|ui| {
                            if detail.item.item_type == ClipboardItemType::Code {
                                let (preview, truncated) = code_preview(text);
                                for (index, line) in preview.split('\n').enumerate() {
                                    ui.row().w_fill().gap(12).children(|ui| {
                                        ui.text(format!("{:>3}", index + 1))
                                            .mono()
                                            .muted()
                                            .text_size(12)
                                            .w(30);
                                        ui.text(if line.is_empty() { " " } else { line })
                                            .mono()
                                            .selectable()
                                            .w_fill()
                                            .text_size(13);
                                    });
                                }
                                if truncated {
                                    ui.text("当前仅显示部分代码，复制或粘贴时将使用完整内容。")
                                        .muted()
                                        .text_size(12);
                                }
                            } else {
                                if detail.item.item_type == ClipboardItemType::Link {
                                    if let Ok(url) = url::Url::parse(text) {
                                        if let Some(host) = url.host_str() {
                                            ui.text(host).font_semibold();
                                        }
                                    }
                                }
                                ui.text(text).selectable().w_fill().text_size(14);
                            }
                        });
                }
                ui.separator();
                ui.text("记录信息").font_semibold().text_size(12);
                ui.text(format!("复制时间  {}", detail.item.copied_at))
                    .muted()
                    .text_size(12);
                ui.text(format!("内容大小  {} 字节", detail.item.size_bytes))
                    .muted()
                    .text_size(12);
                if let Some(window) = &detail.item.source_window {
                    ui.text(format!("来源窗口  {window}")).muted().text_size(12);
                }
                if let (Some(width), Some(height)) = (detail.image_width, detail.image_height) {
                    ui.text(format!("图片尺寸  {width} × {height}"))
                        .muted()
                        .text_size(12);
                }
                if !detail.item.tags.is_empty() {
                    ui.text(format!("标签  {}", detail.item.tags.join("、")))
                        .muted();
                }
                for format in &detail.formats {
                    ui.text(format!(
                        "{} · {} 字节",
                        format.format_name, format.size_bytes
                    ))
                    .text_size(11)
                    .muted();
                }
            } else if let Some(error) = &self.detail_error {
                ui.alert(error).danger();
                retry = ui.button("重新加载详情").outline().clicked();
            } else {
                ui.text(if self.selected.is_some() {
                    "正在加载详情…"
                } else {
                    "请选择记录以查看详细信息"
                })
                .muted();
            }
        });
        if retry {
            self.load_detail();
        }
    }

    pub(super) fn image_dialog(&mut self, ui: &mut Ui<'_>) {
        let mut retry = false;
        let height = (ui.window_size().1 - 32.0).min(760.0);
        let width = (ui.window_size().0 - 32.0).min(1000.0);
        ui.dialog("image-viewer")
            .title("图片预览")
            .size(width, height)
            .children(|ui| {
                if let Some(image) = &self.images.preview {
                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                        if ui
                            .button("缩小图片")
                            .icon(IconName::Minus)
                            .icon_only()
                            .outline()
                            .tooltip("缩小图片")
                            .clicked()
                        {
                            self.images.zoom = (self.images.zoom / 1.25).max(0.25);
                        }
                        if ui.button("适应窗口").ghost().clicked() {
                            self.images.zoom = 1.0;
                        }
                        if ui
                            .button("放大图片")
                            .icon(IconName::Plus)
                            .icon_only()
                            .outline()
                            .tooltip("放大图片")
                            .clicked()
                        {
                            self.images.zoom = (self.images.zoom * 1.25).min(4.0);
                        }
                        ui.spacer();
                        if ui.button("关闭").ghost().clicked() {
                            ui.close_dialog("image-viewer");
                        }
                    });
                    // 为标题、工具栏、边距预留空间，初始横图和竖图都完整可见。
                    let view_width = (ui.available_width() - 2.0).max(1.0);
                    let view_height = (height - 156.0).max(1.0);
                    let (base_width, base_height) =
                        fitted_size(image, view_width - 24.0, view_height - 24.0);
                    let image_width = base_width * self.images.zoom as f32;
                    let image_height = base_height * self.images.zoom as f32;
                    ui.stack()
                        .w_fill()
                        .h(view_height)
                        .rounded(8)
                        .overflow_hidden()
                        .children(|ui| {
                            checkerboard(ui);
                            // 两个方向各自滚动，放大后仍可查看完整图片边缘。
                            ui.scroll().flex_row().fill().children(|ui| {
                                ui.scroll()
                                    .w((image_width + 24.0).max(view_width))
                                    .h(view_height)
                                    .children(|ui| {
                                        ui.column()
                                            .w_fill()
                                            .h((image_height + 24.0).max(view_height))
                                            .center()
                                            .children(|ui| {
                                                ui.image(image)
                                                    .size(image_width, image_height)
                                                    .alt("完整图片预览");
                                            });
                                    });
                            });
                        });
                    ui.text(format!(
                        "缩放：{:.0}%（以适应窗口为基准）",
                        self.images.zoom * 100.0
                    ))
                    .text_size(11)
                    .muted();
                } else {
                    let error = self
                        .detail_error
                        .as_ref()
                        .or(self.images.preview_error.as_ref());
                    if let Some(error) = error {
                        ui.alert(error).danger();
                        retry = ui.button("重新加载图片").outline().clicked();
                    } else {
                        ui.text("正在读取图片…").muted();
                    }
                    if ui.button("关闭").outline().clicked() {
                        ui.close_dialog("image-viewer");
                    }
                }
            });
        if retry {
            self.load_detail();
        }
        if !ui.is_dialog_open("image-viewer") {
            self.images.viewer_requested = false;
        }
    }
}

fn single_line(text: &str, limit: usize) -> String {
    text.chars()
        .take(limit)
        .map(|ch| if ch.is_whitespace() { ' ' } else { ch })
        .collect()
}

fn item_kind(kind: &ClipboardItemType) -> (&'static str, IconName) {
    match kind {
        ClipboardItemType::Text => ("文本", IconName::FileText),
        ClipboardItemType::Link => ("链接", IconName::Link),
        ClipboardItemType::Code => ("代码", IconName::Code),
        ClipboardItemType::Image => ("图片", IconName::Image),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoded_png_keeps_small_dimensions_and_alpha_and_limits_large_images() {
        for (width, height, limit, expected) in [
            (80, 40, 4096, (80, 40)),
            (800, 400, 128, (128, 64)),
            (400, 800, 128, (64, 128)),
        ] {
            let path =
                std::env::temp_dir().join(format!("cliply-preview-{}.png", uuid::Uuid::new_v4()));
            image::RgbaImage::from_pixel(width, height, image::Rgba([40, 80, 120, 128]))
                .save(&path)
                .unwrap();
            let decoded = decode(path.to_str().unwrap(), limit);
            std::fs::remove_file(&path).unwrap();
            let decoded = decoded.unwrap();
            assert_eq!(decoded.size(), expected);
            assert!(
                decoded
                    == Bitmap::from_rgba(
                        expected.0,
                        expected.1,
                        [40, 80, 120, 128].repeat((expected.0 * expected.1) as usize)
                    )
                    .unwrap()
            );
        }
    }
}
