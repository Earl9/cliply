//! Cliply 的 Acrylic 父窗口承载透明内容子窗口；帧缓冲与增量绘制使用上游 Layered。
#![allow(unsafe_code)]

use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{BLACKNESS, DCX_CACHE, GetDCEx, PatBlt, ReleaseDC},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

pub(super) struct Surface {
    parent: HWND,
    pub(super) window: HWND,
}

impl Surface {
    pub(super) fn new(parent: HWND, width: u32, height: u32) -> Result<Self, String> {
        let class: Vec<u16> = "Cliply.CPUI.AlphaSurface"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        // SAFETY: 类名在调用期间有效，子窗口仅由创建它的 UI 线程使用。
        unsafe {
            let instance = GetModuleHandleW(null());
            let definition = WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            if RegisterClassW(&definition) == 0 {
                let error = std::io::Error::last_os_error();
                if error.raw_os_error() != Some(1410) {
                    return Err(format!("注册透明子窗口失败：{error}"));
                }
            }
            let window = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
                class.as_ptr(),
                class.as_ptr(),
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                width as i32,
                height as i32,
                parent,
                null_mut(),
                instance,
                null(),
            );
            if window.is_null() {
                return Err(format!(
                    "创建透明子窗口失败：{}",
                    std::io::Error::last_os_error()
                ));
            }
            let surface = Self { parent, window };
            surface.resize(width, height)?;
            Ok(surface)
        }
    }

    pub(super) fn resize(&self, width: u32, height: u32) -> Result<(), String> {
        // SAFETY: 父子窗口都属于当前 UI 线程；DC 在使用完后释放。
        unsafe {
            if SetWindowPos(
                self.window,
                null_mut(),
                0,
                0,
                width as i32,
                height as i32,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            ) == 0
            {
                return Err(format!(
                    "调整透明子窗口失败：{}",
                    std::io::Error::last_os_error()
                ));
            }
            let dc = GetDCEx(self.parent, null_mut(), DCX_CACHE);
            if dc.is_null() {
                return Err(format!(
                    "获取毛玻璃窗口画布失败：{}",
                    std::io::Error::last_os_error()
                ));
            }
            // 清空父窗口客户区的 Alpha，让系统 Acrylic 透出；文字仅由子窗口绘制。
            let cleared = PatBlt(dc, 0, 0, width as i32, height as i32, BLACKNESS);
            let error = std::io::Error::last_os_error();
            ReleaseDC(self.parent, dc);
            if cleared == 0 {
                return Err(format!("清空毛玻璃窗口画布失败：{error}"));
            }
        }
        Ok(())
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: 仅销毁本模块创建的子窗口；父窗口关闭时它可能已被系统释放。
        unsafe {
            if IsWindow(self.window) != 0 && DestroyWindow(self.window) == 0 {
                eprintln!("销毁透明子窗口失败：{}", std::io::Error::last_os_error());
            }
        }
    }
}
