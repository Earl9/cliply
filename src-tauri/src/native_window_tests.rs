use super::*;

#[test]
fn manager_geometry_adapts_to_dpi_and_disconnected_displays() {
    let saved = SavedWindow {
        width: 960.0,
        height: 600.0,
        x: -2400,
        y: 40,
        maximized: false,
    };
    let work = RECT {
        left: -2560,
        top: 0,
        right: 0,
        bottom: 1440,
    };
    for scale in [1.0, 1.5, 2.0] {
        let (x, y, width, height) = manager_bounds(Some(&saved), &work, scale);
        assert_eq!(width, (960.0 * scale) as i32);
        assert_eq!(height, (600.0 * scale) as i32);
        assert!(x >= work.left && x + width <= work.right);
        assert!(y >= work.top && y + height <= work.bottom);
    }
    let small = RECT {
        left: 0,
        top: 0,
        right: 800,
        bottom: 500,
    };
    assert_eq!(manager_bounds(Some(&saved), &small, 1.5), (0, 0, 800, 500));
}

struct TestWindow(HWND);

#[test]
fn minimized_start_stays_hidden_until_an_explicit_open() {
    let path = std::env::temp_dir().join(format!("cliply-start-hidden-{}", uuid::Uuid::new_v4()));
    let window = TestWindow::new();
    let host = Arc::new(NativeHost::default());
    let (app, _events) = AppContext::new(path.clone(), host.clone());
    let mut native = NativeWindow::attach(host, app, true).unwrap();
    native.prepare_hidden(WindowPresentation::Quick).unwrap();
    for attempt in 1..=3 {
        unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
        assert!(!native.visible(), "第 {attempt} 次框架显示请求也应保持隐藏");
        unsafe {
            let style = GetWindowLongPtrW(window.0, GWL_STYLE) as u32;
            SetWindowLongPtrW(window.0, GWL_STYLE, (style | WS_VISIBLE) as isize);
        }
        assert!(!native.visible(), "框架回写 WS_VISIBLE 也不能提前显示");
    }
    native.show(WindowPresentation::Quick).unwrap();
    assert!(native.visible(), "用户主动打开后必须正常显示");
    assert!(!path.exists(), "未修改窗口尺寸，不应写入数据");
}

#[test]
fn deactivation_defers_hide_and_mode_change_cancels_queued_hide() {
    // 跨线程切换或点击桌面时，WM_ACTIVATE 可以不提供下一个窗口。
    for next in [unsafe { GetDesktopWindow() }, std::ptr::null_mut()] {
        let path =
            std::env::temp_dir().join(format!("cliply-deactivate-test-{}", uuid::Uuid::new_v4()));
        let window = TestWindow::new();
        let native = window.attach(&path);
        unsafe {
            ShowWindow(window.0, SW_SHOWNOACTIVATE);
            SendMessageW(window.0, WM_ACTIVATE, WA_INACTIVE as usize, next as isize);
        }
        assert_ne!(
            unsafe { IsWindowVisible(window.0) },
            0,
            "不得在激活回调中立即隐藏"
        );
        let mut message = MSG::default();
        assert_ne!(
            unsafe {
                PeekMessageW(
                    &mut message,
                    window.0,
                    HIDE_AFTER_DEACTIVATE,
                    HIDE_AFTER_DEACTIVATE,
                    PM_REMOVE,
                )
            },
            0
        );
        // 若用户在延迟消息处理前切换为管理窗口，旧隐藏请求必须作废。
        native.host.quick.store(false, Ordering::Release);
        unsafe {
            DispatchMessageW(&message);
        }
        assert_ne!(unsafe { IsWindowVisible(window.0) }, 0);
        assert!(!path.exists(), "未配置窗口，不应写入用户数据");
    }
}

#[test]
fn deactivation_hides_only_when_foreground_leaves_app() {
    let path =
        std::env::temp_dir().join(format!("cliply-reactivate-test-{}", uuid::Uuid::new_v4()));
    let window = TestWindow::new();
    let native = window.attach(&path);
    let internal = TestWindow::new();
    // 使用确定的前台快照，避免 Windows 前台锁或用户操作干扰测试。
    for (quick, changing, foreground, visible) in [
        (true, false, window.0, true),
        (true, false, internal.0, true),
        (true, false, unsafe { GetDesktopWindow() }, false),
        (true, false, std::ptr::null_mut(), false),
        (false, false, std::ptr::null_mut(), true),
        (true, true, std::ptr::null_mut(), true),
    ] {
        native.host.quick.store(quick, Ordering::Release);
        native.host.changing.store(changing, Ordering::Release);
        unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
        hide_after_deactivate(window.0, &native.host, foreground);
        assert_eq!(
            native.visible(),
            visible,
            "延迟隐藏应遵循当前模式和前台窗口"
        );
    }
    assert!(!path.exists(), "失焦检查不应写入用户数据");
}

