//! Windows 桌面毛玻璃。内容通过 CPUI Alpha 子窗口呈现，文字保持不透明。
use crate::error::CliplyError;
use std::ffi::c_void;
use std::mem::size_of;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::{
        Dwm::*,
        Gdi::{
            CreateRectRgn, DeleteObject, GetMonitorInfoW, MonitorFromWindow, MONITORINFO,
            MONITOR_DEFAULTTONEAREST,
        },
    },
    System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
    UI::{
        Controls::MARGINS,
        HiDpi::GetDpiForWindow,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

#[repr(C)]
struct AccentPolicy {
    state: i32,
    flags: u32,
    color: u32,
    animation: u32,
}
#[repr(C)]
struct CompositionData {
    attribute: i32,
    data: *const c_void,
    size: usize,
}

pub fn apply(window: HWND, dark: bool) -> Result<(), CliplyError> {
    let dark_value: i32 = i32::from(dark);
    let margins = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    // 使用系统合成而非整体窗口降透明度，避免文字和图标一起变淡。
    unsafe {
        let mut composition = 0;
        if DwmIsCompositionEnabled(&mut composition) < 0 || composition == 0 {
            return Err(CliplyError::PlatformUnavailable(
                "Windows 桌面合成不可用，使用实色界面".into(),
            ));
        }
        // CPUI 上游未设置 winit 的 transparent 属性，补齐其 Windows 透明客户区设置。
        let region = CreateRectRgn(0, 0, -1, -1);
        if region.is_null() {
            return Err(CliplyError::PlatformUnavailable(format!(
                "创建透明区域失败：{}",
                std::io::Error::last_os_error()
            )));
        }
        let blur = DWM_BLURBEHIND {
            dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION,
            fEnable: 1,
            hRgnBlur: region,
            fTransitionOnMaximized: 0,
        };
        let result = DwmEnableBlurBehindWindow(window, &blur);
        DeleteObject(region);
        if result < 0 {
            return Err(CliplyError::PlatformUnavailable(format!(
                "启用透明客户区失败：{result:#x}"
            )));
        }
        let result = DwmExtendFrameIntoClientArea(window, &margins);
        if result < 0 {
            return Err(CliplyError::PlatformUnavailable(format!(
                "扩展毛玻璃区域失败：{result:#x}"
            )));
        }
        DwmSetWindowAttribute(
            window,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&dark_value as *const i32).cast(),
            size_of::<i32>() as u32,
        );
        // 自绘标题栏不应再叠加 DWM 的图标和标题按钮。
        let frame_policy = DWMNCRP_DISABLED;
        DwmSetWindowAttribute(
            window,
            DWMWA_NCRENDERING_POLICY as u32,
            (&frame_policy as *const i32).cast(),
            size_of::<i32>() as u32,
        );
        // Accent Acrylic 在失焦时仍保留材质，适合快速面板和透明内容子窗口。
        {
            let module: Vec<u16> = "user32.dll".encode_utf16().chain(Some(0)).collect();
            let library = GetModuleHandleW(module.as_ptr());
            let address = GetProcAddress(library, c"SetWindowCompositionAttribute".as_ptr().cast());
            let Some(address) = address else {
                return Err(CliplyError::PlatformUnavailable(
                    "当前 Windows 不支持 Acrylic，使用实色界面".into(),
                ));
            };
            let set: unsafe extern "system" fn(HWND, *const CompositionData) -> i32 =
                std::mem::transmute(address);
            let accent = AccentPolicy {
                state: 4,
                flags: 0,
                color: if dark { 0x01000000 } else { 0x01ffffff },
                animation: 0,
            };
            let data = CompositionData {
                attribute: 19,
                data: (&accent as *const AccentPolicy).cast(),
                size: size_of::<AccentPolicy>(),
            };
            if set(window, &data) == 0 {
                return Err(CliplyError::PlatformUnavailable(format!(
                    "启用 Acrylic 失败：{}",
                    std::io::Error::last_os_error()
                )));
            }
        }
        let round = 2_i32;
        DwmSetWindowAttribute(
            window,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&round as *const i32).cast(),
            size_of::<i32>() as u32,
        );
    }
    Ok(())
}

const FRAME_SUBCLASS: usize = 0x434c474c;

pub fn frameless(window: HWND) -> Result<(), CliplyError> {
    unsafe {
        if SetWindowSubclass(window, Some(frame_proc), FRAME_SUBCLASS, 0) == 0 {
            return Err(CliplyError::PlatformUnavailable(format!(
                "设置无边框窗口失败：{}",
                std::io::Error::last_os_error()
            )));
        }
        let style = GetWindowLongPtrW(window, GWL_STYLE) as u32;
        SetWindowLongPtrW(window, GWL_STYLE, (style & !WS_CAPTION) as isize);
        SetWindowPos(
            window,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    Ok(())
}

unsafe extern "system" fn frame_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match message {
        WM_NCPAINT => return 0,
        // 继续交给 winit 更新激活/焦点状态，仅禁止 DefWindowProc 重画非客户区。
        WM_NCACTIVATE => return unsafe { DefSubclassProc(window, message, wparam, -1) },
        // winit 更新置顶、可调整大小等状态时会重新写入缓存的样式。
        WM_STYLECHANGING if wparam as i32 == GWL_STYLE => {
            let style = unsafe { &mut *(lparam as *mut STYLESTRUCT) };
            style.styleNew &= !WS_CAPTION;
        }
        WM_NCCALCSIZE if wparam != 0 => return 0,
        WM_NCHITTEST if unsafe { IsZoomed(window) } == 0 => {
            let mut rect = RECT::default();
            if unsafe { GetWindowRect(window, &mut rect) } != 0 {
                let x = lparam as i16 as i32;
                let y = (lparam >> 16) as i16 as i32;
                let border = (8 * unsafe { GetDpiForWindow(window) }.max(96) / 96) as i32;
                let horizontal = if x < rect.left + border {
                    -1
                } else if x >= rect.right - border {
                    1
                } else {
                    0
                };
                let vertical = if y < rect.top + border {
                    -1
                } else if y >= rect.bottom - border {
                    1
                } else {
                    0
                };
                let edge = match (horizontal, vertical) {
                    (-1, -1) => HTTOPLEFT,
                    (1, -1) => HTTOPRIGHT,
                    (-1, 1) => HTBOTTOMLEFT,
                    (1, 1) => HTBOTTOMRIGHT,
                    (-1, 0) => HTLEFT,
                    (1, 0) => HTRIGHT,
                    (0, -1) => HTTOP,
                    (0, 1) => HTBOTTOM,
                    _ => HTCLIENT,
                };
                return edge as LRESULT;
            }
        }
        WM_GETMINMAXINFO => {
            let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
            let mut monitor = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if unsafe {
                GetMonitorInfoW(
                    MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST),
                    &mut monitor,
                )
            } != 0
            {
                let limits = unsafe { &mut *(lparam as *mut MINMAXINFO) };
                limits.ptMaxPosition.x = monitor.rcWork.left - monitor.rcMonitor.left;
                limits.ptMaxPosition.y = monitor.rcWork.top - monitor.rcMonitor.top;
                limits.ptMaxSize.x = monitor.rcWork.right - monitor.rcWork.left;
                limits.ptMaxSize.y = monitor.rcWork.bottom - monitor.rcWork.top;
            }
            return result;
        }
        WM_NCDESTROY => unsafe {
            RemoveWindowSubclass(window, Some(frame_proc), FRAME_SUBCLASS);
        },
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}
