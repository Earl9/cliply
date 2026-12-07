//! 仅 ui-preview 开发特性启用；使用合成记录，不启动监听、托盘、更新或数据库服务。
use super::*;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{Dwm::DwmFlush, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};

static BACKDROP: AtomicU32 = AtomicU32::new(0x00e9e3df);

unsafe extern "system" fn background_proc(
    hwnd: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    if message == WM_PAINT {
        let mut paint = PAINTSTRUCT::default();
        let dc = unsafe { BeginPaint(hwnd, &mut paint) };
        let brush = unsafe { CreateSolidBrush(BACKDROP.load(Ordering::Relaxed)) };
        unsafe {
            FillRect(dc, &paint.rcPaint, brush);
            DeleteObject(brush);
            EndPaint(hwnd, &paint);
        }
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}

fn capture(window: HWND, output: &std::path::Path) {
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
        GdiFlush();
        let pixels = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize);
        let (pixels, _) = pixels.as_chunks::<4>();
        let rgba: Vec<u8> = pixels
            .iter()
            .flat_map(|p| [p[2], p[1], p[0], 255])
            .collect();
        SelectObject(memory, old);
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(std::ptr::null_mut(), screen);
        let image = image::RgbaImage::from_raw(width as u32, height as u32, rgba).unwrap();
        image.save(output).unwrap();
        let review = image::DynamicImage::ImageRgba8(image)
            .thumbnail(1040, 760)
            .to_rgb8();
        review.save(output.with_extension("jpg")).unwrap();
        println!("已截图 {} · {}×{}", output.display(), width, height);
    }
}

struct Preview {
    state: CliplyApp,
    frames: usize,
    size: (i32, i32),
    background: isize,
    output: std::path::PathBuf,
    finished: Arc<AtomicBool>,
    stage: String,
    cycle_step: u8,
    cycle_passed: Arc<AtomicBool>,
}

impl App for Preview {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.frames += 1;
        if self.state.window.is_none() {
            self.state.window = Some(
                NativeWindow::attach(self.state.host.clone(), self.state.app.clone(), false)
                    .unwrap(),
            );
            // 预览不采用失焦自动隐藏，确保截图不受用户操作其他应用影响。
            self.state.host.quick.store(false, Ordering::Release);
            let handle = self.state.host.window.load(Ordering::Acquire) as HWND;
            let scale = unsafe { GetDpiForWindow(handle) } as f32 / 96.0;
            unsafe {
                SetWindowPos(
                    handle,
                    HWND_TOPMOST,
                    24,
                    24,
                    (self.size.0 as f32 * scale) as i32,
                    (self.size.1 as f32 * scale) as i32,
                    SWP_NOACTIVATE,
                );
            }
            if self.state.settings_open {
                ui.open_dialog("settings");
            }
            if self.stage.contains("image-viewer") {
                self.state.images.viewer_requested = true;
                ui.open_dialog("image-viewer");
            }
        }
        if self.frames == 3 {
            let handle = self.state.host.window.load(Ordering::Acquire) as HWND;
            unsafe {
                ShowWindow(self.background as HWND, SW_SHOWNOACTIVATE);
                SetWindowPos(
                    self.background as HWND,
                    handle,
                    0,
                    0,
                    1900,
                    1100,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE,
                );
                UpdateWindow(self.background as HWND);
            }
            let finished = self.finished.clone();
            let output = self.output.clone();
            let address = handle as isize;
            let waker = ui.waker();
            let cycle = self.stage == "quick-cycle";
            let image_viewer = self.stage.contains("image-viewer");
            self.state.preview_scroll_settings = self.stage.ends_with("-scrolled");
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(if image_viewer {
                    2400
                } else if cycle {
                    1800
                } else {
                    750
                }));
                unsafe {
                    DwmFlush();
                }
                if !cycle {
                    capture(address as HWND, &output);
                }
                finished.store(true, Ordering::Release);
                waker.wake();
            });
        }
        if self.stage == "quick-cycle" {
            self.state.focus_search = false;
        }
        self.state.render(ui);
        if self.stage == "quick-cycle" && self.frames >= 4 {
            let handle = self.state.host.window.load(Ordering::Acquire) as HWND;
            let mut bounds = RECT::default();
            unsafe {
                GetClientRect(handle, &mut bounds);
            }
            let scale = unsafe { GetDpiForWindow(handle) } as f32 / 96.0;
            if self.cycle_step == 2 && self.state.mode == WindowPresentation::Quick {
                assert!(
                    bounds.right as f32 / scale <= 520.0,
                    "切回小窗必须同步缩小 HWND"
                );
                self.cycle_passed.store(true, Ordering::Release);
                self.cycle_step = 3;
                println!("PASS: 原生标题栏按钮经键盘消息完成小窗 → 大窗 → 小窗，窗口尺寸同步恢复");
            }
            if self.cycle_step == 0
                || (self.cycle_step == 1 && self.state.mode == WindowPresentation::Manager)
            {
                if self.cycle_step == 1 {
                    assert!(
                        bounds.right as f32 / scale >= 860.0,
                        "切换大窗必须同步扩大 HWND"
                    );
                }
                ui.focus(&self.state.mode_response.unwrap());
                self.cycle_step += 1;
                let address = handle as isize;
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(180));
                    // 消息仅发给本进程预览 HWND，不注入系统键盘、不改变用户焦点。
                    unsafe {
                        PostMessageW(address as HWND, WM_NCACTIVATE, 1, -1);
                        PostMessageW(address as HWND, WM_SETFOCUS, 0, 0);
                        PostMessageW(address as HWND, WM_KEYDOWN, 0x20, (0x39 << 16) | 1);
                    }
                    std::thread::sleep(Duration::from_millis(80));
                    unsafe {
                        PostMessageW(
                            address as HWND,
                            WM_KEYUP,
                            0x20,
                            ((0xc039_u32 << 16) | 1) as isize,
                        );
                    }
                });
            }
        }
        if self.frames < 8 {
            ui.request_repaint();
        }
        if self.finished.load(Ordering::Acquire) {
            ui.quit();
        }
    }
}

