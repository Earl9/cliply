use super::preview_data::{item, state};
use super::*;
use crate::models::clipboard_item::ClipboardItemType;
use cpui::{Context, Offscreen, Theme};

struct Preview {
    state: CliplyApp,
    open: bool,
}
impl App for Preview {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if std::mem::take(&mut self.open) {
            ui.open_dialog("settings");
        }
        self.state.drain_messages(ui);
        self.state.render(ui);
    }
}

fn snapshot(name: &str, width: f32, height: f32, state: CliplyApp) {
    let open = state.settings_open;
    let mut preview = Preview { state, open };
    let mut target = Offscreen::new(width, height, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    let now = std::time::Instant::now();
    for frame in 0..20 {
        context.input.time = Some(now + std::time::Duration::from_millis(frame * 32));
        context.frame(&mut target, &mut preview);
    }
    save_snapshot(name, &target);
}

fn save_snapshot(name: &str, target: &Offscreen) {
    let image = target.snapshot();
    assert!(image.pixels.iter().any(|pixel| *pixel != image.pixels[0]));
    if let Some(directory) = std::env::var_os("CLIPLY_PREVIEW_DIR") {
        let directory = std::path::PathBuf::from(directory);
        std::fs::create_dir_all(&directory).unwrap();
        let bytes: Vec<u8> = image
            .pixels
            .iter()
            .flat_map(|pixel| {
                [
                    ((pixel >> 16) & 255) as u8,
                    ((pixel >> 8) & 255) as u8,
                    (pixel & 255) as u8,
                    255,
                ]
            })
            .collect();
        image::save_buffer(
            directory.join(format!("{name}.png")),
            &bytes,
            image.width,
            image.height,
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
}

#[test]
fn saved_minimized_setting_applies_to_startup_options() {
    for mode in [WindowPresentation::Quick, WindowPresentation::Manager] {
        let fixture = state(mode);
        let mut settings = fixture.settings.clone();
        settings.start_minimized = true;
        let (app, events) = AppContext::new(fixture.app.data_dir().into(), fixture.host.clone());
        let startup = CliplyApp::state(app, fixture.host.clone(), events, settings).unwrap();
        assert!(startup.start_minimized);
        assert!(!startup.options().focused, "隐藏启动不应请求前台焦点");
        assert_eq!(startup.mode, mode, "隐藏启动不应改变用户的默认窗口模式");
    }
}

#[test]
fn transparent_window_paints_background_in_empty_areas() {
    for mode in [WindowPresentation::Quick, WindowPresentation::Manager] {
        for appearance in ["light", "dark"] {
            let mut app = state(mode);
            app.settings.theme = appearance.into();
            let mut preview = Preview {
                state: app,
                open: false,
            };
            let (width, height) = if mode == WindowPresentation::Quick {
                (380.0, 520.0)
            } else {
                (860.0, 560.0)
            };
            // 与正式透明窗口一致：CPUI 不自动填充主题背景。
            // 无原生 Acrylic 的离屏环境应回退实色，列表间隙和详情空白也必须有底色。
            let mut target = Offscreen::new_transparent(width, height, 1.0).unwrap();
            let mut context = Context::new(Theme::light());
            for _ in 0..3 {
                context.frame(&mut target, &mut preview);
            }
            assert!(
                target
                    .snapshot()
                    .pixels
                    .iter()
                    .all(|pixel| pixel >> 24 == 255),
                "{mode:?} / {appearance} 的空白区域不能漏出桌面"
            );
        }
    }
}

#[test]
fn native_views_render_with_chinese_content() {
    snapshot("manager", 1040.0, 680.0, state(WindowPresentation::Manager));
    snapshot("quick", 380.0, 520.0, state(WindowPresentation::Quick));
    let mut dark = state(WindowPresentation::Quick);
    dark.settings.theme = "dark".into();
    snapshot("quick-dark", 380.0, 520.0, dark);
    let mut settings = state(WindowPresentation::Manager);
    settings.settings_open = true;
    settings.settings_tab = SettingsTab::Appearance;
    snapshot("settings", 1040.0, 680.0, settings);
    snapshot(
        "manager-small",
        860.0,
        520.0,
        state(WindowPresentation::Manager),
    );
    snapshot(
        "quick-small",
        340.0,
        360.0,
        state(WindowPresentation::Quick),
    );
    for (name, tab) in [
        ("general", SettingsTab::General),
        ("appearance", SettingsTab::Appearance),
        ("history", SettingsTab::History),
        ("shortcuts", SettingsTab::Shortcuts),
        ("sync", SettingsTab::Sync),
        ("about", SettingsTab::About),
    ] {
        let mut settings = state(WindowPresentation::Manager);
        settings.settings_open = true;
        settings.settings_tab = tab;
        snapshot(&format!("settings-{name}-small"), 860.0, 520.0, settings);
    }
    let mut dark = state(WindowPresentation::Manager);
    dark.settings_open = true;
    dark.settings_tab = SettingsTab::Appearance;
    dark.draft.theme = "dark".into();
    snapshot("settings-dark", 1040.0, 680.0, dark);
    let mut compact = state(WindowPresentation::Manager);
    compact.settings_open = true;
    compact.settings_tab = SettingsTab::Sync;
    snapshot("settings-compact", 640.0, 520.0, compact);
}

#[test]
fn search_navigation_selects_without_editing_or_loading_quick_details() {
    let mut preview = Preview {
        state: state(WindowPresentation::Quick),
        open: false,
    };
    let mut target = Offscreen::new(380.0, 520.0, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    context.frame(&mut target, &mut preview);
    context.input.push_key(Key::Down);
    context.frame(&mut target, &mut preview);
    assert_eq!(preview.state.selected.as_deref(), Some("item-1"));
    assert!(preview.state.detail.is_none());
    assert!(!preview.state.busy);
    context.input.push_key(Key::Delete);
    context.frame(&mut target, &mut preview);
    assert!(
        preview.state.delete_id.is_none(),
        "搜索框内 Delete 不删除记录"
    );
}

#[test]
fn ime_escape_preserves_search_and_record_selection() {
    let mut app = state(WindowPresentation::Quick);
    app.query = "已有搜索".into();
    app.list_running = true;
    let mut preview = Preview {
        state: app,
        open: false,
    };
    let mut target = Offscreen::new(380.0, 520.0, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    context.frame(&mut target, &mut preview);
    context.input.preedit = "中文候选".into();
    context.input.push_key(Key::Escape);
    context.frame(&mut target, &mut preview);
    assert_eq!(
        preview.state.query, "已有搜索",
        "取消输入法候选不能清空搜索"
    );
    assert_eq!(preview.state.selected.as_deref(), Some("item-0"));
    assert!(!preview.state.loading);
}

#[test]
fn ime_escape_keeps_settings_open_until_composition_finishes() {
    let (mut preview, mut target, mut context) = settled_settings(860.0, 520.0);
    context.input.preedit = "输入法候选".into();
    context.input.push_key(Key::Escape);
    context.frame(&mut target, &mut preview);
    assert!(
        preview.state.settings_open,
        "取消输入法候选不能丢弃设置草稿"
    );
    context.input.preedit.clear();
    context.input.push_key(Key::Escape);
    context.frame(&mut target, &mut preview);
    assert!(!preview.state.settings_open, "结束输入后 Esc 仍可关闭设置");
}

#[test]
fn refresh_immediately_discards_obsolete_detail_and_image() {
    let mut app = preview_data::image_state(80, 40);
    app.list_running = true;
    app.images.preview_error = Some("旧图片错误".into());
    app.refresh();
    assert!(app.detail.is_none(), "新搜索不能继续展示旧记录详情");
    assert!(app.images.preview.is_none());
    assert!(app.images.preview_error.is_none());
}

#[test]
fn revisiting_a_record_rejects_its_previous_detail_and_image() {
    let mut app = state(WindowPresentation::Quick);
    let stale = app.detail.clone().unwrap();
    let old_request = app.detail_request;
    // 快速模式选择不读取数据库，用 A→B→A 模拟同一查询内的请求失效。
    app.select("item-1".into());
    app.select("item-0".into());
    app.mode = WindowPresentation::Manager;
    let (sender, receiver) = mpsc::channel();
    app.tasks.results = receiver;
    sender
        .send(Ok(ViewMessage::Detail {
            id: "item-0".into(),
            request: old_request,
            result: Box::new(Ok(stale)),
        }))
        .unwrap();
    sender
        .send(Ok(ViewMessage::Image {
            id: "item-0".into(),
            request: old_request,
            result: Ok(cpui::Bitmap::from_rgba(1, 1, vec![255; 4]).unwrap()),
        }))
        .unwrap();
    let mut preview = Preview {
        state: app,
        open: false,
    };
    let mut target = Offscreen::new(1040.0, 680.0, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    context.frame(&mut target, &mut preview);
    assert!(preview.state.detail.is_none(), "同 ID 的旧详情也必须失效");
    assert!(preview.state.images.preview.is_none());
}

#[test]
fn missing_image_payload_ends_loading_with_an_explanation() {
    let mut app = state(WindowPresentation::Quick);
    app.images.viewer_requested = true;
    app.detail.as_mut().unwrap().item.item_type = ClipboardItemType::Image;
    app.load_image();
    assert_eq!(
        app.images.preview_error.as_deref(),
        Some("当前设备未保存此图片")
    );
}

#[test]
fn detail_failure_offers_retry_and_current_response_recovers() {
    let mut app = state(WindowPresentation::Manager);
    let detail = app.detail.clone().unwrap();
    app.invalidate_detail();
    let request = app.detail_request;
    let (sender, receiver) = mpsc::channel();
    app.tasks.results = receiver;
    sender
        .send(Ok(ViewMessage::Detail {
            id: "item-0".into(),
            request,
            result: Box::new(Err("记录暂时无法读取".into())),
        }))
        .unwrap();
    let mut preview = Preview {
        state: app,
        open: false,
    };
    let mut target = Offscreen::new(1040.0, 680.0, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    settle_preview(&mut context, &mut target, &mut preview);
    assert_eq!(
        preview.state.detail_error.as_deref(),
        Some("记录暂时无法读取")
    );
    control_bounds(&context, "重新加载详情");
    save_snapshot("detail-load-error", &target);
    // 暂停列表查询，点击重试仅更新界面状态，不触发数据库读取。
    preview.state.loading = true;
    click_control(&mut context, &mut target, &mut preview, "重新加载详情");
    assert!(preview.state.detail_error.is_none());
    assert!(preview.state.detail_request > request);
    preview.state.loading = false;
    sender
        .send(Ok(ViewMessage::Detail {
            id: "item-0".into(),
            request: preview.state.detail_request,
            result: Box::new(Ok(detail)),
        }))
        .unwrap();
    context.frame(&mut target, &mut preview);
    assert!(preview.state.detail.is_some());
    assert!(preview.state.detail_error.is_none());
}

#[test]
fn image_failure_offers_retry_and_removed_record_closes_viewer() {
    let mut app = preview_data::image_state(80, 40);
    app.mode = WindowPresentation::Quick;
    app.images.preview = None;
    app.images.viewer_requested = true;
    let (sender, receiver) = mpsc::channel();
    app.tasks.results = receiver;
    sender
        .send(Ok(ViewMessage::Image {
            id: "item-0".into(),
            request: app.detail_request,
            result: Err("图片文件暂时不可用".into()),
        }))
        .unwrap();
    struct ImagePreview(Preview, bool);
    impl App for ImagePreview {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            if std::mem::take(&mut self.1) {
                ui.open_dialog("image-viewer");
            }
            self.0.ui(ui);
        }
    }
    let mut preview = ImagePreview(
        Preview {
            state: app,
            open: false,
        },
        true,
    );
    let mut target = Offscreen::new(1040.0, 680.0, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    let now = std::time::Instant::now();
    for frame in 0..20 {
        context.input.time = Some(now + std::time::Duration::from_millis(frame * 32));
        context.frame(&mut target, &mut preview);
    }
    assert_eq!(
        preview.0.state.images.preview_error.as_deref(),
        Some("图片文件暂时不可用")
    );
    // 快速模式没有详情栏，此按钮只能来自大图弹窗。
    control_bounds(&context, "重新加载图片");
    save_snapshot("image-load-error", &target);
    sender
        .send(Ok(ViewMessage::Items {
            generation: preview.0.state.generation,
            result: Ok(Vec::new()),
        }))
        .unwrap();
    context.frame(&mut target, &mut preview);
    assert!(preview.0.state.selected.is_none());
    assert!(preview.0.state.detail.is_none());
    assert!(!preview.0.state.images.viewer_requested);
    assert!(preview.0.state.images.preview_error.is_none());
}

#[test]
fn modal_blocks_record_navigation_and_deletion() {
    let mut state = state(WindowPresentation::Quick);
    state.settings_open = true;
    let mut preview = Preview { state, open: true };
    let mut target = Offscreen::new(1040.0, 680.0, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    context.frame(&mut target, &mut preview);
    context.input.push_key(Key::Down);
    context.input.push_key(Key::Delete);
    context.frame(&mut target, &mut preview);
    assert_eq!(preview.state.selected.as_deref(), Some("item-0"));
    assert!(preview.state.delete_id.is_none());
}

#[test]
fn every_migrated_theme_has_valid_colors() {
    assert_eq!(theme::presets().len(), 19);
    for preset in theme::presets() {
        let settings = CliplySettings {
            theme_name: preset.name.clone(),
            accent_color: preset.accent().into(),
            ..Default::default()
        };
        let (light, dark) = theme::themes(&settings, None);
        for (is_dark, applied) in [(false, light), (true, dark)] {
            let preview = preset.preview(is_dark);
            assert_eq!(preview.background, applied.background);
            assert_eq!(preview.surface, applied.surface);
            assert_eq!(preview.foreground, applied.foreground);
            assert_eq!(preview.accent, applied.accent);
            assert_eq!(preview.accent_foreground, applied.accent_foreground);
        }
    }
    assert!(theme::parse_color("#xyz").is_none());
    assert!(theme::parse_color("#1b4ed8").is_some());
}

#[test]
fn old_detail_and_old_save_do_not_overwrite_new_selection_or_dialog() {
    let mut state = state(WindowPresentation::Manager);
    state.generation = 7;
    state.settings_epoch = 2;
    state.settings_open = true;
    state.draft.accent_color = "#ff0000".into();
    let (sender, receiver) = mpsc::channel();
    state.tasks.results = receiver;
    let mut stale = state.detail.clone().unwrap();
    stale.full_text = Some("旧内容".into());
    sender
        .send(Ok(ViewMessage::Detail {
            id: "item-0".into(),
            request: state.detail_request + 1,
            result: Box::new(Ok(stale)),
        }))
        .unwrap();
    sender
        .send(Ok(ViewMessage::Settings {
            epoch: 1,
            result: Ok(()),
        }))
        .unwrap();
    let mut preview = Preview { state, open: true };
    let mut target = Offscreen::new(1040.0, 680.0, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    context.frame(&mut target, &mut preview);
    assert!(preview.state.settings_open);
    assert_eq!(preview.state.draft.accent_color, "#ff0000");
    assert_ne!(
        preview.state.detail.as_ref().unwrap().full_text.as_deref(),
        Some("旧内容")
    );
}

#[test]
fn unrelated_task_completion_does_not_unlock_pending_save() {
    let mut state = state(WindowPresentation::Quick);
    state.busy = true;
    let (sender, receiver) = mpsc::channel();
    state.tasks.results = receiver;
    sender
        .send(Ok(ViewMessage::Done("快捷键可用".into())))
        .unwrap();
    sender.send(Err("无法打开发布页面".into())).unwrap();
    let mut preview = Preview { state, open: false };
    let mut target = Offscreen::new(380.0, 520.0, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    context.frame(&mut target, &mut preview);
    assert!(preview.state.busy);
    assert_eq!(preview.state.error.as_deref(), Some("无法打开发布页面"));
}

#[test]
fn failed_paste_displays_error_and_unlocks_retry() {
    let mut state = state(WindowPresentation::Quick);
    state.busy = true;
    let (sender, receiver) = mpsc::channel();
    state.tasks.results = receiver;
    sender
        .send(Ok(ViewMessage::PasteDone(Err("未能恢复原粘贴窗口".into()))))
        .unwrap();
    let mut preview = Preview { state, open: false };
    let mut target = Offscreen::new(380.0, 520.0, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    context.frame(&mut target, &mut preview);
    assert!(!preview.state.busy);
    assert_eq!(preview.state.error.as_deref(), Some("未能恢复原粘贴窗口"));
}

#[test]
fn failed_update_recheck_does_not_claim_the_version_is_current() {
    let mut state = state(WindowPresentation::Manager);
    state.settings_open = true;
    state.settings_tab = SettingsTab::About;
    state.update.checked = true;
    state.update.busy = true;
    let (sender, receiver) = mpsc::channel();
    state.tasks.results = receiver;
    sender
        .send(Ok(ViewMessage::UpdateChecked {
            automatic: false,
            result: Err("网络不可用".into()),
        }))
        .unwrap();
    let mut preview = Preview { state, open: true };
    let mut target = Offscreen::new(1040.0, 680.0, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    context.frame(&mut target, &mut preview);
    assert!(!preview.state.update.busy, "检查失败后应允许重试");
    assert_eq!(preview.state.update.error.as_deref(), Some("网络不可用"));
    assert!(
        !preview.state.update.checked,
        "检查失败不能继续显示最新版本结论"
    );
    snapshot("settings-update-error", 1040.0, 680.0, preview.state);
}

#[test]
fn sync_completion_refreshes_drafts_only_for_current_settings_save() {
    for (completion, epoch, reset) in [
        (SyncCompletion::Refresh, 2, false),
        (SyncCompletion::ConfigSaved, 2, true),
        (SyncCompletion::ConfigSaved, 1, false),
        (SyncCompletion::PasswordCleared, 2, false),
    ] {
        let mut state = state(WindowPresentation::Quick);
        state.settings_epoch = 2;
        // 保持请求在途，仅观察后续刷新意图，不执行数据库或同步操作。
        state.sync.loading = true;
        state.list_running = true;
        state.sync.busy = true;
        let (sender, receiver) = mpsc::channel();
        state.tasks.results = receiver;
        sender
            .send(Ok(ViewMessage::SyncDone {
                epoch,
                completion,
                result: Ok("同步任务完成".into()),
            }))
            .unwrap();
        let mut preview = Preview { state, open: false };
        let mut target = Offscreen::new(380.0, 520.0, 1.0).unwrap();
        let mut context = Context::new(Theme::light());
        context.frame(&mut target, &mut preview);
        assert!(!preview.state.sync.busy);
        assert!(preview.state.sync.refresh_pending);
        assert_eq!(preview.state.sync.reset_pending, reset);
    }
}

#[test]
fn stale_sync_status_does_not_replace_a_new_settings_session() {
    let mut state = state(WindowPresentation::Quick);
    state.settings_epoch = 2;
    state.sync.loading = true;
    let mut stale = state.sync.status.clone().unwrap();
    stale.pending_item_count = 99;
    let (sender, receiver) = mpsc::channel();
    state.tasks.results = receiver;
    sender
        .send(Ok(ViewMessage::SyncStatus {
            epoch: 1,
            reset: true,
            result: Box::new(Ok((
                stale,
                SyncPackageStatus {
                    last_exported_at: None,
                    last_imported_at: None,
                },
            ))),
        }))
        .unwrap();
    let mut preview = Preview { state, open: false };
    let mut target = Offscreen::new(380.0, 520.0, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    context.frame(&mut target, &mut preview);
    assert!(!preview.state.sync.loading);
    assert_eq!(
        preview
            .state
            .sync
            .status
            .as_ref()
            .unwrap()
            .pending_item_count,
        0
    );
}

fn click(context: &mut Context, target: &mut Offscreen, preview: &mut Preview, x: f32, y: f32) {
    context.input.pointer = Some((x, y));
    context.input.pressed = true;
    context.input.down = true;
    context.frame(target, preview);
    context.input.down = false;
    context.input.released = true;
    context.frame(target, preview);
}

fn control_bounds(context: &Context, label: &str) -> cpui::accesskit::Rect {
    context
        .accessibility()
        .nodes
        .into_iter()
        .find(|(_, node)| node.label() == Some(label) && node.bounds().is_some())
        .and_then(|(_, node)| node.bounds())
        .unwrap_or_else(|| panic!("找不到控件：{label}"))
}

fn click_control(
    context: &mut Context,
    target: &mut Offscreen,
    preview: &mut Preview,
    label: &str,
) {
    let rect = control_bounds(context, label);
    click(
        context,
        target,
        preview,
        ((rect.x0 + rect.x1) / 2.0) as f32,
        ((rect.y0 + rect.y1) / 2.0) as f32,
    );
}

#[test]
fn record_double_click_submits_paste_only_after_second_release() {
    for mode in [WindowPresentation::Quick, WindowPresentation::Manager] {
        let mut state = state(mode);
        let (queue, pending) = TaskQueue::intercepted();
        state.tasks = queue;
        let mut preview = Preview { state, open: false };
        let (width, height) = if mode == WindowPresentation::Quick {
            (380.0, 520.0)
        } else {
            (1040.0, 680.0)
        };
        let mut target = Offscreen::new(width, height, 1.0).unwrap();
        let mut context = Context::new(Theme::light());
        settle_preview(&mut context, &mut target, &mut preview);
        let list = preview.state.list_response.unwrap().rect();
        let (x, y) = (list.x + 120.0, list.y + 30.0);
        let start = context.input.time.unwrap();
        context.input.time = Some(start + std::time::Duration::from_millis(50));
        click(&mut context, &mut target, &mut preview, x, y);
        assert!(
            !preview.state.busy,
            "{mode:?} 第一次单击只能选择，不能提前粘贴并隐藏"
        );
        assert!(pending.try_recv().is_err(), "第一次单击不得提交粘贴任务");
        assert_eq!(preview.state.selected.as_deref(), Some("item-0"));

        context.input.time = Some(start + std::time::Duration::from_millis(150));
        context.input.pressed = true;
        context.input.down = true;
        context.frame(&mut target, &mut preview);
        assert!(
            pending.try_recv().is_err(),
            "第二次按下仍须等待释放，防止点击穿透"
        );
        context.input.time = Some(start + std::time::Duration::from_millis(180));
        context.input.down = false;
        context.input.released = true;
        context.frame(&mut target, &mut preview);
        assert!(preview.state.busy);
        assert!(pending.try_recv().is_ok(), "完整双击应提交粘贴任务");
        assert!(pending.try_recv().is_err(), "同一双击只能提交一次");
        settle_preview(&mut context, &mut target, &mut preview);
        assert!(pending.try_recv().is_err(), "后续重绘不得重复粘贴");
    }
}

#[test]
fn quick_single_click_remains_selection_until_enter() {
    let mut state = state(WindowPresentation::Quick);
    let (queue, pending) = TaskQueue::intercepted();
    state.tasks = queue;
    let mut preview = Preview { state, open: false };
    let mut target = Offscreen::new(380.0, 520.0, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    settle_preview(&mut context, &mut target, &mut preview);
    let list_top = preview.state.list_response.unwrap().rect().y;
    click(
        &mut context,
        &mut target,
        &mut preview,
        120.0,
        list_top + 84.0 + 30.0,
    );
    settle_preview(&mut context, &mut target, &mut preview);
    assert_eq!(preview.state.selected.as_deref(), Some("item-1"));
    assert!(!preview.state.busy);
    assert!(pending.try_recv().is_err(), "单击后等待也不能自动粘贴");
    context.input.push_key(Key::Enter);
    context.frame(&mut target, &mut preview);
    assert!(preview.state.busy);
    assert!(pending.try_recv().is_ok(), "Enter 应保持直接粘贴");
    assert!(pending.try_recv().is_err());
}

#[test]
fn record_metadata_and_trailing_space_select_the_whole_row() {
    let mut preview = Preview {
        state: state(WindowPresentation::Quick),
        open: false,
    };
    let mut target = Offscreen::new(380.0, 520.0, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    context.frame(&mut target, &mut preview);
    let list_top = preview.state.list_response.unwrap().rect().y;
    click(
        &mut context,
        &mut target,
        &mut preview,
        130.0,
        list_top + 84.0 + 60.0,
    );
    assert_eq!(
        preview.state.selected.as_deref(),
        Some("item-1"),
        "元数据区域也应选中整行"
    );
    click(
        &mut context,
        &mut target,
        &mut preview,
        366.0,
        list_top + 168.0 + 50.0,
    );
    assert_eq!(
        preview.state.selected.as_deref(),
        Some("item-2"),
        "行尾空白也应选中整行"
    );
    assert!(!preview.state.busy, "单击选择不能触发后台粘贴");
}

#[test]
fn arrow_then_enter_does_not_reselect_the_previously_focused_row() {
    let mut preview = Preview {
        state: state(WindowPresentation::Quick),
        open: false,
    };
    let mut target = Offscreen::new(380.0, 520.0, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    context.frame(&mut target, &mut preview);
    let list_top = preview.state.list_response.unwrap().rect().y;
    click(
        &mut context,
        &mut target,
        &mut preview,
        120.0,
        list_top + 30.0,
    );
    context.input.push_key(Key::Down);
    context.frame(&mut target, &mut preview);
    assert_eq!(preview.state.selected.as_deref(), Some("item-1"));
    // 不向真实剪贴板或其他应用发送内容，只验证按键路由。
    preview.state.busy = true;
    context.input.push_key(Key::Enter);
    context.frame(&mut target, &mut preview);
    assert_eq!(preview.state.selected.as_deref(), Some("item-1"));
    preview.state.busy = false;
    context.input.push_key(Key::Space);
    context.frame(&mut target, &mut preview);
    assert_eq!(
        preview.state.selected.as_deref(),
        Some("item-1"),
        "焦点应随箭头选择移动"
    );
}

fn settled_settings(width: f32, height: f32) -> (Preview, Offscreen, Context) {
    let mut state = state(WindowPresentation::Manager);
    state.settings_open = true;
    state.settings_tab = SettingsTab::History;
    let mut preview = Preview { state, open: true };
    let mut target = Offscreen::new(width, height, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    let now = std::time::Instant::now();
    for frame in 0..20 {
        context.input.time = Some(now + std::time::Duration::from_millis(frame * 32));
        context.frame(&mut target, &mut preview);
    }
    (preview, target, context)
}

#[test]
fn settings_navigation_and_footer_remain_usable_after_scrolling_at_minimum_size() {
    let (mut preview, mut target, mut context) = settled_settings(860.0, 520.0);
    context.input.pointer = Some((600.0, 300.0));
    context.input.scroll = 900.0;
    context.frame(&mut target, &mut preview);
    click_control(&mut context, &mut target, &mut preview, "通用");
    assert!(preview.state.settings_tab == SettingsTab::General);
    click_control(&mut context, &mut target, &mut preview, "暂停监听");
    assert!(
        preview.state.draft.pause_monitoring,
        "新分类从顶部显示且开关可操作"
    );
    assert!(
        !preview.state.settings.pause_monitoring,
        "未保存不修改持久设置"
    );
    preview.state.draft.accent_color = "invalid".into();
    click_control(&mut context, &mut target, &mut preview, "保存设置");
    assert_eq!(
        preview.state.error.as_deref(),
        Some("请输入有效的十六进制颜色值，例如 #1B4ED8。"),
        "固定保存栏必须可点击"
    );
    click_control(&mut context, &mut target, &mut preview, "取消");
    assert!(!preview.state.settings_open, "错误出现后取消仍可点击");
    assert!(!preview.state.settings.pause_monitoring);
}

#[test]
fn settings_dialog_is_centered_and_bounded_at_each_window_size() {
    for (width, height) in [
        (1040.0, 680.0),
        (860.0, 520.0),
        (640.0, 520.0),
        (1440.0, 900.0),
    ] {
        let (_, _, context) = settled_settings(width, height);
        let bounds = context
            .accessibility()
            .nodes
            .into_iter()
            .find(|(_, node)| {
                node.role() == cpui::accesskit::Role::Dialog && node.label() == Some("Cliply 设置")
            })
            .and_then(|(_, node)| node.bounds())
            .expect("设置模态面板可访问");
        assert!(
            (bounds.x0 + bounds.x1 - f64::from(width)).abs() <= 2.0,
            "设置弹窗必须水平居中：{bounds:?}"
        );
        assert!(
            (bounds.y0 + bounds.y1 - f64::from(height)).abs() <= 2.0,
            "设置弹窗必须垂直居中：{bounds:?}"
        );
        assert!(bounds.x0 >= 15.0 && bounds.y0 >= 15.0);
        let save = control_bounds(&context, "保存设置");
        assert!(
            save.y1 <= bounds.y1 && save.x1 <= bounds.x1,
            "保存按钮必须在弹窗内"
        );
    }
}

#[test]
fn choosing_theme_preview_then_cancel_preserves_saved_colors() {
    let (mut preview, mut target, mut context) = settled_settings(1040.0, 680.0);
    click_control(&mut context, &mut target, &mut preview, "外观");
    for _ in 0..3 {
        context.frame(&mut target, &mut preview);
    }
    let original = preview.state.settings.clone();
    let preset = &theme::presets()[1];
    click_control(
        &mut context,
        &mut target,
        &mut preview,
        &format!("{}，浅色配色", preset.label),
    );
    assert_eq!(preview.state.draft.theme_name, preset.name);
    assert_eq!(preview.state.draft.accent_color, preset.accent());
    assert_eq!(preview.state.settings.theme_name, original.theme_name);
    click_control(&mut context, &mut target, &mut preview, "取消");
    assert!(!preview.state.settings_open);
    assert_eq!(preview.state.settings.accent_color, original.accent_color);
}

fn settle_preview(context: &mut Context, target: &mut Offscreen, preview: &mut Preview) {
    let now = context.input.time.unwrap_or_else(std::time::Instant::now);
    for frame in 1..=20 {
        context.input.time = Some(now + std::time::Duration::from_millis(frame * 32));
        context.frame(target, preview);
    }
}

#[test]
fn manager_image_preview_preserves_ratio_and_small_images() {
    for (width, height) in [(800, 400), (400, 800), (80, 40)] {
        let mut preview = Preview {
            state: preview_data::image_state(width, height),
            open: false,
        };
        let mut target = Offscreen::new(1040.0, 680.0, 1.0).unwrap();
        let mut context = Context::new(Theme::light());
        settle_preview(&mut context, &mut target, &mut preview);
        let bounds = control_bounds(&context, "图片内容预览");
        let (shown_width, shown_height) = (bounds.x1 - bounds.x0, bounds.y1 - bounds.y0);
        assert!(
            (shown_width / shown_height - f64::from(width) / f64::from(height)).abs() < 0.01,
            "详情图片不能拉伸：{width}×{height}，实际 {bounds:?}"
        );
        assert!(shown_height <= 276.0 && shown_width <= f64::from(width));
        assert!(bounds.x0 >= 0.0 && bounds.x1 <= 1040.0);
        if width == 80 {
            assert!((shown_width - 80.0).abs() <= 1.0);
            assert!((shown_height - 40.0).abs() <= 1.0);
        }
    }
}

#[test]
fn image_viewer_fits_zoom_scales_both_axes_and_escape_closes() {
    for (width, height) in [(800, 400), (400, 800)] {
        let mut preview = Preview {
            state: preview_data::image_state(width, height),
            open: false,
        };
        let mut target = Offscreen::new(1040.0, 680.0, 1.0).unwrap();
        let mut context = Context::new(Theme::light());
        settle_preview(&mut context, &mut target, &mut preview);
        click_control(&mut context, &mut target, &mut preview, "查看图片");
        settle_preview(&mut context, &mut target, &mut preview);
        let fitted = control_bounds(&context, "完整图片预览");
        let fitted_size = (fitted.x1 - fitted.x0, fitted.y1 - fitted.y0);
        assert!(
            (fitted_size.0 / fitted_size.1 - f64::from(width) / f64::from(height)).abs() < 0.01,
            "大图首次打开必须保持比例"
        );
        assert!(
            fitted.x0 >= 16.0 && fitted.y0 >= 16.0 && fitted.x1 <= 1024.0 && fitted.y1 <= 664.0,
            "首次打开必须完整显示图片：{fitted:?}"
        );
        click_control(&mut context, &mut target, &mut preview, "放大图片");
        settle_preview(&mut context, &mut target, &mut preview);
        let zoomed = control_bounds(&context, "完整图片预览");
        let zoomed_size = (zoomed.x1 - zoomed.x0, zoomed.y1 - zoomed.y0);
        assert!((zoomed_size.0 / fitted_size.0 - 1.25).abs() < 0.01);
        assert!((zoomed_size.1 / fitted_size.1 - 1.25).abs() < 0.01);
        for _ in 0..3 {
            click_control(&mut context, &mut target, &mut preview, "放大图片");
        }
        settle_preview(&mut context, &mut target, &mut preview);
        let before_scroll = control_bounds(&context, "完整图片预览");
        context.input.pointer = Some((500.0, 300.0));
        context.frame(&mut target, &mut preview);
        context.input.scroll = 10_000.0;
        context.input.scroll_x = 10_000.0;
        settle_preview(&mut context, &mut target, &mut preview);
        let after_scroll = control_bounds(&context, "完整图片预览");
        assert!(after_scroll.y0 < before_scroll.y0, "放大后应能纵向滚动");
        if width > height {
            assert!(after_scroll.x0 < before_scroll.x0, "宽图放大后应能横向滚动");
        }
        assert!(
            after_scroll.x1 <= 1000.0 && after_scroll.y1 <= 620.0,
            "滚动到底能查看图片右下角"
        );
        click_control(&mut context, &mut target, &mut preview, "适应窗口");
        settle_preview(&mut context, &mut target, &mut preview);
        let reset = control_bounds(&context, "完整图片预览");
        assert!((reset.x1 - reset.x0 - fitted_size.0).abs() <= 1.0);
        assert!((reset.y1 - reset.y0 - fitted_size.1).abs() <= 1.0);
        assert!((reset.x0 - fitted.x0).abs() <= 1.0 && (reset.y0 - fitted.y0).abs() <= 1.0);
        context.input.push_key(Key::Escape);
        settle_preview(&mut context, &mut target, &mut preview);
        assert!(
            context
                .accessibility()
                .nodes
                .into_iter()
                .all(|(_, node)| { node.label() != Some("完整图片预览") }),
            "Esc 应关闭图片预览"
        );
    }
}

#[test]
fn restored_record_filters_clear_incompatible_filters_and_use_tags() {
    struct MenuTest {
        state: CliplyApp,
        item: ClipboardItemDto,
        action: Option<menus::RecordMenuAction>,
    }
    impl App for MenuTest {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            if let Some(action) = self.action.take() {
                self.state.record_menu_action(ui, self.item.clone(), action);
            }
        }
    }
    let mut record = item(1);
    record.tags = vec!["文档".into()];
    let mut app = MenuTest {
        state: state(WindowPresentation::Quick),
        item: record,
        action: Some(menus::RecordMenuAction::SearchRelated),
    };
    // 控制器验证不启动数据库查询。
    app.state.list_running = true;
    app.state.pinned_only = true;
    app.state.filter = "code".into();
    let mut context = Context::new(Theme::light());
    let mut target = Offscreen::new(380.0, 520.0, 1.0).unwrap();
    context.frame(&mut target, &mut app);
    assert_eq!(app.state.query, "文档");
    assert!(!app.state.pinned_only);
    assert!(app.state.filter.is_empty());
    assert!(app.state.focus_search);
    app.action = Some(menus::RecordMenuAction::FilterSource);
    context.frame(&mut target, &mut app);
    assert_eq!(app.state.query, "浏览器");
    app.state.mode = WindowPresentation::Manager;
    app.action = Some(menus::RecordMenuAction::FilterType);
    context.frame(&mut target, &mut app);
    assert_eq!(app.state.filter, "link");
}

#[test]
fn missing_payload_is_not_copied_and_image_plain_paste_uses_path_label() {
    let mut app = state(WindowPresentation::Quick);
    app.items[0].is_redacted = true;
    app.perform(ItemAction::Copy);
    assert!(!app.busy);
    assert!(app
        .error
        .as_deref()
        .is_some_and(|error| error.contains("无法复制或粘贴")));
    app.items[0].item_type = ClipboardItemType::Image;
    assert_eq!(
        menus::plain_paste_label(Some(&app.items[0])),
        "粘贴图片路径"
    );
    assert_eq!(
        menus::plain_paste_label(Some(&app.items[1])),
        "粘贴为纯文本"
    );
}

#[test]
fn quick_image_viewer_accepts_explicit_preview_results() {
    let mut state = state(WindowPresentation::Quick);
    state.images.viewer_requested = true;
    let (sender, receiver) = mpsc::channel();
    state.tasks.results = receiver;
    let mut detail = state.detail.take().unwrap();
    detail.item.item_type = ClipboardItemType::Image;
    sender
        .send(Ok(ViewMessage::Detail {
            id: "item-0".into(),
            request: state.detail_request,
            result: Box::new(Ok(detail)),
        }))
        .unwrap();
    sender
        .send(Ok(ViewMessage::Image {
            id: "item-0".into(),
            request: state.detail_request,
            result: Ok(cpui::Bitmap::from_rgba(1, 1, vec![255, 255, 255, 255]).unwrap()),
        }))
        .unwrap();
    struct ImagePreview(CliplyApp);
    impl App for ImagePreview {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            self.0.drain_messages(ui);
        }
    }
    let mut preview = ImagePreview(state);
    let mut context = Context::new(Theme::light());
    let mut target = Offscreen::new(380.0, 520.0, 1.0).unwrap();
    context.frame(&mut target, &mut preview);
    assert!(preview.0.detail.is_some());
    assert!(preview.0.images.preview.is_some());
}

#[test]
fn more_button_draws_three_visible_dots_at_each_display_scale() {
    for dark in [false, true] {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let mut app = state(WindowPresentation::Quick);
            app.settings.theme = if dark { "dark" } else { "light" }.into();
            let mut preview = Preview {
                state: app,
                open: false,
            };
            let mut target = Offscreen::new(380.0, 520.0, scale).unwrap();
            let mut context = Context::new(Theme::light());
            for _ in 0..3 {
                context.frame(&mut target, &mut preview);
            }
            let button = preview.state.more_response.unwrap().rect();
            let image = target.snapshot();
            let center = (button.x + button.w / 2.0, button.y + button.h / 2.0);
            // 检查按钮中央实际绘制的三个独立点，排除边框和悬停背景。
            let mut groups = 0;
            let mut previous_ink = false;
            for x in ((center.0 - 8.0) * scale) as usize..((center.0 + 8.0) * scale) as usize {
                let ink = (((center.1 - 3.0) * scale) as usize
                    ..((center.1 + 3.0) * scale) as usize)
                    .any(|y| {
                        let pixel = image.pixels[y * image.width as usize + x];
                        let channels = [(pixel >> 16) & 255, (pixel >> 8) & 255, pixel & 255];
                        if dark {
                            channels.iter().all(|value| *value > 160)
                        } else {
                            channels.iter().all(|value| *value < 110)
                        }
                    });
                if ink && !previous_ink {
                    groups += 1;
                }
                previous_ink = ink;
            }
            assert_eq!(
                groups, 3,
                "更多图标应有三个清晰圆点：dark={dark}, scale={scale}"
            );
        }
    }
}

#[test]
fn quick_more_menu_opens_clear_confirmation_without_writing_history() {
    let mut preview = Preview {
        state: state(WindowPresentation::Quick),
        open: false,
    };
    let mut target = Offscreen::new(340.0, 360.0, 1.0).unwrap();
    let mut context = Context::new(Theme::light());
    context.frame(&mut target, &mut preview);
    let menu = preview.state.more_response.unwrap().rect();
    click(
        &mut context,
        &mut target,
        &mut preview,
        menu.x + menu.w / 2.0,
        menu.y + menu.h / 2.0,
    );
    // 菜单按当前最小窗口自适应，验证用键盘选择清空项而不执行确认。
    for _ in 0..5 {
        context.input.push_key(Key::Down);
        context.frame(&mut target, &mut preview);
    }
    context.input.push_key(Key::Enter);
    context.frame(&mut target, &mut preview);
    assert!(
        preview.state.clear_history,
        "更多菜单的清空入口应打开确认而非立即删除"
    );
    assert!(!preview.state.busy);
}

#[test]
fn shortcut_recorder_captures_modifier_combination() {
    let (mut preview, mut target, mut context) = settled_settings(860.0, 520.0);
    preview.state.settings_tab = SettingsTab::Shortcuts;
    preview.state.shortcut_capture = true;
    context
        .input
        .shortcuts
        .push(cpui::Shortcut::command('j').shift());
    context.frame(&mut target, &mut preview);
    assert_eq!(preview.state.draft.global_shortcut, "Ctrl+Shift+J");
    assert!(!preview.state.shortcut_capture);
}

#[test]
fn title_bar_mode_button_is_visible_and_switches_both_ways() {
    let mut preview = Preview {
        state: state(WindowPresentation::Quick),
        open: false,
    };
    // 模式切换验证不启动后台查询。
    preview.state.list_running = true;
    preview.state.selected = None;
    let mut context = Context::new(Theme::light());
    let mut quick = Offscreen::new(340.0, 400.0, 1.0).unwrap();
    for _ in 0..3 {
        context.frame(&mut quick, &mut preview);
    }
    let button = preview.state.mode_response.unwrap().rect();
    assert!(button.x >= 0.0 && button.x + button.w <= 340.0 && button.y + button.h <= 52.0);
    click(
        &mut context,
        &mut quick,
        &mut preview,
        button.x + button.w / 2.0,
        button.y + button.h / 2.0,
    );
    assert_eq!(preview.state.mode, WindowPresentation::Manager);
    let mut manager = Offscreen::new(860.0, 560.0, 1.0).unwrap();
    for _ in 0..3 {
        context.frame(&mut manager, &mut preview);
    }
    let button = preview.state.mode_response.unwrap().rect();
    assert!(button.x >= 0.0 && button.x + button.w <= 860.0 && button.y + button.h <= 52.0);
    click(
        &mut context,
        &mut manager,
        &mut preview,
        button.x + button.w / 2.0,
        button.y + button.h / 2.0,
    );
    assert_eq!(preview.state.mode, WindowPresentation::Quick);
}
