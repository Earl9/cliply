//! 首帧显示前定位安装器，使用实际窗口尺寸和显示器工作区的物理坐标。

#[cfg(windows)]
use windows::{
    core::BOOL,
    Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT},
        Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST},
        System::Threading::GetCurrentThreadId,
        UI::WindowsAndMessaging::{
            EnumThreadWindows, GetCursorPos, GetWindowRect, GetWindowTextW, SetWindowPos,
            SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
        },
    },
};

pub const TITLE: &str = "Cliply 安装程序";

#[cfg(windows)]
unsafe extern "system" fn find_installer(window: HWND, parameter: LPARAM) -> BOOL {
    let mut title = [0_u16; 128];
    let length = unsafe { GetWindowTextW(window, &mut title) };
    if String::from_utf16_lossy(&title[..length.max(0) as usize]) == TITLE {
        unsafe {
            *(parameter.0 as *mut HWND) = window;
        }
        return false.into();
    }
    true.into()
}

#[cfg(windows)]
fn centered_origin(work: RECT, width: i32, height: i32) -> (i32, i32) {
    (
        work.left + ((work.right - work.left - width) / 2).max(0),
        work.top + ((work.bottom - work.top - height) / 2).max(0),
    )
}

#[cfg(windows)]
fn center_on_work_area(window: HWND, work: RECT) -> Result<(), String> {
    unsafe {
        // 先进入目标显示器，让 Windows 处理 DPI 切换，再读取含边框的真实尺寸。
        SetWindowPos(
            window,
            None,
            work.left,
            work.top,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .map_err(|error| error.to_string())?;
        let mut rect = RECT::default();
        GetWindowRect(window, &mut rect).map_err(|error| error.to_string())?;
        let (x, y) = centered_origin(work, rect.right - rect.left, rect.bottom - rect.top);
        SetWindowPos(
            window,
            None,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub fn center_initial_window() -> Result<(), String> {
    #[cfg(windows)]
    unsafe {
        let mut window = HWND::default();
        let _ = EnumThreadWindows(
            GetCurrentThreadId(),
            Some(find_installer),
            LPARAM(&mut window as *mut HWND as isize),
        );
        if window.0.is_null() {
            return Err("未找到安装程序窗口".into());
        }
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor).map_err(|error| error.to_string())?;
        let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return Err(format!(
                "读取显示器工作区失败：{}",
                std::io::Error::last_os_error()
            ));
        }
        center_on_work_area(window, info.rcWork)?;
    }
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows::{
        core::w,
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, IsWindowVisible, WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW,
        },
    };

    #[test]
    fn centers_in_work_area_with_taskbar_negative_origins_and_scaled_sizes() {
        let work = RECT {
            left: -2560,
            top: 40,
            right: 0,
            bottom: 1400,
        };
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let (width, height) = ((780.0 * scale) as i32, (600.0 * scale) as i32);
            let (x, y) = centered_origin(work, width, height);
            assert!((x * 2 + width - work.left - work.right).abs() <= 1);
            assert!((y * 2 + height - work.top - work.bottom).abs() <= 1);
        }
        let small = RECT {
            left: 100,
            top: 30,
            right: 700,
            bottom: 500,
        };
        assert_eq!(centered_origin(small, 780, 600), (100, 30));
    }

    #[test]
    fn actual_window_is_centered_before_becoming_visible() {
        unsafe {
            let window = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("STATIC"),
                w!("Cliply 安装程序"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                780,
                600,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            struct Cleanup(HWND);
            impl Drop for Cleanup {
                fn drop(&mut self) {
                    unsafe {
                        DestroyWindow(self.0).unwrap();
                    }
                }
            }
            let _cleanup = Cleanup(window);
            center_initial_window().unwrap();
            assert!(
                !IsWindowVisible(window).as_bool(),
                "定位不应提前显示或抢占前台"
            );
            let mut cursor = POINT::default();
            GetCursorPos(&mut cursor).unwrap();
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            assert!(GetMonitorInfoW(
                MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST),
                &mut info
            )
            .as_bool());
            let mut rect = RECT::default();
            GetWindowRect(window, &mut rect).unwrap();
            assert_eq!(
                (rect.left, rect.top),
                centered_origin(info.rcWork, rect.right - rect.left, rect.bottom - rect.top)
            );
        }
    }
}
