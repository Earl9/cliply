mod content_view;
#[cfg(feature = "ui-preview")]
pub(crate) mod live_preview;
mod menus;
#[cfg(any(test, feature = "ui-preview"))]
mod preview_data;
mod settings_view;
#[cfg(feature = "ui-preview")]
mod startup_probe;
mod sync_view;
mod tasks;
mod theme;
mod theme_picker;
mod update_view;

use crate::commands::{clipboard, settings};
use crate::desktop::NativeHost;
use crate::models::update::ModernUpdateDownloadResult;
use crate::models::{
    clipboard_item::{ClipboardItemDetailDto, ClipboardItemDto},
    settings::CliplySettings,
};
use crate::native_window::NativeWindow;
use crate::runtime::{AppContext, AppEvent, DesktopHost, UiAction};
use crate::services::{
    remote_sync_service::RemoteSyncStatus, sync_package_service::SyncPackageStatus,
};
use crate::window_presentation::WindowPresentation;
use cpui::{App, Appearance, IconName, Key, Options, Shortcut, Ui, Window};
use settings_view::SettingsTab;
use std::sync::{mpsc, Arc};
use sync_view::{SyncCompletion, SyncView};
use tasks::TaskQueue;
use update_view::{UpdateInfo, UpdateView};

enum ViewMessage {
    Items {
        generation: u64,
        result: Result<Vec<ClipboardItemDto>, String>,
    },
    Detail {
        id: String,
        request: u64,
        result: Box<Result<ClipboardItemDetailDto, String>>,
    },
    Settings {
        epoch: u64,
        result: Result<(), String>,
    },
    Changed(Result<String, String>),
    Done(String),
    ActionDone(Result<String, String>),
    PasteDone(Result<String, String>),
    PreferencesSaved,
    TaskPanicked,
    Thumbnail {
        path: String,
        result: Result<cpui::Bitmap, String>,
    },
    Image {
        id: String,
        request: u64,
        result: Result<cpui::Bitmap, String>,
    },
    Diagnostics(serde_json::Value),
    DiagnosticsLoaded(Result<serde_json::Value, String>),
    CopyText {
        text: String,
        message: String,
    },
    ShortcutChecked {
        epoch: u64,
        value: String,
        result: Box<crate::shortcuts::ShortcutCheck>,
    },
    SystemAccent(Result<serde_json::Value, String>),
    SyncStatus {
        epoch: u64,
        reset: bool,
        result: Box<Result<(RemoteSyncStatus, SyncPackageStatus), String>>,
    },
    SyncDone {
        epoch: u64,
        completion: SyncCompletion,
        result: Result<String, String>,
    },
    UpdateChecked {
        automatic: bool,
        result: Result<Option<UpdateInfo>, String>,
    },
    UpdateDownloaded(Result<ModernUpdateDownloadResult, String>),
    UpdateLaunched(Result<(), String>),
}

#[derive(Clone, Copy)]
enum ItemAction {
    Copy,
    Paste,
    PastePlain,
    Pin,
    Delete,
}

pub struct CliplyApp {
    app: AppContext,
    host: Arc<NativeHost>,
    window: Option<NativeWindow>,
    events: mpsc::Receiver<AppEvent>,
    tasks: TaskQueue,
    settings: CliplySettings,
    draft: CliplySettings,
    mode: WindowPresentation,
    query: String,
    filter: String,
    pinned_only: bool,
    items: Vec<ClipboardItemDto>,
    selected: Option<String>,
    detail: Option<ClipboardItemDetailDto>,
    detail_error: Option<String>,
    detail_request: u64,
    generation: u64,
    loading: bool,
    list_running: bool,
    busy: bool,
    error: Option<String>,
    focus_search: bool,
    search_response: Option<cpui::Response>,
    scroll_selection: bool,
    list_response: Option<cpui::Response>,
    images: content_view::Images,
    pinned_window: bool,
    settings_open: bool,
    settings_epoch: u64,
    settings_tab: SettingsTab,
    ignored_apps: String,
    diagnostic_info: Option<serde_json::Value>,
    diagnostics_loading: bool,
    shortcut_capture: bool,
    shortcut_feedback: Option<(bool, String)>,
    system_accent: Option<String>,
    sync: SyncView,
    update: UpdateView,
    delete_id: Option<String>,
    clear_history: bool,
    start_minimized: bool,
    brand_icon: cpui::Bitmap,
    mode_response: Option<cpui::Response>,
    more_response: Option<cpui::Response>,
    #[cfg(feature = "ui-preview")]
    preview_scroll_settings: bool,
}