#[test]
fn deactivation_keeps_internal_windows_and_mode_transitions_visible() {
    let path =
        std::env::temp_dir().join(format!("cliply-deactivate-guard-{}", uuid::Uuid::new_v4()));
    let window = TestWindow::new();
    let native = window.attach(&path);
    unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };

    for (quick, changing, next) in [
        (true, false, window.0),
        (false, false, std::ptr::null_mut()),
        (true, true, std::ptr::null_mut()),
    ] {
        native.host.quick.store(quick, Ordering::Release);
        native.host.changing.store(changing, Ordering::Release);
        unsafe { SendMessageW(window.0, WM_ACTIVATE, WA_INACTIVE as usize, next as isize) };
        let mut message = MSG::default();
        assert_eq!(
            unsafe {
                PeekMessageW(
                    &mut message,
                    window.0,
                    HIDE_AFTER_DEACTIVATE,
                    HIDE_AFTER_DEACTIVATE,
                    PM_REMOVE,
                )
            },
            0,
            "应用内部切换、管理模式和窗口调整期间不能排队隐藏"
        );
        assert!(native.visible());
    }
    assert!(!path.exists(), "失焦检查不应写入用户数据");
}

impl TestWindow {
    fn new() -> Self {
        // 只创建本测试线程的临时窗口，不连接用户数据库或已运行的 Cliply。
        let handle = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                wide("STATIC").as_ptr(),
                wide("Cliply").as_ptr(),
                WS_POPUP | WS_THICKFRAME,
                32,
                32,
                400,
                560,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!handle.is_null());
        Self(handle)
    }

    fn attach(&self, path: &std::path::Path) -> NativeWindow {
        let host = Arc::new(NativeHost::default());
        let (app, _events) = AppContext::new(path.to_path_buf(), host.clone());
        NativeWindow::attach(host, app, false).unwrap()
    }

    fn resize(&self, width: f64, height: f64) {
        let scale = f64::from(unsafe { GetDpiForWindow(self.0) }.max(96)) / 96.0;
        assert_ne!(
            unsafe {
                SetWindowPos(
                    self.0,
                    std::ptr::null_mut(),
                    0,
                    0,
                    (width * scale).round() as i32,
                    (height * scale).round() as i32,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
            },
            0
        );
    }

    fn assert_size(&self, width: f64, height: f64) {
        let mut rect = RECT::default();
        assert_ne!(unsafe { GetWindowRect(self.0, &mut rect) }, 0);
        let scale = f64::from(unsafe { GetDpiForWindow(self.0) }.max(96)) / 96.0;
        assert!((f64::from(rect.right - rect.left) / scale - width).abs() < 1.1);
        assert!((f64::from(rect.bottom - rect.top) / scale - height).abs() < 1.1);
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        assert_ne!(unsafe { DestroyWindow(self.0) }, 0);
    }
}

#[test]
fn native_resize_persists_before_exit_and_restores_each_mode_after_restart() {
    let path = std::env::temp_dir().join(format!(
        "cliply-window-native-test-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir(&path).unwrap();
    {
        let window = TestWindow::new();
        let mut native = window.attach(&path);
        native.prepare_hidden(WindowPresentation::Quick).unwrap();
        unsafe {
            ShowWindow(window.0, SW_SHOWNOACTIVATE);
        }
        unsafe {
            SendMessageW(window.0, WM_ENTERSIZEMOVE, 0, 0);
        }
        window.resize(420.0, 580.0);
        assert!(
            WindowState::load(&path).unwrap().quick.is_none(),
            "拖动期间不连续写盘"
        );
        unsafe {
            SendMessageW(window.0, WM_EXITSIZEMOVE, 0, 0);
        }
        let quick = WindowState::load(&path).unwrap().quick.unwrap();
        assert!((quick.width - 420.0).abs() < 1.1 && (quick.height - 580.0).abs() < 1.1);
        native.configure(WindowPresentation::Manager).unwrap();
        window.resize(920.0, 600.0);
        let normal = WindowState::load(&path).unwrap();
        assert!((normal.manager.as_ref().unwrap().width - 920.0).abs() < 1.1);
        native.toggle_maximize();
        let maximized = WindowState::load(&path).unwrap();
        assert!(maximized.manager.as_ref().unwrap().maximized);
        assert!((maximized.manager.as_ref().unwrap().width - 920.0).abs() < 1.1);
        native.minimize();
        assert_eq!(
            WindowState::load(&path).unwrap(),
            maximized,
            "最小化不覆盖正常尺寸或最大化状态"
        );
    }
    {
        let window = TestWindow::new();
        let mut native = window.attach(&path);
        native.prepare_hidden(WindowPresentation::Quick).unwrap();
        window.assert_size(420.0, 580.0);
        assert!(WindowState::load(&path).unwrap().manager.unwrap().maximized);
        native.prepare_hidden(WindowPresentation::Manager).unwrap();
        window.assert_size(920.0, 600.0);
        assert!(native.restore_maximized);
        assert_eq!(
            unsafe { IsWindowVisible(window.0) },
            0,
            "隐藏启动不能意外显示窗口"
        );
        native.show(WindowPresentation::Manager).unwrap();
        assert_ne!(unsafe { IsZoomed(window.0) }, 0);
        native.toggle_maximize();
        window.assert_size(920.0, 600.0);
        assert!(!WindowState::load(&path).unwrap().manager.unwrap().maximized);
        native.configure(WindowPresentation::Quick).unwrap();
        window.assert_size(420.0, 580.0);
        native.configure(WindowPresentation::Manager).unwrap();
        window.assert_size(920.0, 600.0);
    }
    assert_eq!(path.parent(), Some(std::env::temp_dir().as_path()));
    assert!(path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("cliply-window-native-test-"));
    std::fs::remove_dir_all(path).unwrap();
}
