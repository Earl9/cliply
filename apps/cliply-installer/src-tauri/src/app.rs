use crate::installer::{
    self, InstallDetection, InstallOptions, InstallOutcome, InstallProgress, InstallerMode,
    UninstallOptions, UninstallOutcome,
};
use cpui::{App, Bitmap, Color, FileDialog, IconName, Options, Theme, Ui, Waker, Window};
use std::sync::mpsc;
use std::thread::JoinHandle;

enum Outcome {
    Installed(InstallOutcome),
    Uninstalled(UninstallOutcome),
}
enum Event {
    Progress(InstallProgress),
    Finished(Result<Outcome, String>),
}
#[derive(PartialEq)]
enum Phase {
    Setup,
    Working,
    Complete,
    Failed,
}

struct InstallerApp {
    brand_icon: Bitmap,
    mode: InstallerMode,
    detection: InstallDetection,
    install_dir: String,
    desktop_shortcut: bool,
    start_on_login: bool,
    launch_after_install: bool,
    remove_user_data: bool,
    phase: Phase,
    progress: InstallProgress,
    error: Option<String>,
    outcome: Option<Outcome>,
    events: Option<mpsc::Receiver<Event>>,
    worker: Option<JoinHandle<()>>,
    auto_start: bool,
    window_positioned: bool,
}

impl InstallerApp {
    fn new() -> Result<Self, String> {
        let mode = installer::detect_mode();
        let detection = installer::detect_installation().map_err(|error| error.to_string())?;
        let install_dir = mode
            .install_dir
            .clone()
            .unwrap_or_else(|| detection.install_dir.clone());
        let auto_start = mode.is_update;
        let launch_after_install = if mode.is_update {
            mode.launch_after_install
        } else {
            true
        };
        Ok(Self {
            brand_icon: Bitmap::from_png(include_bytes!("../icons/128x128.png"))
                .map_err(|error| error.to_string())?,
            mode,
            detection,
            install_dir,
            desktop_shortcut: true,
            start_on_login: true,
            launch_after_install,
            remove_user_data: false,
            phase: Phase::Setup,
            progress: InstallProgress {
                progress: 0,
                step: String::new(),
            },
            error: None,
            outcome: None,
            events: None,
            worker: None,
            auto_start,
            window_positioned: false,
        })
    }

    fn is_update(&self) -> bool {
        self.mode.is_update || self.detection.is_update
    }

