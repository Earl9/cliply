#![allow(dead_code)]
// 隔离运行：仅创建测试窗口，临时注册 Ctrl+Alt+Shift+F24，不使用用户数据、剪贴板或托盘。
#[path = "../src/desktop.rs"]
mod desktop;
#[path = "../src/error.rs"]
mod error;
#[path = "../src/runtime.rs"]
mod runtime;
#[path = "../src/window_presentation.rs"]
mod window_presentation;
mod platform {
    // 本示例只检查自己的窗口唤醒，不保存用户当前的前台应用。
    pub fn remember_paste_target(_: Option<isize>) {}
}
mod models {
    pub mod settings {
        include!("../src/models/settings.rs");
    }
    pub mod update {
        include!("../src/models/update.rs");
    }
}
mod tray {
    pub struct NativeTray;
    impl NativeTray {
        pub fn new(_: &crate::runtime::AppContext) -> Result<Self, String> {
            Ok(Self)
        }
        pub fn refresh(&mut self, _: bool) -> Result<(), String> {
            Ok(())
        }
    }
    pub fn set_event_handlers(_: std::sync::mpsc::Sender<crate::runtime::UiAction>) {}
}
use runtime::DesktopHost;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM},
    System::Threading::GetCurrentThreadId,
    UI::WindowsAndMessaging::*,
};
#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmIsCompositionEnabled(enabled: *mut i32) -> i32;
}
unsafe extern "system" fn find(window: HWND, out: LPARAM) -> i32 {
    let mut title = [0u16; 128];
    let len = unsafe { GetWindowTextW(window, title.as_mut_ptr(), 128) };
    if String::from_utf16_lossy(&title[..len.max(0) as usize]) == "Cliply 隐藏唤醒隔离检查"
    {
        unsafe {
            *(out as *mut HWND) = window;
        }
        0
    } else {
        1
    }
}
unsafe extern "system" fn find_hotkey(window: HWND, out: LPARAM) -> i32 {
    let mut process = 0;
    unsafe {
        GetWindowThreadProcessId(window, &mut process);
    }
    let mut class = [0u16; 128];
    let len = unsafe { GetClassNameW(window, class.as_mut_ptr(), 128) };
    if process == std::process::id()
        && String::from_utf16_lossy(&class[..len.max(0) as usize]) == "global_hotkey_app"
    {
        unsafe {
            *(out as *mut HWND) = window;
        }
        0
    } else {
        1
    }
}
struct Probe {
    app: runtime::AppContext,
    host: Arc<desktop::NativeHost>,
    events: mpsc::Receiver<runtime::AppEvent>,
    started: bool,
    success: Arc<AtomicBool>,
}
impl cpui::App for Probe {
    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        if !self.started {
            self.started = true;
            let mut handle: HWND = std::ptr::null_mut();
            unsafe {
                EnumThreadWindows(
                    GetCurrentThreadId(),
                    Some(find),
                    &mut handle as *mut HWND as LPARAM,
                );
            }
            assert!(!handle.is_null());
            self.host.window.store(handle as isize, Ordering::Release);
            let wake = ui.waker();
            self.app.set_waker(move || wake.wake());
            let address = handle as isize;
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(300));
                unsafe {
                    ShowWindowAsync(address as HWND, SW_HIDE);
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
                assert_eq!(unsafe { IsWindowVisible(address as HWND) }, 0);
                let mut hotkey_window: HWND = std::ptr::null_mut();
                unsafe {
                    EnumWindows(Some(find_hotkey), &mut hotkey_window as *mut HWND as LPARAM);
                }
                assert!(!hotkey_window.is_null());
                let key: global_hotkey::hotkey::HotKey = "Ctrl+Alt+Shift+F24".parse().unwrap();
                // 只向本测试进程的 hotkey HWND 投递消息，不模拟用户键盘输入。
                assert_ne!(
                    unsafe {
                        PostMessageW(
                            hotkey_window,
                            WM_HOTKEY,
                            key.id() as usize,
                            (0x87 << 16) | 7,
                        )
                    },
                    0
                );
            });
        }
        ui.text("隐藏后通过后台通知唤醒，检查完成自动退出。");
        if let Ok(runtime::AppEvent::Action(runtime::UiAction::ToggleWindow)) =
            self.events.try_recv()
        {
            assert_eq!(
                unsafe { IsWindowVisible(self.host.window.load(Ordering::Acquire) as HWND) },
                0
            );
            self.success.store(true, Ordering::Release);
            ui.quit();
        }
    }
}
fn main() {
    let mut composition = 0;
    let result = unsafe { DwmIsCompositionEnabled(&mut composition) };
    println!("DWM HRESULT={result}, composition_enabled={composition}");
    let success = Arc::new(AtomicBool::new(false));
    let timeout = success.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(5));
        if !timeout.load(Ordering::Acquire) {
            eprintln!("隐藏窗口未消费后台唤醒事件");
            std::process::exit(2);
        }
    });
    let host = Arc::new(desktop::NativeHost::default());
    let (app, events) = runtime::AppContext::new(
        std::env::temp_dir().join("cliply-wake-unused"),
        host.clone(),
    );
    host.start(app.clone()).unwrap();
    host.register_shortcut("Ctrl+Alt+Shift+F24").unwrap();
    struct StopHost(Arc<desktop::NativeHost>);
    impl Drop for StopHost {
        fn drop(&mut self) {
            self.0.shutdown();
        }
    }
    let _stop = StopHost(host.clone());
    cpui::run(
        cpui::Options::new("Cliply 隐藏唤醒隔离检查").size(360, 140),
        Probe {
            app,
            host,
            events,
            started: false,
            success: success.clone(),
        },
    )
    .unwrap();
    assert!(success.load(Ordering::Acquire));
    println!("PASS: 注册的测试热键经 WM_HOTKEY 和生产宿主成功唤醒实际 CPUI 隐藏窗口");
}
