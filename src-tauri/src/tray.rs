use crate::error::CliplyError;
use crate::runtime::{AppContext, UiAction};
use crate::services::settings_service;
use std::sync::mpsc;
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

pub struct NativeTray {
    tray: TrayIcon,
    monitoring: MenuItem,
}

impl NativeTray {
    pub fn new(app: &AppContext) -> Result<Self, String> {
        let paused = settings_service::is_monitoring_paused(app);
        let monitoring =
            MenuItem::with_id("toggle_monitoring", monitoring_label(paused), true, None);
        let menu = Menu::with_items(&[
            &MenuItem::with_id("quick", "快速粘贴", true, None),
            &MenuItem::with_id("open", "历史管理", true, None),
            &PredefinedMenuItem::separator(),
            &monitoring,
            &MenuItem::with_id("clear_history", "清空未固定记录", true, None),
            &MenuItem::with_id("settings", "设置", true, None),
            &MenuItem::with_id("about", "关于 Cliply", true, None),
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id("exit", "退出", true, None),
        ])
        .map_err(|error| error.to_string())?;
        let image = image::load_from_memory(include_bytes!("../icons/tray-32.png"))
            .map_err(|error| error.to_string())?
            .into_rgba8();
        let (width, height) = image.dimensions();
        let icon =
            Icon::from_rgba(image.into_raw(), width, height).map_err(|error| error.to_string())?;
        let tray = TrayIconBuilder::new()
            .with_id("cliply-main-tray")
            .with_icon(icon)
            .with_tooltip(tooltip(paused))
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .map_err(|error| error.to_string())?;
        Ok(Self { tray, monitoring })
    }

    pub fn refresh(&mut self, paused: bool) -> Result<(), String> {
        self.monitoring.set_text(monitoring_label(paused));
        self.tray
            .set_tooltip(Some(tooltip(paused)))
            .map_err(|error| error.to_string())
    }
}

pub fn set_event_handlers(actions: mpsc::Sender<UiAction>) {
    let click_actions = actions.clone();
    TrayIconEvent::set_event_handler(Some(move |event| {
        if matches!(
            event,
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
        ) {
            let _ = click_actions.send(UiAction::ShowDefault);
        }
    }));
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let action = match event.id.as_ref() {
            "quick" => UiAction::ShowQuick,
            "open" => UiAction::ShowManager,
            "toggle_monitoring" => UiAction::ToggleMonitoring,
            "clear_history" => UiAction::ClearHistory,
            "settings" => UiAction::OpenSettings,
            "about" => UiAction::OpenAbout,
            "exit" => UiAction::Quit,
            _ => return,
        };
        let _ = actions.send(action);
    }));
}

pub fn refresh_tray(app: &AppContext) -> Result<(), CliplyError> {
    app.host()
        .refresh_tray(settings_service::is_monitoring_paused(app))
}

fn monitoring_label(paused: bool) -> &'static str {
    if paused {
        "恢复监听"
    } else {
        "暂停监听"
    }
}

fn tooltip(paused: bool) -> &'static str {
    if paused {
        "Cliply · 监听已暂停"
    } else {
        "Cliply · 剪贴板监听中"
    }
}