impl CliplyApp {
    pub fn new(
        app: AppContext,
        host: Arc<NativeHost>,
        events: mpsc::Receiver<AppEvent>,
        settings: CliplySettings,
    ) -> Result<Self, String> {
        let mut state = Self::state(app, host, events, settings)?;
        state.refresh();
        state.tasks.submit(|app| {
            Ok(ViewMessage::SystemAccent(
                settings::get_system_theme_colors(app.clone()),
            ))
        })?;
        Ok(state)
    }

    fn state(
        app: AppContext,
        host: Arc<NativeHost>,
        events: mpsc::Receiver<AppEvent>,
        settings: CliplySettings,
    ) -> Result<Self, String> {
        let tasks = TaskQueue::new(app.clone()).map_err(|error| error.to_string())?;
        let start_minimized = settings.start_minimized
            || std::env::args().skip(1).any(|arg| {
                arg.eq_ignore_ascii_case("--minimized")
                    || arg.eq_ignore_ascii_case("--start-minimized")
            });
        let state = Self {
            app,
            host,
            window: None,
            events,
            tasks,
            mode: settings.default_window_presentation,
            draft: settings.clone(),
            settings,
            query: String::new(),
            filter: String::new(),
            pinned_only: false,
            items: Vec::new(),
            selected: None,
            detail: None,
            detail_error: None,
            detail_request: 0,
            generation: 0,
            loading: false,
            list_running: false,
            busy: false,
            error: None,
            focus_search: true,
            settings_epoch: 0,
            settings_open: false,
            delete_id: None,
            clear_history: false,
            start_minimized,
            settings_tab: SettingsTab::General,
            ignored_apps: String::new(),
            diagnostic_info: None,
            diagnostics_loading: false,
            shortcut_capture: false,
            shortcut_feedback: None,
            system_accent: None,
            sync: SyncView::default(),
            update: UpdateView::default(),
            search_response: None,
            scroll_selection: false,
            list_response: None,
            images: content_view::Images::default(),
            pinned_window: false,
            brand_icon: cpui::Bitmap::from_png(include_bytes!("../../icons/32x32.png"))
                .map_err(|error| error.to_string())?,
            mode_response: None,
            more_response: None,
            #[cfg(feature = "ui-preview")]
            preview_scroll_settings: false,
        };
        Ok(state)
    }

    pub fn options(&self) -> Options {
        let (width, height) = if self.mode == WindowPresentation::Quick {
            (380, 520)
        } else {
            (1040, 680)
        };
        let (light, dark) = theme::themes(&self.settings, self.system_accent.as_deref());
        Options::new("Cliply")
            .size(width, height)
            .min_size(340, 400)
            .transparent(true)
            .focused(!self.start_minimized)
            .themes(light, dark)
            .appearance(appearance(&self.settings.theme))
    }

    fn refresh(&mut self) {
        self.generation += 1;
        self.invalidate_detail();
        self.loading = true;
        if self.list_running {
            return;
        }
        self.list_running = true;
        let generation = self.generation;
        let query = self.query.clone();
        let filter = self.filter.clone();
        let pinned = self.pinned_only;
        let quick = self.mode == WindowPresentation::Quick;
        let result = self.tasks.submit(move |app| {
            let result = if quick {
                clipboard::list_quick_clipboard_items(app.clone(), Some(query), pinned, Some(100))
            } else {
                clipboard::list_clipboard_items(
                    app.clone(),
                    Some(query),
                    Some(filter),
                    Some(pinned),
                    Some(10_000),
                    Some(0),
                )
            };
            Ok(ViewMessage::Items { generation, result })
        });
        if let Err(error) = result {
            self.error = Some(error);
            self.loading = false;
            self.list_running = false;
        }
    }

    fn invalidate_detail(&mut self) {
        // 查询和选择分别失效，防止 A→B→A 时同 ID 的旧结果重新生效。
        self.detail_request += 1;
        self.detail = None;
        self.detail_error = None;
        self.images.preview = None;
        self.images.preview_error = None;
    }

    fn load_detail(&mut self) {
        self.invalidate_detail();
        if self.loading || (self.mode == WindowPresentation::Quick && !self.images.viewer_requested)
        {
            return;
        }
        let Some(id) = self.selected.clone() else {
            return;
        };
        let request = self.detail_request;
        if let Err(error) = self.tasks.submit(move |app| {
            let result = clipboard::get_clipboard_item_detail(app.clone(), id.clone());
            Ok(ViewMessage::Detail {
                id,
                request,
                result: Box::new(result),
            })
        }) {
            self.detail_error = Some(error);
        }
    }