    fn start(&mut self, waker: Waker) {
        if self.phase == Phase::Working {
            return;
        }
        if let Err(error) = installer::normalize_install_dir(&self.install_dir) {
            self.error = Some(error.to_string());
            self.phase = Phase::Failed;
            return;
        }
        self.error = None;
        let uninstall = self.mode.is_uninstall;
        let install = InstallOptions {
            install_dir: self.install_dir.clone(),
            create_desktop_shortcut: !self.mode.is_update && self.desktop_shortcut,
            start_on_login: !self.mode.is_update && self.start_on_login,
            is_update: self.is_update(),
            preserve_user_data: self.mode.preserve_user_data || self.is_update(),
            launch_after_install: false,
            parent_pid: self.mode.parent_pid,
        };
        let removal = UninstallOptions {
            install_dir: self.install_dir.clone(),
            remove_user_data: self.remove_user_data,
        };
        let (sender, events) = mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("cliply-installer".into())
            .spawn(move || {
                let action = if uninstall { "卸载" } else { "安装" };
                installer::append_install_log(&format!(
                    "=== 开始{action} Cliply {} ===",
                    env!("CARGO_PKG_VERSION")
                ));
                let progress = |event: InstallProgress| {
                    installer::append_install_log(&format!(
                        "{action} {}%｜{}",
                        event.progress, event.step
                    ));
                    let _ = sender.send(Event::Progress(event));
                    waker.wake();
                };
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    if uninstall {
                        installer::uninstall(removal, progress).map(Outcome::Uninstalled)
                    } else {
                        installer::install(install, progress).map(Outcome::Installed)
                    }
                    .map_err(|error| installer::record_failure(action, &error))
                }))
                .unwrap_or_else(|_| {
                    installer::append_install_log("安装任务异常中止");
                    Err("安装任务异常中止，请查看日志后重试。".into())
                });
                let _ = sender.send(Event::Finished(result));
                waker.wake();
            });
        match worker {
            Ok(worker) => {
                self.worker = Some(worker);
                self.events = Some(events);
                self.phase = Phase::Working;
                self.progress = InstallProgress {
                    progress: 0,
                    step: format!(
                        "正在准备{} Cliply",
                        if uninstall {
                            "卸载"
                        } else if self.is_update() {
                            "更新"
                        } else {
                            "安装"
                        }
                    ),
                };
            }
            Err(error) => {
                self.error = Some(format!("无法启动安装任务：{error}"));
                self.phase = Phase::Failed;
            }
        }
    }

    fn poll(&mut self) {
        if let Some(events) = &self.events {
            for event in events.try_iter() {
                match event {
                    Event::Progress(progress) => self.progress = progress,
                    Event::Finished(Ok(outcome)) => {
                        self.outcome = Some(outcome);
                        self.phase = Phase::Complete;
                        self.progress.progress = 100;
                    }
                    Event::Finished(Err(error)) => {
                        self.error = Some(error);
                        self.phase = Phase::Failed;
                    }
                }
            }
        }
        if self.worker.as_ref().is_some_and(JoinHandle::is_finished) {
            if let Some(worker) = self.worker.take() {
                if worker.join().is_err() {
                    self.error = Some("安装任务异常退出，请查看安装日志后重试。".into());
                    self.phase = Phase::Failed;
                }
            }
        }
    }

    fn action_name(&self) -> &'static str {
        if self.mode.is_uninstall {
            "卸载"
        } else if self.is_update() {
            "更新"
        } else {
            "安装"
        }
    }

    fn title(&self) -> String {
        match self.phase {
            Phase::Setup => format!("{} Cliply", self.action_name()),
            Phase::Working => format!("正在{} Cliply", self.action_name()),
            Phase::Complete => format!("{}完成", self.action_name()),
            Phase::Failed => format!("{}失败", self.action_name()),
        }
    }

    fn subtitle(&self) -> &'static str {
        match self.phase {
            Phase::Working => "正在处理程序文件，请稍候。",
            Phase::Complete if self.mode.is_uninstall => "Cliply 已从此设备移除。",
            Phase::Complete => "可启动 Cliply 查看和管理剪贴板历史记录。",
            Phase::Failed => "请根据错误信息处理问题后重试。",
            Phase::Setup if self.mode.is_uninstall => "卸载 Cliply，并选择是否保留用户数据。",
            Phase::Setup if self.is_update() => "更新 Cliply，保留现有历史记录和应用设置。",
            Phase::Setup => "选择安装目录并配置安装选项。",
        }
    }

    fn version(&self) -> &str {
        self.mode
            .target_version
            .as_deref()
            .unwrap_or(env!("CARGO_PKG_VERSION"))
    }

    fn sidebar(&self, ui: &mut Ui<'_>) {
        let theme = ui.theme();
        ui.column()
            .w(204)
            .h_fill()
            .p(24)
            .gap(20)
            .bg(theme
                .surface
                .mix(theme.accent, if theme.is_dark() { 0.10 } else { 0.045 }))
            .children(|ui| {
                ui.row().w_fill().gap(10).items_center().children(|ui| {
                    ui.image(&self.brand_icon).size(36, 36);
                    ui.text("Cliply").text_size(23).font_semibold();
                });
                ui.text("剪贴板历史记录\n管理与快速粘贴")
                    .w_fill()
                    .text_size(14)
                    .muted();
                ui.separator();
                let current = match self.phase {
                    Phase::Setup => 0,
                    Phase::Working | Phase::Failed => 1,
                    Phase::Complete => 2,
                };
                for (index, label) in ["准备", self.action_name(), "完成"].into_iter().enumerate()
                {
                    let active = index == current;
                    ui.row()
                        .w_fill()
                        .gap(10)
                        .py(8)
                        .items_center()
                        .children(|ui| {
                            let tint = if index <= current {
                                theme.accent
                            } else {
                                theme.muted_foreground
                            };
                            ui.column()
                                .w(26)
                                .h(26)
                                .center()
                                .rounded(13)
                                .bg(if active { theme.accent } else { theme.surface })
                                .children(|ui| {
                                    if index < current {
                                        ui.icon(IconName::Check).size(14).text_color(tint);
                                    } else {
                                        ui.text(index + 1).text_size(12).text_color(if active {
                                            theme.accent_foreground
                                        } else {
                                            tint
                                        });
                                    }
                                });
                            ui.text(label).text_size(13).text_color(if active {
                                theme.foreground
                            } else {
                                theme.muted_foreground
                            });
                        });
                }
                ui.spacer();
                ui.text("Windows · x64").text_size(11).muted();
                ui.text(format!("版本 {}", self.version()))
                    .w_fill()
                    .text_size(11)
                    .muted();
            });
    }

    fn setup(&mut self, ui: &mut Ui<'_>) {
        let theme = ui.theme();
        ui.column()
            .w_fill()
            .p(16)
            .gap(12)
            .bg(theme.surface)
            .border(1, theme.border)
            .rounded(10)
            .children(|ui| {
                ui.field("安装目录").children(|ui| {
                    if self.mode.is_update || self.mode.is_uninstall {
                        ui.text(&self.install_dir)
                            .w_fill()
                            .selectable()
                            .text_size(13);
                    } else {
                        ui.row().w_fill().gap(8).children(|ui| {
                            ui.text_input(&mut self.install_dir).w_fill();
                            if ui.button("浏览…").outline().clicked() {
                                ui.show_file_dialog(
                                    "install-dir",
                                    FileDialog::open_folder().title("选择安装目录"),
                                );
                            }
                        });
                    }
                });
                ui.text(if self.mode.is_uninstall {
                    "仅移除此目录中的 Cliply 程序文件。"
                } else if self.is_update() {
                    "已检测到现有安装，历史记录和应用设置将保留。"
                } else {
                    "程序文件将安装到此位置。"
                })
                .w_fill()
                .text_size(12)
                .muted();
            });
        if let Some(paths) = ui.file_dialog_result("install-dir") {
            if let Some(path) = paths.first() {
                self.install_dir = path.to_string_lossy().into_owned();
            }
        }
        if self.mode.is_uninstall {
            ui.column()
                .w_fill()
                .p(16)
                .gap(12)
                .bg(theme.surface)
                .border(1, theme.border)
                .rounded(10)
                .children(|ui| {
                    ui.text("用户数据").font_semibold();
                    ui.checkbox(&mut self.remove_user_data, "同时删除历史记录和应用设置");
                    ui.text(if self.remove_user_data {
                        "历史记录和应用设置将被永久删除，无法恢复。"
                    } else {
                        "默认保留用户数据，重新安装后可继续使用。"
                    })
                    .w_fill()
                    .text_size(12)
                    .text_color(if self.remove_user_data {
                        theme.danger
                    } else {
                        theme.muted_foreground
                    });
                });
        } else if !self.mode.is_update {
            ui.column()
                .w_fill()
                .p(16)
                .gap(14)
                .bg(theme.surface)
                .border(1, theme.border)
                .rounded(10)
                .children(|ui| {
                    ui.text("安装选项").font_semibold();
                    ui.checkbox(&mut self.desktop_shortcut, "创建桌面快捷方式");
                    ui.checkbox(&mut self.start_on_login, "开机启动 Cliply");
                    ui.text("开机启动选项可在应用设置中更改。")
                        .w_fill()
                        .text_size(12)
                        .muted();
                });
        }
    }

    fn working(&self, ui: &mut Ui<'_>) {
        let theme = ui.theme();
        ui.column()
            .w_fill()
            .p(20)
            .gap(18)
            .bg(theme.surface)
            .border(1, theme.border)
            .rounded(10)
            .children(|ui| {
                ui.row().w_fill().gap(12).items_center().children(|ui| {
                    ui.text(&self.progress.step).w_fill().font_semibold();
                    ui.text(format!("{}%", self.progress.progress.min(100)))
                        .text_size(22)
                        .font_semibold()
                        .text_color(theme.accent);
                });
                ui.progress(f64::from(self.progress.progress.min(100)) / 100.0)
                    .w_fill();
                ui.separator();
                ui.text("安装目录").text_size(12).muted();
                ui.text(&self.install_dir).w_fill().text_size(12);
            });
        ui.text(if self.mode.is_uninstall && self.remove_user_data {
            "正在卸载程序并删除用户数据。"
        } else {
            "历史记录和应用设置将保留。"
        })
        .w_fill()
        .text_size(12)
        .muted();
    }

    fn complete(&mut self, ui: &mut Ui<'_>) {
        let theme = ui.theme();
        ui.column()
            .w_fill()
            .p(20)
            .gap(16)
            .bg(theme.surface)
            .border(1, theme.border)
            .rounded(10)
            .children(|ui| {
                ui.row().w_fill().gap(12).items_center().children(|ui| {
                    ui.column()
                        .w(40)
                        .h(40)
                        .center()
                        .rounded(20)
                        .bg(theme.success.alpha(0.12))
                        .children(|ui| {
                            ui.icon(IconName::Check).size(22).text_color(theme.success);
                        });
                    ui.text(if self.mode.is_uninstall {
                        "已完成卸载"
                    } else {
                        "Cliply 已安装"
                    })
                    .font_semibold()
                    .text_size(16);
                });
                match &self.outcome {
                    Some(Outcome::Installed(outcome)) => {
                        ui.text(&outcome.install_dir).w_fill().text_size(12).muted();
                        ui.separator();
                        ui.checkbox(&mut self.launch_after_install, "启动 Cliply");
                    }
                    Some(Outcome::Uninstalled(outcome)) => {
                        ui.text(if outcome.user_data_removed {
                            "用户数据已删除。"
                        } else {
                            "历史记录和应用设置已保留。"
                        })
                        .w_fill()
                        .muted();
                    }
                    None => {
                        ui.text("操作已完成。").muted();
                    }
                }
            });
    }

    fn finish(&mut self, ui: &mut Ui<'_>) {
        if self.launch_after_install {
            if let Some(Outcome::Installed(outcome)) = &self.outcome {
                if let Err(error) = installer::launch_cliply(outcome.install_dir.clone()) {
                    self.error = Some(error.to_string());
                    return;
                }
            }
        }
        ui.quit();
    }

    fn footer(&mut self, ui: &mut Ui<'_>) {
        ui.separator();
        ui.row().w_fill().gap(8).items_center().children(|ui| {
            if ui.button("安装日志").small().ghost().clicked() {
                if let Err(error) = installer::open_installer_log_directory() {
                    self.error = Some(error.to_string());
                }
            }
            if ui.button("版本发布页").small().ghost().clicked() {
                if let Err(error) = installer::open_release_page() {
                    self.error = Some(error.to_string());
                }
            }
            ui.spacer();
            match self.phase {
                Phase::Setup | Phase::Failed => {
                    if ui.button("取消").outline().clicked() {
                        ui.quit();
                    }
                    let label = if self.phase == Phase::Failed {
                        "重试".into()
                    } else {
                        format!("{} Cliply", self.action_name())
                    };
                    let button = ui.button(label);
                    let button = if self.mode.is_uninstall {
                        button.danger()
                    } else {
                        button.primary()
                    };
                    if button.clicked() {
                        if self.mode.is_uninstall {
                            ui.open_dialog("confirm-uninstall");
                        } else {
                            self.start(ui.waker());
                        }
                    }
                }
                Phase::Working => {
                    ui.button("正在处理…").primary().disabled(true);
                }
                Phase::Complete => {
                    if ui.button("完成").primary().clicked() {
                        self.finish(ui);
                    }
                }
            }
        });
    }
}

