use crate::error::CliplyError;
use crate::platform::{paste_target_error, ForegroundAppInfo, PasteTarget};
use std::sync::Mutex;
use std::time::Duration;
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, SetForegroundWindow, ShowWindowAsync, SW_RESTORE,
};

static LAST_PASTE_TARGET: Mutex<Option<PasteTarget>> = Mutex::new(None);

pub fn current_foreground_app() -> Option<ForegroundAppInfo> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() {
        return None;
    }

    let mut process_id = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut process_id);
    }

    let app_name = process_name(process_id).unwrap_or_else(|| "Windows 剪贴板".to_string());
    let window_title = window_title(hwnd);

    Some(ForegroundAppInfo {
        app_name,
        window_title,
    })
}

pub fn remember_paste_target(excluded_window: Option<isize>) {
    let hwnd = unsafe { GetForegroundWindow() };
    let current = window_identity(hwnd);
    let mut saved = LAST_PASTE_TARGET
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    update_paste_target(&mut saved, current, excluded_window, std::process::id());
}

fn update_paste_target(
    saved: &mut Option<PasteTarget>,
    current: Option<PasteTarget>,
    excluded_window: Option<isize>,
    own_process: u32,
) {
    // 应用内部切换模式时保留目标；外部窗口失效时清空，不能沿用更早的目标。
    if current.is_some_and(|target| {
        target.process == own_process || Some(target.window) == excluded_window
    }) {
        return;
    }
    *saved = current;
}

pub fn paste_target() -> Option<PasteTarget> {
    *LAST_PASTE_TARGET
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

pub fn restore_paste_target(target: PasteTarget) -> Result<(), CliplyError> {
    ensure_valid(target)?;
    let hwnd = target.window as windows_sys::Win32::Foundation::HWND;
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindowAsync(hwnd, SW_RESTORE);
        }
    }
    // SetForegroundWindow 可能仅发起跨线程激活，必须等待实际前台窗口匹配。
    if confirm_foreground(
        || ensure_foreground(target).is_ok(),
        || unsafe {
            SetForegroundWindow(hwnd);
        },
        || std::thread::sleep(Duration::from_millis(10)),
    ) {
        Ok(())
    } else {
        Err(paste_target_error())
    }
}

fn window_identity(hwnd: windows_sys::Win32::Foundation::HWND) -> Option<PasteTarget> {
    if hwnd.is_null() {
        return None;
    }

    let mut process_id = 0u32;
    unsafe {
        if IsWindow(hwnd) == 0 || IsWindowVisible(hwnd) == 0 {
            return None;
        }
        let thread = GetWindowThreadProcessId(hwnd, &mut process_id);
        (process_id != 0 && thread != 0).then_some(PasteTarget {
            window: hwnd as isize,
            process: process_id,
            thread,
        })
    }
}

fn ensure_valid(target: PasteTarget) -> Result<(), CliplyError> {
    if target.process != std::process::id() && window_identity(target.window as _) == Some(target) {
        Ok(())
    } else {
        Err(paste_target_error())
    }
}

pub fn ensure_foreground(target: PasteTarget) -> Result<(), CliplyError> {
    ensure_valid(target)?;
    if unsafe { GetForegroundWindow() } as isize == target.window {
        Ok(())
    } else {
        Err(paste_target_error())
    }
}

fn confirm_foreground(
    mut is_foreground: impl FnMut() -> bool,
    activate: impl FnOnce(),
    mut wait: impl FnMut(),
) -> bool {
    if is_foreground() {
        return true;
    }
    activate();
    for _ in 0..30 {
        if is_foreground() {
            return true;
        }
        wait();
    }
    is_foreground()
}

fn window_title(hwnd: windows_sys::Win32::Foundation::HWND) -> Option<String> {
    let mut buffer = [0u16; 512];
    let len = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };

    if len <= 0 {
        return None;
    }

    Some(String::from_utf16_lossy(&buffer[..len as usize]))
}

fn process_name(process_id: u32) -> Option<String> {
    if process_id == 0 {
        return None;
    }

    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id) };
    if handle.is_null() {
        return None;
    }

    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut len) } != 0;

    unsafe {
        CloseHandle(handle);
    }

    if !ok || len == 0 {
        return None;
    }

    let path = String::from_utf16_lossy(&buffer[..len as usize]);
    Some(
        path.rsplit(['\\', '/'])
            .next()
            .unwrap_or(path.as_str())
            .trim_end_matches(".exe")
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn target(window: isize, process: u32) -> PasteTarget {
        PasteTarget {
            window,
            process,
            thread: 12,
        }
    }

    #[test]
    fn hotkey_target_survives_own_window_restore_and_mode_changes() {
        let mut saved = Some(target(10, 100));
        let codex = target(20, 200);
        update_paste_target(&mut saved, Some(codex), None, 300);
        update_paste_target(&mut saved, Some(target(30, 300)), Some(30), 300);
        update_paste_target(&mut saved, Some(target(31, 300)), None, 300);
        assert_eq!(saved, Some(codex));
    }

    #[test]
    fn missing_external_window_clears_stale_target() {
        let mut saved = Some(target(10, 100));
        update_paste_target(&mut saved, None, None, 300);
        assert_eq!(saved, None);
    }

    #[test]
    fn target_snapshot_is_not_replaced_by_another_hotkey() {
        let mut saved = Some(target(10, 100));
        let snapshot = saved.unwrap();
        update_paste_target(&mut saved, Some(target(20, 200)), None, 300);
        assert_eq!(snapshot, target(10, 100));
        assert_eq!(saved, Some(target(20, 200)));
    }

    #[test]
    fn activation_request_alone_does_not_count_as_foreground() {
        let activated = Cell::new(false);
        let waits = Cell::new(0);
        assert!(!confirm_foreground(
            || false,
            || activated.set(true),
            || waits.set(waits.get() + 1),
        ));
        assert!(activated.get());
        assert_eq!(waits.get(), 30);
    }

    #[test]
    fn asynchronous_activation_waits_until_target_is_foreground() {
        let waits = Cell::new(0);
        assert!(confirm_foreground(
            || waits.get() == 3,
            || {},
            || waits.set(waits.get() + 1),
        ));
        assert_eq!(waits.get(), 3);
    }

    #[test]
    fn foreground_target_does_not_change_window_order() {
        assert!(confirm_foreground(
            || true,
            || panic!("已经在前台，不应再次激活"),
            || panic!("已经在前台，不应等待"),
        ));
    }

    #[test]
    fn invalid_window_never_receives_simulated_input() {
        // 生产发送入口必须先校验，不能对当前真实前台窗口发送按键。
        assert!(crate::platform::paste_to_target(target(0, 0)).is_err());
        assert!(restore_paste_target(target(0, 0)).is_err());
    }
}