    fn select(&mut self, id: String) {
        if self.selected.as_ref() != Some(&id) {
            self.selected = Some(id);
            self.scroll_selection = true;
            self.load_detail();
        }
    }

    fn perform(&mut self, action: ItemAction) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        if self.busy || self.loading {
            return;
        }
        if matches!(
            action,
            ItemAction::Copy | ItemAction::Paste | ItemAction::PastePlain
        ) && self
            .items
            .iter()
            .find(|item| item.id == id)
            .is_some_and(|item| !menus::can_transfer(item))
        {
            self.error = Some("当前设备未保存该记录的原始内容，无法复制或粘贴。".into());
            return;
        }
        let plain_message = if self.items.iter().any(|item| {
            item.id == id
                && item.item_type == crate::models::clipboard_item::ClipboardItemType::Image
        }) {
            "已粘贴图片路径"
        } else {
            "已粘贴为纯文本"
        };
        if matches!(action, ItemAction::Delete) {
            self.delete_id = Some(id);
            return;
        }
        self.busy = true;
        if let Err(error) = self.tasks.submit(move |app| {
            let app = app.clone();
            match action {
                ItemAction::Copy => Ok(ViewMessage::ActionDone(
                    clipboard::copy_clipboard_item(app, id).map(|_| "已复制".into()),
                )),
                ItemAction::Paste => Ok(ViewMessage::PasteDone(
                    clipboard::paste_clipboard_item(app, id).map(|_| "已粘贴".into()),
                )),
                ItemAction::PastePlain => Ok(ViewMessage::PasteDone(
                    clipboard::paste_plain_text(app, id).map(|_| plain_message.into()),
                )),
                ItemAction::Pin => Ok(ViewMessage::Changed(
                    clipboard::toggle_pin_clipboard_item(app, id).map(|_| "固定状态已更新".into()),
                )),
                ItemAction::Delete => unreachable!(),
            }
        }) {
            self.busy = false;
            self.error = Some(error);
        }
    }

    fn show(&mut self, mode: WindowPresentation) {
        if let Some(window) = &mut self.window {
            if let Err(error) = window.show(mode) {
                self.error = Some(error.to_string());
                return;
            }
        }
        if self.mode != mode {
            self.mode = mode;
            self.load_detail();
        }
        self.focus_search = self.settings.focus_search_on_open;
        self.refresh();
    }

    fn action(&mut self, ui: &mut Ui<'_>, action: UiAction) {
        match action {
            UiAction::ToggleWindow if self.window.as_ref().is_some_and(NativeWindow::visible) => {
                if let Err(error) = self.host.hide_window() {
                    self.error = Some(error.to_string());
                }
            }
            UiAction::ToggleWindow | UiAction::ShowDefault => {
                self.show(self.settings.default_window_presentation)
            }
            UiAction::ShowQuick => self.show(WindowPresentation::Quick),
            UiAction::ShowManager => self.show(WindowPresentation::Manager),
            UiAction::OpenSettings | UiAction::OpenAbout => {
                self.show(WindowPresentation::Manager);
                self.settings_epoch += 1;
                self.load_diagnostics();
                self.shortcut_capture = false;
                self.shortcut_feedback = None;
                self.draft = self.settings.clone();
                self.ignored_apps = self.draft.ignore_apps.join("\n");
                self.settings_tab = if matches!(action, UiAction::OpenAbout) {
                    SettingsTab::About
                } else {
                    SettingsTab::General
                };
                self.refresh_sync(true);
                self.settings_open = true;
                ui.open_dialog("settings");
            }
            UiAction::ClearHistory => {
                self.show(WindowPresentation::Manager);
                self.clear_history = true;
            }
            UiAction::ToggleMonitoring => {
                let paused = !self.settings.pause_monitoring;
                if let Err(error) = self.tasks.submit(move |app| {
                    settings::set_monitoring_paused(app.clone(), paused)?;
                    Ok(ViewMessage::PreferencesSaved)
                }) {
                    self.error = Some(error);
                }
            }
            UiAction::Quit => ui.quit(),
        }
    }

    fn drain_messages(&mut self, ui: &mut Ui<'_>) {
        let mut clipboard_changed = false;
        while let Ok(event) = self.events.try_recv() {
            match event {
                AppEvent::ClipboardItemsChanged => clipboard_changed = true,
                AppEvent::SettingsChanged(settings) => {
                    self.settings = *settings;
                    ui.set_appearance(appearance(&self.settings.theme));
                }
                AppEvent::Error(error) => self.error = Some(error),
                AppEvent::Action(action) => self.action(ui, action),
                AppEvent::RemoteSyncStatusChanged => self.refresh_sync(false),
                AppEvent::UpdateDownloadProgress(progress) => self.update.progress = Some(progress),
            }
        }
        if clipboard_changed {
            self.refresh();
        }
        while let Ok(message) = self.tasks.results.try_recv() {
            match message {
                Ok(ViewMessage::Items { generation, result }) if generation == self.generation => {
                    self.list_running = false;
                    self.loading = false;
                    match result {
                        Ok(items) => {
                            self.items = items;
                            if !self
                                .items
                                .iter()
                                .any(|item| self.selected.as_ref() == Some(&item.id))
                            {
                                self.selected = self.items.first().map(|item| item.id.clone());
                                self.images.viewer_requested = false;
                                ui.close_dialog("image-viewer");
                            }
                            self.load_detail();
                        }
                        Err(error) => {
                            self.items.clear();
                            self.selected = None;
                            self.invalidate_detail();
                            self.images.viewer_requested = false;
                            ui.close_dialog("image-viewer");
                            self.error = Some(error);
                        }
                    }
                }
                Ok(ViewMessage::Items { .. }) => {
                    self.list_running = false;
                    self.refresh();
                }
                Ok(ViewMessage::Detail {
                    id,
                    request,
                    result,
                }) if request == self.detail_request
                    && (self.mode == WindowPresentation::Manager
                        || self.images.viewer_requested)
                    && self.selected.as_ref() == Some(&id) =>
                {
                    match *result {
                        Ok(detail) => {
                            self.detail_error = None;
                            self.detail = Some(detail);
                            self.load_image();
                        }
                        Err(error) => self.detail_error = Some(error),
                    }
                }
                Ok(ViewMessage::Detail { .. }) => {}
                Ok(ViewMessage::Settings { epoch, result }) => {
                    self.busy = false;
                    match result {
                        Ok(()) => {
                            if epoch == self.settings_epoch {
                                self.close_settings(ui);
                            }
                        }
                        Err(error) => self.error = Some(error),
                    }
                }
                Ok(ViewMessage::Changed(result)) => {
                    self.busy = false;
                    match result {
                        Ok(message) => {
                            ui.toast(message);
                            self.refresh();
                        }
                        Err(error) => self.error = Some(error),
                    }
                }
                Ok(ViewMessage::Done(message)) => {
                    ui.toast(message);
                }
                Ok(ViewMessage::ActionDone(result)) => {
                    self.busy = false;
                    match result {
                        Ok(message) => {
                            ui.toast(message);
                        }
                        Err(error) => self.error = Some(error),
                    }
                }
                Ok(ViewMessage::PasteDone(result)) => {
                    self.busy = false;
                    match result {
                        Ok(message) => {
                            ui.toast(message);
                        }
                        Err(error) => {
                            // 快速面板可能已经失焦隐藏，重新显示以便用户看到失败原因。
                            if let Some(window) = &mut self.window {
                                if let Err(show_error) = window.show(self.mode) {
                                    crate::logger::error(
                                        &self.app,
                                        "paste_error_show_failed",
                                        show_error,
                                    );
                                }
                            }
                            self.error = Some(error);
                        }
                    }
                }
                Ok(ViewMessage::PreferencesSaved) => {}
                Ok(ViewMessage::TaskPanicked) => {
                    self.busy = true;
                    self.sync.busy = true;
                    self.update.busy = true;
                    self.error =
                        Some("后台任务异常终止。请通过系统托盘退出 Cliply 后重新启动。".into());
                }
                Ok(ViewMessage::Thumbnail { path, result }) => {
                    if let Err(error) = &result {
                        crate::logger::error(&self.app, "thumbnail_decode_failed", error);
                    }
                    self.images.accept(path, result);
                }
                Ok(ViewMessage::Image {
                    id,
                    request,
                    result,
                }) if self.detail_request == request
                    && self.selected.as_ref() == Some(&id)
                    && (self.mode == WindowPresentation::Manager
                        || self.images.viewer_requested) =>
                {
                    match result {
                        Ok(image) => {
                            self.images.preview_error = None;
                            self.images.preview = Some(image);
                        }
                        Err(error) => self.images.preview_error = Some(error),
                    }
                }
                Ok(ViewMessage::Image { .. }) => {}
                Ok(ViewMessage::ShortcutChecked {
                    epoch,
                    value,
                    result,
                }) => {
                    if epoch == self.settings_epoch && value == self.draft.global_shortcut {
                        self.shortcut_feedback = Some((result.ok, result.message));
                    }
                }
                Ok(ViewMessage::CopyText { text, message }) => {
                    ui.copy_text(text);
                    ui.toast(message);
                }
                Ok(ViewMessage::DiagnosticsLoaded(result)) => {
                    self.diagnostics_loading = false;
                    match result {
                        Ok(value) => self.diagnostic_info = Some(value),
                        Err(error) => self.error = Some(error),
                    }
                }
                Ok(ViewMessage::Diagnostics(value)) => {
                    ui.copy_text(serde_json::to_string_pretty(&value).expect("诊断 JSON 可序列化"));
                    ui.toast("诊断信息已复制");
                }
                Ok(ViewMessage::SystemAccent(result)) => match result {
                    Ok(value) => {
                        self.system_accent = value
                            .get("systemAccent")
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_owned)
                    }
                    Err(error) => self.error = Some(error),
                },
                Ok(ViewMessage::SyncStatus {
                    epoch,
                    reset,
                    result,
                }) => {
                    self.sync.loading = false;
                    if epoch == self.settings_epoch {
                        match *result {
                            Ok((status, package)) => {
                                self.sync.accept(status, reset);
                                self.sync.package = Some(package);
                            }
                            Err(error) => self.sync.error = Some(error),
                        }
                    }
                    if std::mem::take(&mut self.sync.refresh_pending) {
                        let reset = std::mem::take(&mut self.sync.reset_pending);
                        self.refresh_sync(reset);
                    }
                }
                Ok(ViewMessage::SyncDone {
                    epoch,
                    completion,
                    result,
                }) => {
                    self.sync.busy = false;
                    match result {
                        Ok(message) => {
                            ui.toast(message);
                            let reset =
                                epoch == self.settings_epoch && self.sync.complete(completion);
                            self.refresh_sync(reset);
                            self.refresh();
                        }
                        Err(error) => {
                            if epoch == self.settings_epoch {
                                self.sync.error = Some(error);
                            } else {
                                self.error = Some(error);
                            }
                            self.refresh_sync(false);
                        }
                    }
                }
                Ok(ViewMessage::UpdateChecked { automatic, result }) => {
                    self.accept_update(ui, automatic, result)
                }
                Ok(ViewMessage::UpdateDownloaded(result)) => {
                    self.update.busy = false;
                    match result {
                        Ok(result) => {
                            self.update.path = Some(result.path);
                            ui.toast("更新包已通过完整性和签名验证");
                        }
                        Err(error) => {
                            self.update.path = None;
                            self.update.error = Some(error);
                        }
                    }
                }
                Ok(ViewMessage::UpdateLaunched(result)) => {
                    self.update.busy = false;
                    if let Err(error) = result {
                        self.update.error = Some(error);
                    }
                }
                Err(error) => {
                    self.error = Some(error);
                }
            }
        }
    }

    fn title_bar(&mut self, ui: &mut Ui<'_>, manager: bool) {
        ui.row()
            .w_fill()
            .h(32)
            .gap(4)
            .items_center()
            .drag_window()
            .children(|ui| {
                ui.image(&self.brand_icon).w(22).h(22);
                ui.text("Cliply").font_semibold().text_size(14);
                if manager {
                    ui.text("/  剪贴板历史").muted().text_size(12);
                }
                ui.spacer();
                let mode = ui
                    .button(if manager {
                        "快速粘贴"
                    } else {
                        "历史管理"
                    })
                    .icon(if manager {
                        IconName::FloatingWindow
                    } else {
                        IconName::Expand
                    })
                    .small()
                    .outline()
                    .tooltip(if manager {
                        "切换至快速粘贴模式"
                    } else {
                        "切换至历史管理模式"
                    })
                    .response();
                self.mode_response = Some(mode);
                if mode.clicked() {
                    self.show(if manager {
                        WindowPresentation::Quick
                    } else {
                        WindowPresentation::Manager
                    });
                }
                if manager
                    && ui
                        .button(if self.pinned_window {
                            "取消窗口置顶"
                        } else {
                            "窗口置顶"
                        })
                        .icon(IconName::Pin)
                        .icon_only()
                        .small()
                        .ghost()
                        .tooltip(if self.pinned_window {
                            "取消窗口置顶"
                        } else {
                            "窗口置顶"
                        })
                        .clicked()
                {
                    self.pinned_window = !self.pinned_window;
                    if let Some(window) = &self.window {
                        if let Err(error) = window.set_pinned(self.pinned_window) {
                            self.error = Some(error.to_string());
                        }
                    }
                }
                if ui
                    .button("设置")
                    .icon(IconName::Settings)
                    .icon_only()
                    .small()
                    .ghost()
                    .tooltip("设置")
                    .clicked()
                {
                    self.action(ui, UiAction::OpenSettings);
                }
                self.more_button(ui);
                if manager {
                    if ui
                        .button("最小化")
                        .icon(IconName::Minus)
                        .icon_only()
                        .small()
                        .ghost()
                        .tooltip("最小化")
                        .clicked()
                    {
                        if let Some(window) = &self.window {
                            window.minimize();
                        }
                    }
                    if ui
                        .button("最大化或还原")
                        .icon(IconName::Expand)
                        .icon_only()
                        .small()
                        .ghost()
                        .tooltip("最大化或还原")
                        .clicked()
                    {
                        if let Some(window) = &self.window {
                            window.toggle_maximize();
                        }
                    }
                }
                if ui
                    .button("隐藏窗口")
                    .icon(IconName::Close)
                    .icon_only()
                    .small()
                    .ghost()
                    .tooltip("隐藏窗口 · Esc")
                    .clicked()
                {
                    self.hide();
                }
            });
    }

    fn toolbar(&mut self, ui: &mut Ui<'_>) {
        let manager = self.mode == WindowPresentation::Manager;
        let surface = ui
            .theme()
            .surface
            .alpha(if ui.theme().is_dark() { 0.84 } else { 0.68 });
        ui.column()
            .w_fill()
            .p(12)
            .gap(10)
            .bg(surface)
            .children(|ui| {
                self.title_bar(ui, manager);
                ui.row().w_fill().gap(8).items_center().children(|ui| {
                    let search = ui
                        .text_input(&mut self.query)
                        .placeholder(if manager {
                            "搜索内容、应用或标签…"
                        } else {
                            "搜索剪贴板历史…"
                        })
                        .w_fill()
                        .response();
                    self.search_response = Some(search);
                    if std::mem::take(&mut self.focus_search) {
                        ui.focus(&search);
                    }
                    if search.changed() {
                        self.refresh();
                    }
                    if !self.query.is_empty()
                        && ui
                            .button("清空搜索")
                            .icon(IconName::Close)
                            .icon_only()
                            .ghost()
                            .tooltip("清空搜索")
                            .clicked()
                    {
                        self.query.clear();
                        self.focus_search = true;
                        self.refresh();
                    }
                });
                ui.row().w_fill().gap(6).items_center().children(|ui| {
                    if manager {
                        for (value, label) in [
                            ("", "全部"),
                            ("text", "文本"),
                            ("link", "链接"),
                            ("code", "代码"),
                            ("image", "图片"),
                        ] {
                            let button = ui.button(label).small();
                            let button = if self.filter == value {
                                button.primary()
                            } else {
                                button.ghost()
                            };
                            if button.clicked() && self.filter != value {
                                self.filter = value.into();
                                self.refresh();
                            }
                        }
                    }
                    if manager {
                        if ui
                            .checkbox(&mut self.pinned_only, "仅显示固定记录")
                            .changed()
                        {
                            self.refresh();
                        }
                    } else {
                        for (pinned, label) in [(false, "最近"), (true, "固定")] {
                            let button = ui.button(label).small();
                            let button = if self.pinned_only == pinned {
                                button.primary()
                            } else {
                                button.ghost()
                            };
                            if button.clicked() && self.pinned_only != pinned {
                                self.pinned_only = pinned;
                                self.filter.clear();
                                self.refresh();
                            }
                        }
                    }
                    ui.spacer();
                    if self.loading {
                        ui.text("正在加载…").text_size(12).muted();
                    } else {
                        ui.text(if !manager && self.items.len() >= 100 {
                            "显示前 100 条".into()
                        } else {
                            format!("{} 条记录", self.items.len())
                        })
                        .text_size(12)
                        .muted();
                    }
                });
                if self.settings.pause_monitoring {
                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                        ui.icon(IconName::Pause);
                        ui.text("监听已暂停").w_fill().muted();
                        if ui.button("恢复监听").small().outline().clicked() {
                            self.action(ui, UiAction::ToggleMonitoring);
                        }
                    });
                }
            });
        ui.separator();
    }

    fn action_bar(&mut self, ui: &mut Ui<'_>) {
        ui.separator();
        if self.mode == WindowPresentation::Quick {
            let surface = ui
                .theme()
                .surface
                .alpha(if ui.theme().is_dark() { 0.84 } else { 0.68 });
            ui.row()
                .w_fill()
                .px(12)
                .py(10)
                .gap(8)
                .items_center()
                .bg(surface)
                .children(|ui| {
                    ui.text("双击或 Enter 粘贴").text_size(12).muted();
                    ui.spacer();
                    ui.text(&self.settings.global_shortcut)
                        .text_size(12)
                        .muted();
                });
            return;
        }
        let surface = ui
            .theme()
            .surface
            .alpha(if ui.theme().is_dark() { 0.84 } else { 0.68 });
        let selected_item = self
            .items
            .iter()
            .find(|item| self.selected.as_ref() == Some(&item.id));
        let transfer_disabled = selected_item.is_none_or(|item| !menus::can_transfer(item));
        let plain_label = menus::plain_paste_label(selected_item);
        ui.column()
            .w_fill()
            .px(12)
            .py(10)
            .gap(8)
            .bg(surface)
            .children(|ui| {
                ui.row()
                    .w_fill()
                    .gap(6)
                    .disabled(self.busy || self.loading || self.selected.is_none())
                    .children(|ui| {
                        if ui
                            .button("复制")
                            .icon(IconName::Copy)
                            .outline()
                            .disabled(transfer_disabled)
                            .clicked()
                        {
                            self.perform(ItemAction::Copy);
                        }
                        let pinned = self
                            .items
                            .iter()
                            .any(|item| self.selected.as_ref() == Some(&item.id) && item.is_pinned);
                        if ui
                            .button(if pinned { "取消固定" } else { "固定" })
                            .ghost()
                            .clicked()
                        {
                            self.perform(ItemAction::Pin);
                        }
                        if self.mode == WindowPresentation::Manager {
                            if ui
                                .button(plain_label)
                                .ghost()
                                .disabled(transfer_disabled)
                                .clicked()
                            {
                                self.perform(ItemAction::PastePlain);
                            }
                            ui.spacer();
                            ui.text("双击或 Enter 粘贴").text_size(12).muted();
                        } else {
                            ui.spacer();
                        }
                        if ui
                            .button("删除")
                            .icon(IconName::Trash)
                            .icon_only()
                            .ghost()
                            .tooltip("删除记录")
                            .clicked()
                        {
                            self.perform(ItemAction::Delete);
                        }
                        if ui
                            .button("粘贴")
                            .icon(IconName::Clipboard)
                            .disabled(transfer_disabled)
                            .primary()
                            .clicked()
                        {
                            self.perform(ItemAction::Paste);
                        }
                    });
            });
    }

    fn dialogs(&mut self, ui: &mut Ui<'_>) {
        self.settings_dialog(ui);
        self.sync_dialogs(ui);
        self.image_dialog(ui);
        if self.delete_id.is_some() && !ui.is_dialog_open("delete") {
            ui.open_dialog("delete");
        }
        if ui
            .alert_dialog("delete", "确认删除所选记录？")
            .confirm("删除")
            .danger()
            .confirmed()
        {
            if let Some(id) = self.delete_id.take() {
                self.busy = true;
                if let Err(error) = self.tasks.submit(move |app| {
                    Ok(ViewMessage::Changed(
                        clipboard::delete_clipboard_item(app.clone(), id)
                            .map(|_| "记录已删除".into()),
                    ))
                }) {
                    self.busy = false;
                    self.error = Some(error);
                }
            }
        }
        if !ui.is_dialog_open("delete") {
            self.delete_id = None;
        }
        if self.clear_history && !ui.is_dialog_open("clear") {
            ui.open_dialog("clear");
        }
        if ui
            .alert_dialog("clear", "确认清空未固定的历史记录？已固定记录将保留。")
            .confirm("清空")
            .danger()
            .confirmed()
        {
            self.busy = true;
            if let Err(error) = self.tasks.submit(|app| {
                Ok(ViewMessage::Changed(
                    clipboard::clear_clipboard_history(app.clone(), false)
                        .map(|_| "历史记录已清空".into()),
                ))
            }) {
                self.busy = false;
                self.error = Some(error);
            }
        }
        if !ui.is_dialog_open("clear") {
            self.clear_history = false;
        }
    }

    fn keyboard(&mut self, ui: &mut Ui<'_>) {
        if !ui.input().preedit.is_empty() {
            return;
        }
        if ui.shortcut_pressed(Shortcut::command('k')) && !self.settings_open {
            self.focus_search = true;
            ui.request_repaint();
        }
        if self.settings_open
            || self.delete_id.is_some()
            || self.clear_history
            || ui.is_dialog_open("image-viewer")
        {
            return;
        }
        if ui.key_pressed(Key::Escape) {
            if !self.query.is_empty() {
                self.query.clear();
                self.refresh();
            } else if let Err(error) = self.host.hide_window() {
                self.error = Some(error.to_string());
            }
        }
        let searching = |key| {
            self.search_response
                .as_ref()
                .is_some_and(|response| ui.key_pressed_on(response, key))
        };
        let search_enter = searching(Key::Enter);
        let delta = if ui.key_pressed(Key::Down) || searching(Key::Down) {
            1
        } else if ui.key_pressed(Key::Up) || searching(Key::Up) {
            -1
        } else {
            0
        };
        if delta != 0 && !self.items.is_empty() {
            let current = self
                .items
                .iter()
                .position(|item| self.selected.as_ref() == Some(&item.id))
                .unwrap_or(0) as isize;
            let index = (current + delta).clamp(0, self.items.len() as isize - 1) as usize;
            self.select(self.items[index].id.clone());
        }
        if ui.key_pressed(Key::Enter) || search_enter {
            self.perform(if ui.input().shift {
                ItemAction::PastePlain
            } else {
                ItemAction::Paste
            });
        }
        if ui.key_pressed(Key::Delete) {
            self.perform(ItemAction::Delete);
        }
        if ui.shortcut_pressed(Shortcut::command('c')) {
            self.perform(ItemAction::Copy);
        }
        if ui.shortcut_pressed(Shortcut::command('p')) {
            self.perform(ItemAction::Pin);
        }
    }
}

