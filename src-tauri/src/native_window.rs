//! CPUI 窗口上的 Windows 行为，保留快速面板的定位和粘贴目标。

use crate::desktop::NativeHost;
use crate::error::CliplyError;
use crate::runtime::{AppContext, AppEvent, DesktopHost, UiAction};
use crate::window_presentation::{
    panel_bounds, WindowPresentation, QUICK_DEFAULT, QUICK_MAX, QUICK_MIN,
};
use crate::window_state::{SavedWindow, WindowState};
use dpi::LogicalSize;
use std::sync::{atomic::Ordering, Arc, Mutex};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, LRESULT, POINT,
        RECT, WPARAM,
    },
    Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    },
    System::Threading::{CreateMutexW, GetCurrentProcessId, GetCurrentThreadId},
    UI::{
        HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

const SUBCLASS_ID: usize = 0x434C4950;
const HIDE_AFTER_DEACTIVATE: u32 = WM_APP + 0x43;

fn os_error() -> CliplyError {
    CliplyError::PlatformUnavailable(std::io::Error::last_os_error().to_string())
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

pub struct InstanceGuard(HANDLE);

fn instance_key(data_dir: &std::path::Path) -> String {
    use sha2::{Digest, Sha256};
    format!(
        "Cliply.CPUI.{:x}",
        Sha256::digest(data_dir.to_string_lossy().to_lowercase().as_bytes())
    )
}

struct InstanceSearch {
    property: Vec<u16>,
    window: HWND,
}

unsafe extern "system" fn find_instance(window: HWND, parameter: LPARAM) -> i32 {
    let search = unsafe { &mut *(parameter as *mut InstanceSearch) };
    if !unsafe { GetPropW(window, search.property.as_ptr()) }.is_null() {
        search.window = window;
        return 0;
    }
    1
}

impl InstanceGuard {
    pub fn acquire(data_dir: &std::path::Path) -> Result<Option<Self>, CliplyError> {
        let key = instance_key(data_dir);
        let handle =
            unsafe { CreateMutexW(std::ptr::null(), 0, wide(&format!("Local\\{key}")).as_ptr()) };
        if handle.is_null() {
            return Err(os_error());
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                CloseHandle(handle);
            }
            // 同一数据目录只唤起自己的实例，等待首次启动建立窗口。
            for _ in 0..50 {
                let mut search = InstanceSearch {
                    property: wide(&key),
                    window: std::ptr::null_mut(),
                };
                unsafe {
                    EnumWindows(
                        Some(find_instance),
                        &mut search as *mut InstanceSearch as LPARAM,
                    );
                }
                if !search.window.is_null() {
                    unsafe {
                        PostMessageW(
                            search.window,
                            RegisterWindowMessageW(wide(&key).as_ptr()),
                            0,
                            0,
                        );
                    }
                    return Ok(None);
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            return Err(CliplyError::PlatformUnavailable(
                "Cliply 已在运行，但窗口尚未就绪，请稍后重试。".into(),
            ));
        }
        Ok(Some(Self(handle)))
    }
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

struct WindowData {
    host: Arc<NativeHost>,
    app: AppContext,
    show_message: u32,
    property: Vec<u16>,
    suppress_initial_show: Arc<std::sync::atomic::AtomicBool>,
    memory: Arc<Mutex<WindowMemory>>,
}

#[derive(Default)]
struct WindowMemory {
    saved: WindowState,
    ready: bool,
    sizing: bool,
    dirty: bool,
}

pub struct NativeWindow {
    host: Arc<NativeHost>,
    app: AppContext,
    memory: Arc<Mutex<WindowMemory>>,
    restore_maximized: bool,
    configured: bool,
    glass_dark: Option<bool>,
    glass_available: bool,
    suppress_initial_show: Arc<std::sync::atomic::AtomicBool>,
}

impl NativeWindow {
    pub fn attach(
        host: Arc<NativeHost>,
        app: AppContext,
        start_minimized: bool,
    ) -> Result<Self, CliplyError> {
        let mut handle: HWND = std::ptr::null_mut();
        unsafe {
            EnumThreadWindows(
                GetCurrentThreadId(),
                Some(find_window),
                &mut handle as *mut HWND as isize,
            );
        }
        if handle.is_null() {
            return Err(CliplyError::PlatformUnavailable(
                "无法找到 Cliply 原生窗口".into(),
            ));
        }
        crate::glass::frameless(handle)?;
        let saved = match WindowState::load(app.data_dir()) {
            Ok(saved) => saved,
            Err(error) => {
                crate::logger::error(&app, "window_state_load_failed", error);
                WindowState::default()
            }
        };
        let memory = Arc::new(Mutex::new(WindowMemory {
            saved,
            ..Default::default()
        }));
        let property = wide(&instance_key(app.data_dir()));
        if unsafe { SetPropW(handle, property.as_ptr(), 1usize as HANDLE) } == 0 {
            return Err(os_error());
        }
        let suppress_initial_show = Arc::new(std::sync::atomic::AtomicBool::new(start_minimized));
        let data = Box::new(WindowData {
            host: host.clone(),
            app: app.clone(),
            show_message: unsafe { RegisterWindowMessageW(property.as_ptr()) },
            property,
            suppress_initial_show: suppress_initial_show.clone(),
            memory: memory.clone(),
        });
        let data_ptr = Box::into_raw(data);
        if unsafe { SetWindowSubclass(handle, Some(window_proc), SUBCLASS_ID, data_ptr as usize) }
            == 0
        {
            unsafe {
                RemovePropW(handle, (*data_ptr).property.as_ptr());
                drop(Box::from_raw(data_ptr));
            }
            return Err(os_error());
        }
        host.window.store(handle as isize, Ordering::Release);
        Ok(Self {
            host,
            app,
            memory,
            restore_maximized: false,
            configured: false,
            glass_dark: None,
            glass_available: false,
            suppress_initial_show,
        })
    }

    fn handle(&self) -> HWND {
        self.host.window.load(Ordering::Acquire) as HWND
    }

    pub fn minimize(&self) {
        unsafe {
            ShowWindow(self.handle(), SW_MINIMIZE);
        }
    }

    pub fn toggle_maximize(&self) {
        unsafe {
            ShowWindow(
                self.handle(),
                if IsZoomed(self.handle()) != 0 {
                    SW_RESTORE
                } else {
                    SW_MAXIMIZE
                },
            );
        }
    }

    pub fn update_glass(&mut self, dark: bool) -> Result<bool, CliplyError> {
        if self.glass_dark == Some(dark) {
            return Ok(self.glass_available);
        }
        self.glass_dark = Some(dark);
        match crate::glass::apply(self.handle(), dark) {
            Ok(()) => {
                self.glass_available = true;
                Ok(true)
            }
            Err(error) => {
                self.glass_available = false;
                Err(error)
            }
        }
    }

    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.handle()) != 0 }
    }

    pub fn prepare_hidden(&mut self, mode: WindowPresentation) -> Result<(), CliplyError> {
        self.configure(mode)
    }

    pub fn show(&mut self, mode: WindowPresentation) -> Result<(), CliplyError> {
        let handle = self.handle();
        let result = self.configure(mode);
        self.host.changing.store(true, Ordering::Release);
        if result.is_ok() {
            // 只有用户主动打开才结束隐藏启动；框架可能连续提交多次显示请求。
            self.suppress_initial_show.store(false, Ordering::Release);
            unsafe {
                ShowWindow(
                    handle,
                    if mode == WindowPresentation::Manager && self.restore_maximized {
                        SW_SHOWMAXIMIZED
                    } else if IsIconic(handle) != 0 {
                        SW_RESTORE
                    } else {
                        SW_SHOW
                    },
                );
                SetForegroundWindow(handle);
            }
        }
        self.host.changing.store(false, Ordering::Release);
        self.restore_maximized = false;
        result
    }

    fn configure(&mut self, mode: WindowPresentation) -> Result<(), CliplyError> {
        capture_window(self.handle(), &self.host, &self.app, &self.memory);
        let changing = self.host.changing.swap(true, Ordering::AcqRel);
        let result = self.configure_inner(mode);
        self.host.changing.store(changing, Ordering::Release);
        if result.is_ok() {
            self.memory
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .ready = true;
        }
        result
    }

    fn configure_inner(&mut self, mode: WindowPresentation) -> Result<(), CliplyError> {
        let handle = self.handle();
        let previous = self.host.presentation();
        let scale = f64::from(unsafe { GetDpiForWindow(handle) }.max(96)) / 96.0;
        let saved = self
            .memory
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .saved
            .clone();
        self.host
            .quick
            .store(mode == WindowPresentation::Quick, Ordering::Release);
        if mode == WindowPresentation::Manager && self.configured && previous == mode {
            // 隐藏启动时不能先显示最大化窗口，第一次唤醒再恢复。
            self.restore_maximized =
                !self.visible() && saved.manager.as_ref().is_some_and(|state| state.maximized);
            return Ok(());
        }
        unsafe {
            if IsZoomed(handle) != 0 {
                ShowWindow(handle, SW_RESTORE);
            }
        }
        let mut cursor = POINT::default();
        if unsafe { GetCursorPos(&mut cursor) } == 0 {
            return Err(os_error());
        }
        let preferred = if mode == WindowPresentation::Manager {
            saved
                .manager
                .as_ref()
                .map(|state| POINT {
                    x: state.x,
                    y: state.y,
                })
                .unwrap_or(cursor)
        } else {
            cursor
        };
        let monitor = unsafe { MonitorFromPoint(preferred, MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
            return Err(os_error());
        }
        let work = info.rcWork;
        let mut monitor_dpi_x = 96;
        let mut monitor_dpi_y = 96;
        let scale = if unsafe {
            GetDpiForMonitor(
                monitor,
                MDT_EFFECTIVE_DPI,
                &mut monitor_dpi_x,
                &mut monitor_dpi_y,
            )
        } == 0
        {
            f64::from(monitor_dpi_x.max(96)) / 96.0
        } else {
            scale
        };
        let pinned = self.host.pinned.load(Ordering::Acquire);
        let top = if mode == WindowPresentation::Quick || pinned {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        if mode == WindowPresentation::Quick {
            let (position, size) = panel_bounds(
                (work.left, work.top),
                (
                    (work.right - work.left) as u32,
                    (work.bottom - work.top) as u32,
                ),
                (f64::from(cursor.x), f64::from(cursor.y)),
                scale,
                saved
                    .quick
                    .as_ref()
                    .map(|state| LogicalSize::new(state.width, state.height))
                    .unwrap_or(QUICK_DEFAULT),
            );
            if unsafe {
                SetWindowPos(
                    handle,
                    top,
                    position.x,
                    position.y,
                    size.width as i32,
                    size.height as i32,
                    SWP_NOACTIVATE,
                )
            } == 0
            {
                return Err(os_error());
            }
        } else {
            let (x, y, width, height) = manager_bounds(saved.manager.as_ref(), &work, scale);
            self.restore_maximized = saved.manager.as_ref().is_some_and(|state| state.maximized);
            if unsafe { SetWindowPos(handle, top, x, y, width, height, SWP_NOACTIVATE) } == 0 {
                return Err(os_error());
            }
        }
        self.configured = true;
        Ok(())
    }

    pub fn set_pinned(&self, pinned: bool) -> Result<(), CliplyError> {
        self.host.pinned.store(pinned, Ordering::Release);
        let top = if pinned || self.host.presentation() == WindowPresentation::Quick {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        if unsafe {
            SetWindowPos(
                self.handle(),
                top,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        } == 0
        {
            return Err(os_error());
        }
        Ok(())
    }
}

/// 保存逻辑尺寸，恢复时按目标显示器 DPI 转换，并限制在当前工作区内。
fn manager_bounds(saved: Option<&SavedWindow>, work: &RECT, scale: f64) -> (i32, i32, i32, i32) {
    let available_width = (work.right - work.left).max(1);
    let available_height = (work.bottom - work.top).max(1);
    let width = ((saved.map_or(1040.0, |state| state.width).max(860.0) * scale).round() as i32)
        .clamp(1, available_width);
    let height = ((saved.map_or(680.0, |state| state.height).max(560.0) * scale).round() as i32)
        .clamp(1, available_height);
    let x = saved
        .map_or(work.left + (available_width - width) / 2, |state| state.x)
        .clamp(work.left, work.right - width);
    let y = saved
        .map_or(work.top + (available_height - height) / 2, |state| state.y)
        .clamp(work.top, work.bottom - height);
    (x, y, width, height)
}

fn capture_window(handle: HWND, host: &NativeHost, app: &AppContext, memory: &Mutex<WindowMemory>) {
    if host.changing.load(Ordering::Acquire)
        || unsafe { IsIconic(handle) != 0 || IsWindowVisible(handle) == 0 }
    {
        return;
    }
    {
        let state = memory.lock().unwrap_or_else(|error| error.into_inner());
        if !state.ready || state.sizing {
            return;
        }
    }
    let result = (|| -> Result<(), CliplyError> {
        let maximized = unsafe { IsZoomed(handle) != 0 };
        let mut rect = RECT::default();
        if maximized {
            let mut placement = WINDOWPLACEMENT {
                length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            if unsafe { GetWindowPlacement(handle, &mut placement) } == 0 {
                return Err(os_error());
            }
            rect = placement.rcNormalPosition;
            // WINDOWPLACEMENT 使用工作区坐标，保存前转为物理屏幕坐标。
            let monitor = unsafe { MonitorFromWindow(handle, MONITOR_DEFAULTTONEAREST) };
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
                return Err(os_error());
            }
            let dx = info.rcWork.left - info.rcMonitor.left;
            let dy = info.rcWork.top - info.rcMonitor.top;
            rect.left += dx;
            rect.right += dx;
            rect.top += dy;
            rect.bottom += dy;
        } else if unsafe { GetWindowRect(handle, &mut rect) } == 0 {
            return Err(os_error());
        }
        if rect.right <= rect.left || rect.bottom <= rect.top {
            return Ok(());
        }
        let scale = f64::from(unsafe { GetDpiForWindow(handle) }.max(96)) / 96.0;
        let current = SavedWindow {
            width: f64::from(rect.right - rect.left) / scale,
            height: f64::from(rect.bottom - rect.top) / scale,
            x: rect.left,
            y: rect.top,
            maximized: maximized && host.presentation() == WindowPresentation::Manager,
        };
        let mut state = memory.lock().unwrap_or_else(|error| error.into_inner());
        let entry = if host.presentation() == WindowPresentation::Quick {
            &mut state.saved.quick
        } else {
            &mut state.saved.manager
        };
        if entry.as_ref() != Some(&current) {
            *entry = Some(current);
            state.dirty = true;
        }
        if state.dirty {
            state.saved.save(app.data_dir())?;
            state.dirty = false;
        }
        Ok(())
    })();
    if let Err(error) = result {
        crate::logger::error(app, "window_state_save_failed", error);
    }
}

unsafe extern "system" fn find_window(handle: HWND, data: LPARAM) -> i32 {
    let mut title = [0_u16; 128];
    let length = unsafe { GetWindowTextW(handle, title.as_mut_ptr(), title.len() as i32) };
    if String::from_utf16_lossy(&title[..length.max(0) as usize]) == "Cliply" {
        unsafe {
            *(data as *mut HWND) = handle;
        }
        return 0;
    }
    1
}

fn hide_after_deactivate(handle: HWND, host: &NativeHost, foreground: HWND) {
    if !host.quick.load(Ordering::Acquire) || host.changing.load(Ordering::Acquire) {
        return;
    }
    let mut process = 0;
    unsafe {
        GetWindowThreadProcessId(foreground, &mut process);
    }
    // 排队期间若用户重新激活 Cliply，就取消隐藏；无前台窗口也视为失焦。
    if foreground.is_null() || process != unsafe { GetCurrentProcessId() } {
        unsafe {
            ShowWindow(handle, SW_HIDE);
        }
    }
}

unsafe extern "system" fn window_proc(
    handle: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    let state = unsafe { &*(data as *const WindowData) };
    if message == state.show_message {
        crate::platform::remember_paste_target(Some(handle as isize));
        if unsafe { IsIconic(handle) != 0 } {
            unsafe {
                ShowWindow(handle, SW_RESTORE);
            }
        }
        state.app.publish(AppEvent::Action(UiAction::ShowDefault));
        return 0;
    }
    match message {
        WM_ENTERSIZEMOVE => {
            state
                .memory
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .sizing = true;
        }
        WM_EXITSIZEMOVE => {
            state
                .memory
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .sizing = false;
            capture_window(handle, &state.host, &state.app, &state.memory);
        }
        WM_SIZE => {
            let result = unsafe { DefSubclassProc(handle, message, wparam, lparam) };
            // 最大化、还原、系统贴靠在尺寸稳定后及时落盘，更新强制结束进程也不丢失。
            if wparam != SIZE_MINIMIZED as usize {
                capture_window(handle, &state.host, &state.app, &state.memory);
            }
            return result;
        }
        WM_SHOWWINDOW if wparam == 0 => {
            capture_window(handle, &state.host, &state.app, &state.memory);
        }
        WM_CLOSE | WM_DESTROY => {
            capture_window(handle, &state.host, &state.app, &state.memory);
        }
        WM_WINDOWPOSCHANGING if state.suppress_initial_show.load(Ordering::Acquire) => {
            let position = unsafe { &mut *(lparam as *mut WINDOWPOS) };
            if position.flags & SWP_SHOWWINDOW != 0 {
                position.flags =
                    (position.flags & !SWP_SHOWWINDOW) | SWP_HIDEWINDOW | SWP_NOACTIVATE;
            }
        }
        WM_STYLECHANGING
            if wparam as i32 == GWL_STYLE
                && state.suppress_initial_show.load(Ordering::Acquire) =>
        {
            // winit 显示后会回写缓存样式；只拦截 SWP_SHOWWINDOW 仍会被 WS_VISIBLE 重新显示。
            let style = unsafe { &mut *(lparam as *mut STYLESTRUCT) };
            style.styleNew &= !WS_VISIBLE;
        }
        WM_ACTIVATE
            if (wparam & 0xffff) == WA_INACTIVE as usize
                && state.host.quick.load(Ordering::Acquire)
                && !state.host.changing.load(Ordering::Acquire) =>
        {
            let next = lparam as HWND;
            let mut process = 0;
            unsafe {
                GetWindowThreadProcessId(next, &mut process);
            }
            // 跨线程激活时可能没有下一个窗口句柄，仍需在切换完成后检查前台。
            if next.is_null() || process != unsafe { GetCurrentProcessId() } {
                // 激活尚未完成，立即隐藏会重入 Windows 的前台切换并改变目标层级。
                if unsafe { PostMessageW(handle, HIDE_AFTER_DEACTIVATE, 0, 0) } == 0 {
                    crate::logger::error(&state.app, "deactivate_hide_queue_failed", os_error());
                }
            }
        }
        HIDE_AFTER_DEACTIVATE => {
            hide_after_deactivate(handle, &state.host, unsafe { GetForegroundWindow() });
            return 0;
        }
        WM_GETMINMAXINFO => {
            let result = unsafe { DefSubclassProc(handle, message, wparam, lparam) };
            let limits = unsafe { &mut *(lparam as *mut MINMAXINFO) };
            let scale = f64::from(unsafe { GetDpiForWindow(handle) }.max(96)) / 96.0;
            let quick = state.host.quick.load(Ordering::Acquire);
            let min = if quick {
                QUICK_MIN
            } else {
                LogicalSize::new(860.0, 560.0)
            };
            limits.ptMinTrackSize = POINT {
                x: (min.width * scale) as i32,
                y: (min.height * scale) as i32,
            };
            if quick {
                limits.ptMaxTrackSize = POINT {
                    x: (QUICK_MAX.width * scale) as i32,
                    y: (QUICK_MAX.height * scale) as i32,
                };
            }
            return result;
        }
        WM_NCDESTROY => {
            state.host.window.store(0, Ordering::Release);
            unsafe {
                RemovePropW(handle, state.property.as_ptr());
                RemoveWindowSubclass(handle, Some(window_proc), SUBCLASS_ID);
                drop(Box::from_raw(data as *mut WindowData));
            }
        }
        _ => {}
    }
    unsafe { DefSubclassProc(handle, message, wparam, lparam) }
}

#[cfg(test)]
#[path = "native_window_tests.rs"]
mod tests;
