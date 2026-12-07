//! 使用生产首帧流程检查隐藏启动；仅创建合成数据和隔离窗口。
use super::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use std::time::{Duration, Instant};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::IsWindowVisible};

struct Probe {
    state: CliplyApp,
    started: bool,
    finished: Arc<AtomicBool>,
    result: Arc<Mutex<Result<(), String>>>,
}

impl App for Probe {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if self.finished.load(Ordering::Acquire) {
            ui.quit();
            return;
        }
        self.state.ui(ui);
        if !std::mem::replace(&mut self.started, true) {
            let handle = self.state.host.window.load(Ordering::Acquire);
            assert_ne!(handle, 0);
            let app = self.state.app.clone();
            let finished = self.finished.clone();
            let result = self.result.clone();
            std::thread::spawn(move || {
                *result.lock().unwrap() = check_startup(handle, &app);
                finished.store(true, Ordering::Release);
                app.wake();
            });
        }
    }
}

fn check_startup(handle: isize, app: &AppContext) -> Result<(), String> {
    let visible = || unsafe { IsWindowVisible(handle as HWND) != 0 };
    // 覆盖首帧之后的显示请求，以及后台通知引起的后续重绘。
    let until = Instant::now() + Duration::from_millis(900);
    while Instant::now() < until {
        if visible() {
            return Err("隐藏启动期间意外显示了窗口".into());
        }
        app.wake();
        std::thread::sleep(Duration::from_millis(20));
    }
    app.publish(AppEvent::Action(UiAction::ToggleWindow));
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until {
        if visible() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err("用户主动唤起后窗口仍未显示".into())
}

pub(super) fn run(stage: &str) -> Result<(), String> {
    let mode = if stage.contains("manager") {
        WindowPresentation::Manager
    } else {
        WindowPresentation::Quick
    };
    let mut state = preview_data::state(mode);
    if stage.contains("setting") {
        // 从保存设置重新构造，验证无需命令行参数也能隐藏启动。
        let mut settings = state.settings.clone();
        settings.start_minimized = true;
        let (app, events) = AppContext::new(state.app.data_dir().into(), state.host.clone());
        state = CliplyApp::state(app, state.host.clone(), events, settings)?;
    }
    state.list_running = true;
    state.update.auto_started = true;
    let finished = Arc::new(AtomicBool::new(false));
    let result = Arc::new(Mutex::new(Err("隐藏启动检查未完成".into())));
    let watchdog = finished.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(8));
        if !watchdog.load(Ordering::Acquire) {
            eprintln!("隐藏启动检查超时");
            std::process::exit(2);
        }
    });
    cpui::run(
        state.options(),
        Probe {
            state,
            started: false,
            finished,
            result: result.clone(),
        },
    )
    .map_err(|error| error.to_string())?;
    result.lock().unwrap().clone()?;
    println!("PASS: {stage} 首帧与后台重绘保持隐藏，主动唤起后正常显示");
    Ok(())
}