impl App for CliplyApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if self.window.is_none() {
            let waker = ui.waker();
            self.app.set_waker(move || waker.wake());
            match NativeWindow::attach(self.host.clone(), self.app.clone(), self.start_minimized) {
                Ok(mut window) => {
                    if self.start_minimized {
                        if let Err(error) = window.prepare_hidden(self.mode) {
                            self.error = Some(error.to_string());
                        }
                    }
                    self.window = Some(window);
                    if !self.start_minimized {
                        self.show(self.mode);
                    }
                }
                Err(error) => {
                    self.error = Some(error.to_string());
                }
            }
        }
        self.drain_messages(ui);
        if !self.update.auto_started {
            self.update.auto_started = true;
            if update_view::auto_check_due(&self.settings.update, time::OffsetDateTime::now_utc()) {
                self.check_update(true);
            }
        }
        self.render(ui);
    }

    fn close_requested(&mut self, _window: Window) -> bool {
        if let Err(error) = self.host.hide_window() {
            self.error = Some(error.to_string());
        }
        false
    }
}

impl CliplyApp {
    fn render(&mut self, ui: &mut Ui<'_>) {
        let active_settings = if self.settings_open {
            &self.draft
        } else {
            &self.settings
        };
        let (mut light, mut dark) = theme::themes(active_settings, self.system_accent.as_deref());
        let appearance = appearance(&active_settings.theme);
        ui.set_appearance(appearance);
        let use_dark = match appearance {
            Appearance::Dark => true,
            Appearance::Light => false,
            _ => ui.theme().is_dark(),
        };
        if let Some(window) = &mut self.window {
            match window.update_glass(use_dark) {
                Ok(true) => {
                    light = theme::glass(light);
                    dark = theme::glass(dark);
                }
                Ok(false) => {}
                Err(error) => {
                    crate::logger::error(&self.app, "window_glass_unavailable", &error);
                    self.error = Some(error.to_string());
                }
            }
        }
        ui.set_themes(light, dark);
        // CPUI 0.1.4 的透明窗口不自动绘制主题背景；根容器统一铺底，
        // 避免卡片间隙、详情空白和无记录状态直接透出桌面。
        let window_background = ui.theme().background;
        let (_, background) = ui
            .column()
            .fill()
            .bg(window_background)
            .children_with_response(|ui| {
                self.toolbar(ui);
                if let Some(error) = self.error.clone() {
                    ui.row().w_fill().p(8).gap(8).children(|ui| {
                        ui.text(error).w_fill();
                        if ui.button("关闭").small().clicked() {
                            self.error = None;
                        }
                    });
                }
                ui.row().fill().children(|ui| {
                    if self.mode == WindowPresentation::Manager {
                        let theme = ui.theme();
                        let list_width = (ui.window_size().0 * 0.34).clamp(300.0, 380.0);
                        ui.column()
                            .w(list_width)
                            .h_fill()
                            .py(6)
                            .bg(theme
                                .surface
                                .alpha(if theme.is_dark() { 0.72 } else { 0.48 }))
                            .children(|ui| self.list(ui));
                        ui.column().w(1).h_fill().bg(theme.border).children(|_| {});
                        self.detail(ui);
                    } else {
                        self.list(ui);
                    }
                });
                self.action_bar(ui);
            });
        ui.context_menu(&background)
            .children(|ui| self.application_menu(ui));
        self.dialogs(ui);
        self.keyboard(ui);
    }
}

fn appearance(theme: &str) -> Appearance {
    match theme {
        "dark" => Appearance::Dark,
        "system" => Appearance::System,
        _ => Appearance::Light,
    }
}

#[cfg(test)]
mod tests;
