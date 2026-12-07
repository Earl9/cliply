//! 原生桌面宿主。托盘和全局快捷键共用独立的 Windows 消息循环。

use crate::error::CliplyError;
use crate::runtime::{AppContext, AppEvent, DesktopHost, UiAction};
use crate::window_presentation::WindowPresentation;
use global_hotkey::{hotkey::HotKey, GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, AtomicIsize, Ordering},
    mpsc, Arc, Mutex, OnceLock,
};
use std::thread::JoinHandle;
use std::time::Duration;

enum HostCommand {
    Register(HotKey),
    Unregister(HotKey),
    UnregisterAll,
    Probe(HotKey),
    RefreshTray(bool),
    Stop,
}

struct Request {
    command: HostCommand,
    reply: mpsc::SyncSender<Result<(), String>>,
}

pub struct NativeHost {
    pub window: AtomicIsize,
    pub quick: AtomicBool,
    pub changing: AtomicBool,
    pub pinned: AtomicBool,
    registered: Arc<Mutex<HashMap<u32, HotKey>>>,
    client: OnceLock<(mpsc::Sender<Request>, u32)>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Default for NativeHost {
    fn default() -> Self {
        Self {
            window: AtomicIsize::new(0),
            quick: AtomicBool::new(true),
            changing: AtomicBool::new(false),
            pinned: AtomicBool::new(false),
            registered: Arc::new(Mutex::new(HashMap::new())),
            client: OnceLock::new(),
            thread: Mutex::new(None),
        }
    }
}

fn platform_error(error: impl std::fmt::Display) -> CliplyError {
    CliplyError::PlatformUnavailable(error.to_string())
}

impl NativeHost {
    #[cfg(windows)]
    pub fn start(&self, app: AppContext) -> Result<(), CliplyError> {
        use windows_sys::Win32::{
            System::Threading::GetCurrentThreadId, UI::WindowsAndMessaging::*,
        };
        let (sender, requests) = mpsc::channel::<Request>();
        let (ready, started) = mpsc::sync_channel(1);
        let registered = self.registered.clone();
        let thread = std::thread::Builder::new()
            .name("cliply-desktop".into())
            .spawn(move || {
                let setup = (|| -> Result<_, String> {
                    let manager = GlobalHotKeyManager::new().map_err(|error| error.to_string())?;
                    let tray = crate::tray::NativeTray::new(&app)?;
                    // 先建立线程消息队列，再把线程 ID 交给调用方。
                    let mut message = MSG::default();
                    unsafe {
                        PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
                    }
                    Ok((manager, tray, unsafe { GetCurrentThreadId() }))
                })();
                let (manager, mut tray, thread_id) = match setup {
                    Ok(state) => state,
                    Err(error) => {
                        let _ = ready.send(Err(error));
                        return;
                    }
                };
                let (actions, action_queue) = mpsc::channel();
                let hotkey_actions = actions.clone();
                let registered_for_events = registered.clone();
                GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
                    if event.state == HotKeyState::Pressed
                        && registered_for_events
                            .lock()
                            .unwrap_or_else(|error| error.into_inner())
                            .contains_key(&event.id)
                    {
                        // 在任何窗口恢复或 UI 排队之前记录快捷键触发时的目标。
                        crate::platform::remember_paste_target(None);
                        let _ = hotkey_actions.send(UiAction::ToggleWindow);
                    }
                }));
                crate::tray::set_event_handlers(actions);
                if ready.send(Ok(thread_id)).is_err() {
                    return;
                }
                let mut message = MSG::default();
                loop {
                    let status = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
                    if status <= 0 {
                        if status < 0 {
                            app.publish(AppEvent::Error("桌面消息循环异常退出".into()));
                        }
                        break;
                    }
                    if message.message == WM_APP + 1 {
                        while let Ok(request) = requests.try_recv() {
                            let stop = matches!(request.command, HostCommand::Stop);
                            let result =
                                handle_command(request.command, &manager, &registered, &mut tray);
                            let _ = request.reply.send(result);
                            if stop {
                                return;
                            }
                        }
                    } else {
                        unsafe {
                            TranslateMessage(&message);
                            DispatchMessageW(&message);
                        }
                    }
                    for mut action in action_queue.try_iter() {
                        if !matches!(
                            action,
                            UiAction::ToggleWindow | UiAction::Quit | UiAction::ToggleMonitoring
                        ) {
                            crate::platform::remember_paste_target(app.host().main_window_handle());
                        }
                        if let Some(handle) = app.host().main_window_handle() {
                            let handle = handle as windows_sys::Win32::Foundation::HWND;
                            let minimized = unsafe { IsIconic(handle) != 0 };
                            if minimized {
                                // CPUI 不渲染最小化窗口；先恢复尺寸，UI 才能处理托盘动作。
                                unsafe {
                                    ShowWindowAsync(handle, SW_RESTORE);
                                }
                                if matches!(action, UiAction::ToggleWindow) {
                                    action = UiAction::ShowDefault;
                                }
                                if matches!(action, UiAction::Quit | UiAction::ToggleMonitoring) {
                                    unsafe {
                                        ShowWindowAsync(handle, SW_HIDE);
                                    }
                                }
                            }
                        }
                        app.publish(AppEvent::Action(action));
                    }
                }
            })?;
        let thread_id = match started.recv().map_err(platform_error)? {
            Ok(id) => id,
            Err(error) => {
                let _ = thread.join();
                return Err(platform_error(error));
            }
        };
        self.client
            .set((sender, thread_id))
            .map_err(|_| platform_error("桌面宿主已经启动"))?;
        *self
            .thread
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(thread);
        Ok(())
    }

    #[cfg(not(windows))]
    pub fn start(&self, _app: AppContext) -> Result<(), CliplyError> {
        Err(platform_error("当前 Cliply 原生宿主仅支持 Windows"))
    }

    fn request(&self, command: HostCommand) -> Result<(), CliplyError> {
        let (sender, thread_id) = self
            .client
            .get()
            .ok_or_else(|| platform_error("桌面宿主尚未就绪"))?;
        let (reply, result) = mpsc::sync_channel(1);
        sender
            .send(Request { command, reply })
            .map_err(platform_error)?;
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_APP};
            if PostThreadMessageW(*thread_id, WM_APP + 1, 0, 0) == 0 {
                return Err(platform_error(std::io::Error::last_os_error()));
            }
        }
        result
            .recv_timeout(Duration::from_secs(5))
            .map_err(platform_error)?
            .map_err(platform_error)
    }

    pub fn shutdown(&self) {
        if let Some(thread) = self
            .thread
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take()
        {
            match self.request(HostCommand::Stop) {
                Ok(()) => {
                    if thread.join().is_err() {
                        eprintln!("桌面宿主退出失败");
                    }
                }
                Err(error) => eprintln!("无法停止桌面宿主：{error}"),
            }
        }
    }
}

