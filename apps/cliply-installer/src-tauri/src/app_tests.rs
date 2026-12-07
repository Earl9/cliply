use super::*;
use cpui::{accesskit::Role, Context, Key, Offscreen, Theme};

fn fixture() -> InstallerApp {
    InstallerApp {
        mode: InstallerMode {
            is_uninstall: false,
            is_update: false,
            install_dir: None,
            source_version: None,
            target_version: None,
            preserve_user_data: true,
            launch_after_install: false,
            parent_pid: None,
        },
        detection: InstallDetection {
            is_update: false,
            install_dir: r"C:\Program Files\Cliply".into(),
            existing_install_dir: None,
            default_install_dir: r"C:\Program Files\Cliply".into(),
        },
        install_dir: r"C:\Program Files\Cliply".into(),
        brand_icon: cpui::Bitmap::from_png(include_bytes!("../icons/128x128.png")).unwrap(),
        desktop_shortcut: true,
        start_on_login: true,
        launch_after_install: false,
        remove_user_data: false,
        phase: Phase::Setup,
        progress: InstallProgress {
            progress: 0,
            step: String::new(),
        },
        error: None,
        outcome: None,
        events: None,
        worker: None,
        auto_start: false,
        window_positioned: true,
    }
}

fn scenario(name: &str) -> InstallerApp {
    let mut app = fixture();
    match name {
        "update" => {
            app.mode.is_update = true;
            app.mode.source_version = Some("0.4.1-beta.13".into());
            app.phase = Phase::Working;
            app.progress = InstallProgress {
                progress: 65,
                step: "正在更新程序文件，保留用户数据".into(),
            };
        }
        "uninstall" => app.mode.is_uninstall = true,
        "complete" => {
            app.phase = Phase::Complete;
            app.outcome = Some(Outcome::Installed(InstallOutcome {
                install_dir: app.install_dir.clone(),
                is_update: false,
            }));
        }
        "uninstall-complete" => {
            app.mode.is_uninstall = true;
            app.phase = Phase::Complete;
            app.outcome = Some(Outcome::Uninstalled(UninstallOutcome {
                install_dir: app.install_dir.clone(),
                user_data_removed: false,
            }));
        }
        "error" | "error-compact" => {
            app.phase = Phase::Failed;
            app.error = Some(if name.ends_with("compact") {
                "程序文件被占用，未能替换文件。请退出正在运行的 Cliply，检查安装目录权限后重试。\n"
                    .repeat(8)
            } else {
                "程序文件被占用，请关闭 Cliply 后重试。".into()
            });
        }
        _ => {}
    }
    if name.ends_with("compact") {
        app.install_dir = format!(
            r"C:\Program Files\{}\Cliply",
            "中文安装目录与空格 ".repeat(10)
        );
    }
    app
}

fn settle(context: &mut Context, target: &mut Offscreen, app: &mut InstallerApp) {
    let now = context.input.time.unwrap_or_else(std::time::Instant::now);
    for frame in 1..=20 {
        context.input.time = Some(now + std::time::Duration::from_millis(frame * 32));
        context.frame(target, app);
    }
    assert!(app.worker.is_none(), "界面验证不得启动安装或卸载任务");
    assert!(!app.auto_start);
}

fn bounds(context: &Context, label: &str, role: Role) -> cpui::accesskit::Rect {
    context
        .accessibility()
        .nodes
        .into_iter()
        .find(|(_, node)| node.label() == Some(label) && node.role() == role)
        .and_then(|(_, node)| node.bounds())
        .unwrap_or_else(|| panic!("找不到控件：{label}"))
}

fn assert_visible(context: &Context, label: &str, width: f64, height: f64) {
    let rect = bounds(context, label, Role::Button);
    assert!(
        rect.x0 >= 0.0
            && rect.y0 >= 0.0
            && rect.x1 <= width
            && rect.y1 <= height
            && rect.x1 > rect.x0
            && rect.y1 > rect.y0,
        "控件必须在窗口内完整显示：{label}，{rect:?}"
    );
}

fn click(
    context: &mut Context,
    target: &mut Offscreen,
    app: &mut InstallerApp,
    label: &str,
    role: Role,
) {
    let rect = bounds(context, label, role);
    context.input.pointer = Some((
        ((rect.x0 + rect.x1) / 2.0) as f32,
        ((rect.y0 + rect.y1) / 2.0) as f32,
    ));
    context.input.pressed = true;
    context.input.down = true;
    context.frame(target, app);
    context.input.down = false;
    context.input.released = true;
    context.frame(target, app);
    assert!(app.worker.is_none());
}