impl App for InstallerApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if !std::mem::replace(&mut self.window_positioned, true) {
            if let Err(error) = crate::window::center_initial_window() {
                eprintln!("安装程序窗口居中失败：{error}");
                self.error = Some(format!("无法居中显示安装程序窗口：{error}"));
            }
        }
        if std::mem::take(&mut self.auto_start) {
            self.start(ui.waker());
        }
        self.poll();
        let compact = ui.window_size().0 < 720.0;
        let theme = ui.theme();
        ui.row().fill().bg(theme.background).children(|ui| {
            if !compact {
                self.sidebar(ui);
            }
            ui.column()
                .fill()
                .p(if compact { 24 } else { 28 })
                .gap(18)
                .children(|ui| {
                    ui.row().w_fill().gap(12).items_center().children(|ui| {
                        if compact {
                            ui.image(&self.brand_icon).size(36, 36);
                        }
                        ui.column().w_fill().gap(6).children(|ui| {
                            ui.text(self.title()).text_size(26).font_semibold();
                            ui.text(self.subtitle()).w_fill().text_size(12).muted();
                        });
                    });
                    if let Some(source) = &self.mode.source_version {
                        ui.text(format!("{source} → {}", self.version()))
                            .w_fill()
                            .text_size(12)
                            .muted();
                    } else if compact {
                        ui.text(format!("版本 {}", self.version()))
                            .text_size(11)
                            .muted();
                    }
                    // 内容独立滚动，长错误与路径不会挤出底部操作。
                    ui.scroll().fill().gap(16).children(|ui| {
                        if let Some(error) = &self.error {
                            ui.alert(error).danger();
                        }
                        match self.phase {
                            Phase::Setup | Phase::Failed => self.setup(ui),
                            Phase::Working => self.working(ui),
                            Phase::Complete => self.complete(ui),
                        }
                    });
                    self.footer(ui);
                });
        });
        let confirmation = ui
            .alert_dialog(
                "confirm-uninstall",
                if self.remove_user_data {
                    "确认卸载 Cliply 并永久删除用户数据？"
                } else {
                    "确认卸载 Cliply？"
                },
            )
            .confirm("卸载")
            .danger();
        if confirmation.confirmed() {
            self.start(ui.waker());
        }
    }

    fn close_requested(&mut self, _window: Window) -> bool {
        self.phase != Phase::Working
    }
}

fn installer_theme() -> Theme {
    Theme {
        background: Color::hex(0xf7f8fa),
        ..Theme::light()
    }
    .with_accent(Color::hex(0x1b4ed8))
    .with_font_size(13)
    .with_radius(8)
}

pub fn run() -> Result<(), String> {
    let app = InstallerApp::new()?;
    let icon = app.brand_icon.clone();
    cpui::run(
        Options::new(crate::window::TITLE)
            .size(780, 600)
            .min_size(620, 540)
            .themes(
                installer_theme(),
                Theme::dark()
                    .with_accent(Color::hex(0x5083f2))
                    .with_font_size(13)
                    .with_radius(8),
            )
            .icon(icon),
        app,
    )
    .map_err(|error| error.to_string())
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