fn handle_command(
    command: HostCommand,
    manager: &GlobalHotKeyManager,
    registered: &Mutex<HashMap<u32, HotKey>>,
    tray: &mut crate::tray::NativeTray,
) -> Result<(), String> {
    let mut registered = registered.lock().unwrap_or_else(|error| error.into_inner());
    match command {
        HostCommand::Register(key) => {
            manager.register(key).map_err(|error| error.to_string())?;
            registered.insert(key.id(), key);
        }
        HostCommand::Unregister(key) => {
            manager.unregister(key).map_err(|error| error.to_string())?;
            registered.remove(&key.id());
        }
        HostCommand::UnregisterAll | HostCommand::Stop => {
            let keys: Vec<_> = registered.values().copied().collect();
            manager
                .unregister_all(&keys)
                .map_err(|error| error.to_string())?;
            registered.clear();
        }
        HostCommand::Probe(key) => {
            manager.register(key).map_err(|error| error.to_string())?;
            manager.unregister(key).map_err(|error| error.to_string())?;
        }
        HostCommand::RefreshTray(paused) => tray.refresh(paused)?,
    }
    Ok(())
}

impl DesktopHost for NativeHost {
    fn wake_hidden_window(&self) {
        #[cfg(windows)]
        if let Some(handle) = self.main_window_handle() {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                IsIconic, IsWindowVisible, PostMessageW, WM_PAINT,
            };
            let handle = handle as windows_sys::Win32::Foundation::HWND;
            // CPUI 的 Waker 只调用 winit::request_redraw。Windows 不会为 SW_HIDE
            // 窗口生成 WM_PAINT，因此显式投递一次重绘消息，让 UI 线程读取事件。
            // 必须异步投递，避免后台线程与窗口线程同步互等；不改变可见性或前台。
            unsafe {
                if IsWindowVisible(handle) == 0
                    && IsIconic(handle) == 0
                    && PostMessageW(handle, WM_PAINT, 0, 0) == 0
                {
                    eprintln!("无法唤醒隐藏窗口：{}", std::io::Error::last_os_error());
                }
            }
        }
    }

    fn main_window_handle(&self) -> Option<isize> {
        let handle = self.window.load(Ordering::Acquire);
        (handle != 0).then_some(handle)
    }

    fn presentation(&self) -> WindowPresentation {
        if self.quick.load(Ordering::Acquire) {
            WindowPresentation::Quick
        } else {
            WindowPresentation::Manager
        }
    }

    fn hide_window(&self) -> Result<(), CliplyError> {
        #[cfg(windows)]
        if let Some(handle) = self.main_window_handle() {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::ShowWindowAsync(
                    handle as _,
                    windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE,
                );
            }
        }
        Ok(())
    }

    fn register_shortcut(&self, shortcut: &str) -> Result<(), CliplyError> {
        self.request(HostCommand::Register(
            shortcut.parse().map_err(platform_error)?,
        ))
    }

    fn probe_shortcut(&self, shortcut: &str) -> Result<(), CliplyError> {
        self.request(HostCommand::Probe(
            shortcut.parse().map_err(platform_error)?,
        ))
    }

    fn unregister_shortcut(&self, shortcut: &str) -> Result<(), CliplyError> {
        self.request(HostCommand::Unregister(
            shortcut.parse().map_err(platform_error)?,
        ))
    }

    fn is_shortcut_registered(&self, shortcut: &str) -> bool {
        shortcut.parse::<HotKey>().ok().is_some_and(|key| {
            self.registered
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .contains_key(&key.id())
        })
    }

    fn unregister_all_shortcuts(&self) -> Result<(), CliplyError> {
        self.request(HostCommand::UnregisterAll)
    }

    fn refresh_tray(&self, paused: bool) -> Result<(), CliplyError> {
        self.request(HostCommand::RefreshTray(paused))
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
        UI::WindowsAndMessaging::*,
    };

    unsafe extern "system" fn probe_window(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if message == WM_NCCREATE {
            let create = unsafe { &*(lparam as *const CREATESTRUCTW) };
            unsafe {
                SetWindowLongPtrW(window, GWLP_USERDATA, create.lpCreateParams as isize);
            }
        } else if message == WM_PAINT {
            let count = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const AtomicU32;
            if !count.is_null() {
                unsafe { &*count }.fetch_add(1, Ordering::Relaxed);
            }
        }
        unsafe { DefWindowProcW(window, message, wparam, lparam) }
    }

    #[test]
    fn hidden_window_receives_background_wake_without_becoming_visible() {
        // 独立的隐藏 HWND，不启动 Cliply、注册全局热键、读取数据库或操作剪贴板。
        let name: Vec<u16> = format!("Cliply.WakeProbe.{}", unsafe { GetCurrentThreadId() })
            .encode_utf16()
            .chain([0])
            .collect();
        let paints = AtomicU32::new(0);
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let class = WNDCLASSW {
            lpfnWndProc: Some(probe_window),
            hInstance: instance,
            lpszClassName: name.as_ptr(),
            ..Default::default()
        };
        assert_ne!(unsafe { RegisterClassW(&class) }, 0);
        let window = unsafe {
            CreateWindowExW(
                0,
                name.as_ptr(),
                name.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                160,
                120,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                &paints as *const AtomicU32 as *const std::ffi::c_void,
            )
        };
        assert!(!window.is_null());
        struct Cleanup(HWND, Vec<u16>, windows_sys::Win32::Foundation::HMODULE);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                unsafe {
                    DestroyWindow(self.0);
                    UnregisterClassW(self.1.as_ptr(), self.2);
                }
            }
        }
        let _cleanup = Cleanup(window, name, instance);
        let host = Arc::new(NativeHost::default());
        host.window.store(window as isize, Ordering::Release);
        let (app, events) =
            AppContext::new(std::env::temp_dir().join("cliply-wake-probe-unused"), host);
        // 模拟 CPUI Waker 的普通重绘请求：隐窗仅 invalidation 不会触发 WM_PAINT。
        let address = window as isize;
        app.set_waker(move || unsafe {
            windows_sys::Win32::Graphics::Gdi::InvalidateRect(address as HWND, std::ptr::null(), 0);
        });
        std::thread::spawn(move || app.publish(AppEvent::Action(UiAction::ToggleWindow)))
            .join()
            .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_millis(500);
        while paints.load(Ordering::Relaxed) == 0 && std::time::Instant::now() < deadline {
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&mut message, window, 0, 0, PM_REMOVE) } != 0 {
                unsafe {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            std::thread::yield_now();
        }
        assert!(
            paints.load(Ordering::Relaxed) > 0,
            "隐藏窗口必须收到显式重绘以读取应用事件"
        );
        assert_eq!(
            unsafe { IsWindowVisible(window) },
            0,
            "后台通知不能自行显示窗口"
        );
        assert!(matches!(
            events.try_recv(),
            Ok(AppEvent::Action(UiAction::ToggleWindow))
        ));
    }
}