fn snapshot(name: &str, target: &Offscreen) {
    let Some(directory) = std::env::var_os("CLIPLY_PREVIEW_DIR") else {
        return;
    };
    // PPM 由主代理转换压缩后检查，所有场景使用内存状态，不读取安装配置。
    let image = target.snapshot();
    let mut bytes = format!("P6\n{} {}\n255\n", image.width, image.height).into_bytes();
    bytes.extend(image.pixels.iter().flat_map(|pixel| {
        [
            ((pixel >> 16) & 255) as u8,
            ((pixel >> 8) & 255) as u8,
            (pixel & 255) as u8,
        ]
    }));
    let directory = std::path::PathBuf::from(directory);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join(format!("installer-{name}.ppm")), bytes).unwrap();
}

#[test]
fn installer_pages_keep_actions_visible_and_render_without_side_effects() {
    for name in [
        "install",
        "update",
        "uninstall",
        "complete",
        "uninstall-complete",
        "error",
        "compact",
        "error-compact",
        "dark",
    ] {
        let mut app = scenario(name);
        let (width, height) = if name.ends_with("compact") {
            (620.0, 540.0)
        } else {
            (780.0, 600.0)
        };
        let mut target = Offscreen::new(width, height, 1.0).unwrap();
        let theme = if name == "dark" {
            Theme::dark()
                .with_accent(cpui::Color::hex(0x5083f2))
                .with_font_size(13)
                .with_radius(8)
        } else {
            installer_theme()
        };
        let mut context = Context::new(theme);
        settle(&mut context, &mut target, &mut app);
        for label in ["安装日志", "版本发布页"] {
            assert_visible(&context, label, f64::from(width), f64::from(height));
        }
        let action = match name {
            "update" => None,
            "uninstall" => Some("卸载 Cliply"),
            "complete" | "uninstall-complete" => Some("完成"),
            "error" | "error-compact" => Some("重试"),
            _ => Some("安装 Cliply"),
        };
        if let Some(action) = action {
            assert_visible(&context, action, f64::from(width), f64::from(height));
        }
        snapshot(name, &target);
        if name == "error-compact" {
            context.input.pointer = Some((400.0, 260.0));
            context.frame(&mut target, &mut app);
            context.input.scroll = 10_000.0;
            settle(&mut context, &mut target, &mut app);
            assert_visible(&context, "重试", f64::from(width), f64::from(height));
            assert_visible(&context, "取消", f64::from(width), f64::from(height));
            snapshot("error-compact-scrolled", &target);
        }
    }
}

#[test]
fn installation_options_change_only_in_memory() {
    let mut app = fixture();
    let mut context = Context::new(installer_theme());
    let mut target = Offscreen::new(780.0, 600.0, 1.0).unwrap();
    settle(&mut context, &mut target, &mut app);
    click(
        &mut context,
        &mut target,
        &mut app,
        "创建桌面快捷方式",
        Role::CheckBox,
    );
    click(
        &mut context,
        &mut target,
        &mut app,
        "开机启动 Cliply",
        Role::CheckBox,
    );
    assert!(!app.desktop_shortcut);
    assert!(!app.start_on_login);
    assert!(app.events.is_none() && app.outcome.is_none());
    app.phase = Phase::Complete;
    app.outcome = Some(Outcome::Installed(InstallOutcome {
        install_dir: app.install_dir.clone(),
        is_update: false,
    }));
    settle(&mut context, &mut target, &mut app);
    click(
        &mut context,
        &mut target,
        &mut app,
        "启动 Cliply",
        Role::CheckBox,
    );
    assert!(app.launch_after_install && app.worker.is_none());
}

#[test]
fn uninstall_requires_confirmation_and_escape_cancels() {
    for remove_user_data in [false, true] {
        let mut app = scenario("uninstall");
        app.remove_user_data = remove_user_data;
        let mut context = Context::new(installer_theme());
        let mut target = Offscreen::new(620.0, 540.0, 1.0).unwrap();
        settle(&mut context, &mut target, &mut app);
        click(
            &mut context,
            &mut target,
            &mut app,
            "卸载 Cliply",
            Role::Button,
        );
        settle(&mut context, &mut target, &mut app);
        let title = if remove_user_data {
            "确认卸载 Cliply 并永久删除用户数据？"
        } else {
            "确认卸载 Cliply？"
        };
        assert!(context
            .accessibility()
            .nodes
            .iter()
            .any(|(_, node)| node.label() == Some(title)));
        assert!(app.phase == Phase::Setup && app.worker.is_none());
        context.input.push_key(Key::Escape);
        settle(&mut context, &mut target, &mut app);
        assert!(context
            .accessibility()
            .nodes
            .iter()
            .all(|(_, node)| node.label() != Some(title)));
        assert_eq!(app.remove_user_data, remove_user_data);
        assert!(app.events.is_none() && app.outcome.is_none());
    }
}

#[test]
fn working_installer_cannot_close() {
    let mut app = fixture();
    app.phase = Phase::Working;
    assert!(!app.close_requested(Window::MAIN));
    app.phase = Phase::Failed;
    assert!(app.close_requested(Window::MAIN));
    assert!(!app.auto_start);
}
