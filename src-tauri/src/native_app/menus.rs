use super::{CliplyApp, DesktopHost, ItemAction, UiAction, ViewMessage};
use crate::models::clipboard_item::{ClipboardItemDto, ClipboardItemType};
use crate::window_presentation::WindowPresentation;
use cpui::{IconName, Ui};

pub(super) enum RecordMenuAction {
    Perform(ItemAction),
    ViewImage,
    FilterType,
    FilterSource,
    SearchRelated,
    Search,
    All,
    Pinned,
}

pub(super) fn plain_paste_label(item: Option<&ClipboardItemDto>) -> &'static str {
    if item.is_some_and(|item| item.item_type == ClipboardItemType::Image) {
        "粘贴图片路径"
    } else {
        "粘贴为纯文本"
    }
}

pub(super) fn can_transfer(item: &ClipboardItemDto) -> bool {
    !item.is_redacted
        && (item.item_type == ClipboardItemType::Image || !item.preview_text.trim().is_empty())
}

pub(super) fn record_menu(ui: &mut Ui<'_>, item: &ClipboardItemDto) -> Option<RecordMenuAction> {
    let mut action = None;
    if item.item_type == ClipboardItemType::Image
        && ui
            .menu_item("查看图片")
            .icon(IconName::Image)
            .disabled(item.is_redacted)
            .clicked()
    {
        action = Some(RecordMenuAction::ViewImage);
    }
    for (label, kind) in [
        ("粘贴", ItemAction::Paste),
        ("复制到剪贴板", ItemAction::Copy),
        (plain_paste_label(Some(item)), ItemAction::PastePlain),
    ] {
        if ui.menu_item(label).disabled(!can_transfer(item)).clicked() {
            action = Some(RecordMenuAction::Perform(kind));
        }
    }
    ui.menu_separator();
    if ui
        .menu_item(if item.is_pinned {
            "取消固定"
        } else {
            "固定记录"
        })
        .icon(IconName::Pin)
        .clicked()
    {
        action = Some(RecordMenuAction::Perform(ItemAction::Pin));
    }
    for (label, kind) in [
        ("仅显示同类型记录".to_owned(), RecordMenuAction::FilterType),
        (
            format!("仅显示来源：{}", item.source_app),
            RecordMenuAction::FilterSource,
        ),
        (
            "按标签或来源搜索".to_owned(),
            RecordMenuAction::SearchRelated,
        ),
    ] {
        if ui.menu_item(label).clicked() {
            action = Some(kind);
        }
    }
    if ui.menu_item("删除记录").icon(IconName::Trash).clicked() {
        action = Some(RecordMenuAction::Perform(ItemAction::Delete));
    }
    ui.menu_separator();
    for (label, kind) in [
        ("搜索历史记录", RecordMenuAction::Search),
        ("全部记录", RecordMenuAction::All),
        ("仅显示固定记录", RecordMenuAction::Pinned),
    ] {
        if ui.menu_item(label).clicked() {
            action = Some(kind);
        }
    }
    action
}

impl CliplyApp {
    pub(super) fn record_menu_action(
        &mut self,
        ui: &mut Ui<'_>,
        item: ClipboardItemDto,
        action: RecordMenuAction,
    ) {
        match action {
            RecordMenuAction::Perform(action) => {
                self.select(item.id);
                self.perform(action);
            }
            RecordMenuAction::ViewImage => {
                self.images.viewer_requested = true;
                self.selected = Some(item.id);
                self.scroll_selection = true;
                self.load_detail();
                self.images.zoom = 1.0;
                ui.open_dialog("image-viewer");
            }
            RecordMenuAction::FilterType => {
                self.filter = match item.item_type {
                    ClipboardItemType::Text => "text",
                    ClipboardItemType::Link => "link",
                    ClipboardItemType::Code => "code",
                    ClipboardItemType::Image => "image",
                }
                .into();
                self.pinned_only = false;
                self.show(WindowPresentation::Manager);
            }
            RecordMenuAction::FilterSource | RecordMenuAction::SearchRelated => {
                self.query = if matches!(action, RecordMenuAction::SearchRelated) {
                    item.tags
                        .first()
                        .cloned()
                        .filter(|tag| !tag.is_empty())
                        .unwrap_or(item.source_app)
                } else {
                    item.source_app
                };
                self.filter.clear();
                self.pinned_only = false;
                self.focus_search = true;
                self.refresh();
            }
            RecordMenuAction::Search => {
                self.focus_search = true;
                ui.request_repaint();
            }
            RecordMenuAction::All => self.reset_filters(),
            RecordMenuAction::Pinned => {
                self.filter.clear();
                self.pinned_only = true;
                self.refresh();
            }
        }
    }

    pub(super) fn reset_filters(&mut self) {
        self.query.clear();
        self.filter.clear();
        self.pinned_only = false;
        self.focus_search = true;
        self.refresh();
    }

    pub(super) fn hide(&mut self) {
        if let Err(error) = self.host.hide_window() {
            self.error = Some(error.to_string());
        }
    }

    pub(super) fn more_button(&mut self, ui: &mut Ui<'_>) {
        let response = ui
            .button("更多")
            .icon(IconName::More)
            .icon_only()
            .small()
            .ghost()
            .tooltip("更多操作")
            .response();
        self.more_response = Some(response);
        ui.dropdown_menu(&response)
            .children(|ui| self.application_menu(ui));
    }

    pub(super) fn application_menu(&mut self, ui: &mut Ui<'_>) {
        if ui
            .menu_item("搜索历史记录")
            .icon(IconName::Search)
            .clicked()
        {
            self.focus_search = true;
            ui.request_repaint();
        }
        if ui.menu_item("重置搜索与筛选").clicked() {
            self.reset_filters();
        }
        ui.menu_separator();
        if ui
            .menu_item(if self.mode == WindowPresentation::Quick {
                "历史管理"
            } else {
                "快速粘贴"
            })
            .clicked()
        {
            self.show(if self.mode == WindowPresentation::Quick {
                WindowPresentation::Manager
            } else {
                WindowPresentation::Quick
            });
        }
        if ui
            .menu_item(if self.settings.pause_monitoring {
                "恢复监听"
            } else {
                "暂停监听"
            })
            .clicked()
        {
            self.action(ui, UiAction::ToggleMonitoring);
        }
        if ui
            .menu_item("清空未固定记录…")
            .icon(IconName::Trash)
            .clicked()
        {
            self.clear_history = true;
        }
        if ui.menu_item("设置").icon(IconName::Settings).clicked() {
            self.action(ui, UiAction::OpenSettings);
        }
        if ui.menu_item("关于 Cliply").icon(IconName::Info).clicked() {
            self.action(ui, UiAction::OpenAbout);
        }
        ui.menu_separator();
        for (label, field) in [
            ("复制数据目录路径", "dataDir"),
            ("复制日志文件路径", "logPath"),
            ("复制数据库文件路径", "databasePath"),
        ] {
            if ui.menu_item(label).clicked() {
                if let Err(error) = self.tasks.submit(move |app| {
                    let info = crate::commands::diagnostics::get_debug_info(app.clone())?;
                    let text = info
                        .get(field)
                        .and_then(serde_json::Value::as_str)
                        .ok_or("诊断路径不存在")?
                        .to_owned();
                    Ok(ViewMessage::CopyText {
                        text,
                        message: "路径已复制".into(),
                    })
                }) {
                    self.error = Some(error);
                }
            }
        }
        ui.menu_separator();
        if ui.menu_item("隐藏窗口").clicked() {
            self.hide();
        }
    }
}