pub fn run() -> Result<(), String> {
    // 仅替换本预览进程的合成背景，不修改用户壁纸或其他应用。
    BACKDROP.store(
        match std::env::var("CLIPLY_PREVIEW_BACKDROP").as_deref() {
            Ok("dark") => 0x00100c08,
            Ok("light") => 0x00ffffff,
            Ok("blue") => 0x00ed6325,
            _ => 0x00e9e3df,
        },
        Ordering::Relaxed,
    );
    let stage = std::env::args().nth(1).unwrap_or_else(|| "quick".into());
    if stage.starts_with("startup-") {
        return super::startup_probe::run(&stage);
    }
    let output = std::env::args_os()
        .nth(2)
        .map(std::path::PathBuf::from)
        .ok_or("缺少输出目录")?;
    std::fs::create_dir_all(&output).map_err(|error| error.to_string())?;
    let mode = if stage.starts_with("quick") {
        WindowPresentation::Quick
    } else {
        WindowPresentation::Manager
    };
    let mut state = if stage.starts_with("manager-image") {
        let (width, height) = if stage.contains("portrait") {
            (400, 800)
        } else if stage.contains("small") {
            (80, 40)
        } else {
            (800, 400)
        };
        preview_data::image_state(width, height)
    } else {
        preview_data::state(mode)
    };
    if stage.contains("image-viewer") && stage.ends_with("-zoom") {
        state.images.zoom = 2.0;
    }
    state.list_running = true;
    state.loading = false;
    if stage == "quick-cycle" {
        state.selected = None;
        state.detail = None;
    }
    state.settings_open = stage.starts_with("settings");
    state.settings_tab = if stage.contains("appearance") {
        SettingsTab::Appearance
    } else if stage.contains("history") {
        SettingsTab::History
    } else if stage.contains("shortcuts") {
        SettingsTab::Shortcuts
    } else if stage.contains("sync") {
        SettingsTab::Sync
    } else if stage.contains("about") {
        SettingsTab::About
    } else {
        SettingsTab::General
    };
    if stage.contains("dark") {
        state.settings.theme = "dark".into();
        state.draft.theme = "dark".into();
    }
    if stage.contains("empty") {
        state.items.clear();
        state.selected = None;
        state.detail = None;
    }
    let size = if mode == WindowPresentation::Quick {
        if stage.contains("small") {
            (340, 400)
        } else {
            (380, 520)
        }
    } else if stage.contains("small") {
        (860, 560)
    } else {
        (1040, 680)
    };
    let class: Vec<u16> = "Cliply.LayoutPreview.Background"
        .encode_utf16()
        .chain([0])
        .collect();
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
            0,
            0,
            1900,
            1100,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    assert!(!background.is_null());
    let finished = Arc::new(AtomicBool::new(false));
    let cycle_passed = Arc::new(AtomicBool::new(false));
    let require_cycle = stage == "quick-cycle";
    let watchdog = finished.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(8));
        if !watchdog.load(Ordering::Acquire) {
            std::process::exit(2);
        }
    });
    let options = state
        .options()
        .size(size.0 as u32, size.1 as u32)
        .icon(state.brand_icon.clone());
    let result = cpui::run(
        options,
        Preview {
            state,
            frames: 0,
            size,
            background: background as isize,
            output: output.join(format!("{stage}.png")),
            finished,
            stage,
            cycle_step: 0,
            cycle_passed: cycle_passed.clone(),
        },
    )
    .map_err(|error| error.to_string());
    unsafe {
        DestroyWindow(background);
        UnregisterClassW(class.as_ptr(), instance);
    }
    result?;
    if require_cycle && !cycle_passed.load(Ordering::Acquire) {
        return Err("原生模式切换检查未通过".into());
    }
    Ok(())
}
