#![allow(dead_code)]
// 隔离的合成与输入检查。背景和前景均由本进程创建，不读取用户窗口或剪贴板。
#[path = "../src/error.rs"]
mod error;
#[path = "../src/glass.rs"]
mod glass;
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{Dwm::DwmFlush, Gdi::*},
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::WindowsAndMessaging::*,
};
static BACKGROUND: AtomicU32 = AtomicU32::new(0x00e06020);
unsafe extern "system" fn background_proc(
    hwnd: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    if message == WM_PAINT {
        let mut paint = PAINTSTRUCT::default();
        let dc = unsafe { BeginPaint(hwnd, &mut paint) };
        let brush = unsafe { CreateSolidBrush(BACKGROUND.load(Ordering::Relaxed)) };
        let mut rect = RECT::default();
        unsafe {
            GetClientRect(hwnd, &mut rect);
            FillRect(dc, &rect, brush);
            DeleteObject(brush);
            EndPaint(hwnd, &paint);
        }
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe extern "system" fn find(hwnd: HWND, out: LPARAM) -> i32 {
    let mut title = [0u16; 128];
    let n = unsafe { GetWindowTextW(hwnd, title.as_mut_ptr(), 128) };
    if String::from_utf16_lossy(&title[..n.max(0) as usize]) == "Cliply 毛玻璃隔离检查" {
        unsafe {
            *(out as *mut HWND) = hwnd;
        }
        0
    } else {
        1
    }
}
fn capture(window: HWND, path: &std::path::Path) -> Vec<u8> {
    unsafe {
        let mut rect = RECT::default();
        assert_ne!(GetClientRect(window, &mut rect), 0);
        let mut origin = POINT { x: 0, y: 0 };
        assert_ne!(ClientToScreen(window, &mut origin), 0);
        let (width, height) = (rect.right, rect.bottom);
        let screen = GetDC(std::ptr::null_mut());
        let memory = CreateCompatibleDC(screen);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(
            screen,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        assert!(!bitmap.is_null());
        let old = SelectObject(memory, bitmap);
        assert_ne!(
            BitBlt(
                memory,
                0,
                0,
                width,
                height,
                screen,
                origin.x,
                origin.y,
                SRCCOPY | CAPTUREBLT
            ),
            0
        );
        let bgra = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize);
        let (bgra, _) = bgra.as_chunks::<4>();
        let rgba: Vec<u8> = bgra.iter().flat_map(|p| [p[2], p[1], p[0], 255]).collect();
        SelectObject(memory, old);
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(std::ptr::null_mut(), screen);
        image::save_buffer(
            path,
            &rgba,
            width as u32,
            height as u32,
            image::ColorType::Rgba8,
        )
        .unwrap();
        rgba
    }
}
struct Probe {
    started: bool,
    frames: u8,
    background: isize,
    clicked: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
    passed: Arc<AtomicBool>,
    click_rect: Arc<Mutex<cpui::Rect>>,
    output: std::path::PathBuf,
    check_click: bool,
}
impl cpui::App for Probe {
    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        self.frames += 1;
        if self.frames == 3 {
            let mut handle: HWND = std::ptr::null_mut();
            unsafe {
                EnumThreadWindows(
                    GetCurrentThreadId(),
                    Some(find),
                    &mut handle as *mut HWND as LPARAM,
                );
                ShowWindow(self.background as HWND, SW_SHOWNOACTIVATE);
                SetWindowPos(
                    self.background as HWND,
                    handle,
                    100,
                    100,
                    600,
                    420,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE,
                );
                ShowWindow(handle, SW_SHOW);
            }
        }
        ui.column().p(18).gap(12).children(|ui| {
            ui.text("毛玻璃与输入验证").text_size(20).font_semibold();
            ui.text("背景由同一测试进程绘制。");
            let button = ui.button("检查点击穿透").primary().response();
            *self.click_rect.lock().unwrap() = button.rect();
            if button.clicked() {
                self.clicked.store(true, Ordering::Release);
            }
            ui.row().gap(12).children(|ui| {
                ui.column()
                    .size(40, 40)
                    .bg(cpui::Color::hex(0x000000))
                    .children(|_| {});
                ui.text("不透明黑色标记");
            });
        });
        if self.frames < 4 {
            ui.request_repaint();
        }
        if self.finished.load(Ordering::Acquire) {
            ui.quit();
            return;
        }
        if self.started {
            return;
        }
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
        glass::frameless(handle).unwrap();
        glass::apply(handle, false).unwrap();
        unsafe {
            SetWindowPos(handle, HWND_TOPMOST, 160, 150, 440, 300, SWP_NOACTIVATE);
        }
        let (address, bg) = (handle as isize, self.background);
        let clicked = self.clicked.clone();
        let finished = self.finished.clone();
        let passed = self.passed.clone();
        let click_rect = self.click_rect.clone();
        let output = self.output.clone();
        let check_click = self.check_click;
        let wake = ui.waker();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(700));
            unsafe {
                UpdateWindow(bg as HWND);
                DwmFlush();
            }
            assert_ne!(
                unsafe { IsWindowVisible(bg as HWND) },
                0,
                "测试背景必须可见"
            );
            assert_eq!(
                unsafe { GetWindowLongPtrW(address as HWND, GWL_STYLE) } as u32 & WS_CAPTION,
                0,
                "winit 显示后不得恢复系统标题栏"
            );
            let first = capture(address as HWND, &output.join("glass-blue.png"));
            BACKGROUND.store(0x003040e0, Ordering::Relaxed);
            unsafe {
                InvalidateRect(bg as HWND, std::ptr::null(), 0);
                UpdateWindow(bg as HWND);
            }
            std::thread::sleep(Duration::from_millis(500));
            unsafe {
                DwmFlush();
            }
            let second = capture(address as HWND, &output.join("glass-red.png"));
            let (first_pixels, _) = first.as_chunks::<4>();
            let (second_pixels, _) = second.as_chunks::<4>();
            let delta: u64 = first_pixels
                .iter()
                .zip(second_pixels)
                .map(|(a, b)| {
                    a[..3]
                        .iter()
                        .zip(&b[..3])
                        .map(|(a, b)| a.abs_diff(*b) as u64)
                        .sum::<u64>()
                })
                .sum();
            let changed = first_pixels
                .iter()
                .zip(second_pixels)
                .filter(|(a, b)| a[..3].iter().zip(&b[..3]).any(|(a, b)| a.abs_diff(*b) > 8))
                .count();
            let black = second_pixels
                .iter()
                .filter(|p| p[0] < 8 && p[1] < 8 && p[2] < 8)
                .count();
            let rect = *click_rect.lock().unwrap();
            let scale = unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForWindow(address as HWND) }
                as f32
                / 96.0;
            let mut point = POINT {
                x: ((rect.x + rect.w / 2.0) * scale) as i32,
                y: ((rect.y + rect.h / 2.0) * scale) as i32,
            };
            unsafe {
                ClientToScreen(address as HWND, &mut point);
            }
            let hit = unsafe { WindowFromPoint(point) };
            let mut pid = 0;
            unsafe {
                GetWindowThreadProcessId(hit, &mut pid);
            }
            assert_eq!(pid, std::process::id(), "点击位置必须属于测试窗口");
            let is_parent = hit == address as HWND;
            let screen_location = ((point.y as u32) << 16) | ((point.x as u32) & 0xffff);
            let client_hit =
                unsafe { SendMessageW(hit, WM_NCHITTEST, 0, screen_location as isize) }
                    == HTCLIENT as isize;
            let mut client = point;
            unsafe {
                ScreenToClient(hit, &mut client);
            }
            let location = ((client.y as u32) << 16) | ((client.x as u32) & 0xffff);
            if check_click {
                let mut original_cursor = POINT { x: 0, y: 0 };
                let cursor_read = unsafe { GetCursorPos(&mut original_cursor) } != 0;
                let cursor_moved = cursor_read && unsafe { SetCursorPos(point.x, point.y) } != 0;
                unsafe {
                    PostMessageW(hit, WM_MOUSEMOVE, 0, location as isize);
                }
                std::thread::sleep(Duration::from_millis(120));
                unsafe {
                    // 合成输入前重新同步指针；位置相同的 WM_MOUSEMOVE 会被 winit 忽略，
                    // 而先前的系统 MouseLeave 可能已清空 CPUI 中的指针位置。
                    PostMessageW(hit, WM_MOUSEMOVE, 0, (location - 1) as isize);
                    PostMessageW(hit, WM_MOUSEMOVE, 0, location as isize);
                    PostMessageW(hit, WM_LBUTTONDOWN, 1, location as isize);
                }
                std::thread::sleep(Duration::from_millis(120));
                unsafe {
                    PostMessageW(hit, WM_MOUSEMOVE, 1, (location - 1) as isize);
                    PostMessageW(hit, WM_MOUSEMOVE, 1, location as isize);
                    PostMessageW(hit, WM_LBUTTONUP, 0, location as isize);
                }
                std::thread::sleep(Duration::from_millis(350));
                if cursor_moved {
                    let mut current_cursor = POINT { x: 0, y: 0 };
                    unsafe {
                        if GetCursorPos(&mut current_cursor) != 0
                            && current_cursor.x == point.x
                            && current_cursor.y == point.y
                        {
                            SetCursorPos(original_cursor.x, original_cursor.y);
                        }
                    }
                }
            }
            println!("背景变化总差={delta}, 变化像素={changed}, 不透明黑像素={black}, 命中父窗口={is_parent}, 客户区命中={client_hit}, 点击检查={check_click}, 点击收到={}",clicked.load(Ordering::Acquire));
            let ok = changed > 1000
                && black > 300
                && is_parent
                && client_hit
                && (!check_click || clicked.load(Ordering::Acquire));
            if !ok {
                eprintln!("FAIL: 背景透射/不透明绘制/点击检查未全部通过");
            }
            passed.store(ok, Ordering::Release);
            finished.store(true, Ordering::Release);
            wake.wake();
        });
    }
}
fn main() {
    let output = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .expect("需要截图输出目录");
    std::fs::create_dir_all(&output).unwrap();
    let class = wide("CliplyGlassProbeBackground");
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let definition = WNDCLASSW {
        lpfnWndProc: Some(background_proc),
        hInstance: instance,
        lpszClassName: class.as_ptr(),
        ..Default::default()
    };
    assert_ne!(unsafe { RegisterClassW(&definition) }, 0);
    let background = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            100,
            100,
            600,
            420,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    assert!(!background.is_null());
    unsafe {
        SetWindowPos(
            background,
            HWND_TOPMOST,
            100,
            100,
            600,
            420,
            SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
    }
    let finished = Arc::new(AtomicBool::new(false));
    let passed = Arc::new(AtomicBool::new(false));
    let watchdog = finished.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(8));
        if !watchdog.load(Ordering::Acquire) {
            std::process::exit(2);
        }
    });
    let theme = cpui::Theme {
        background: cpui::Color::hex(0xfafafa).alpha(0.34),
        surface: cpui::Color::hex(0xffffff).alpha(0.62),
        ..cpui::Theme::light()
    };
    let result = cpui::run(
        cpui::Options::new("Cliply 毛玻璃隔离检查")
            .size(440, 300)
            .transparent(true)
            .theme(theme),
        Probe {
            started: false,
            frames: 0,
            background: background as isize,
            clicked: Arc::new(AtomicBool::new(false)),
            finished,
            passed: passed.clone(),
            click_rect: Arc::new(Mutex::new(cpui::Rect::new(0.0, 0.0, 0.0, 0.0))),
            output,
            check_click: std::env::args().any(|arg| arg == "--check-click"),
        },
    );
    unsafe {
        DestroyWindow(background);
        UnregisterClassW(class.as_ptr(), instance);
    }
    result.unwrap();
    assert!(passed.load(Ordering::Acquire), "毛玻璃实窗检查失败");
}
