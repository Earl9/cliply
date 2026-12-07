use crate::error::CliplyError;
use crate::runtime::AppContext;
use crate::services::settings_service;
use global_hotkey::hotkey::HotKey;
use serde::Serialize;
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

const PASTE_SHORTCUT: &str = "Control+KeyV";
const PASTE_INPUT_SETTLE_TIME: Duration = Duration::from_millis(150);

// Registration, availability probes and paste suspension must not overlap.
// These operations run on workers (apart from registration during setup).
static SHORTCUT_OPERATION: Mutex<()> = Mutex::new(());

fn lock_shortcut_operation() -> MutexGuard<'static, ()> {
    SHORTCUT_OPERATION
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutCheck {
    pub ok: bool,
    pub normalized: String,
    pub display: String,
    pub reason: String,
    pub message: String,
}

#[derive(Debug, Clone)]
struct NormalizedShortcut {
    normalized: String,
    display: String,
}

pub fn register_default_shortcuts(app: &AppContext) -> Result<(), CliplyError> {
    let settings = settings_service::get_settings(app)
        .unwrap_or_else(|_| settings_service::default_settings());
    register_shortcut(app, &settings.global_shortcut)
}

pub fn validate_shortcut(shortcut: &str) -> Result<(), CliplyError> {
    let normalized = normalize_shortcut(shortcut).map_err(shortcut_validation_error)?;
    normalized
        .normalized
        .parse::<HotKey>()
        .map(|_| ())
        .map_err(|error| CliplyError::PlatformUnavailable(error.to_string()))
}

pub fn check_shortcut(
    app: &AppContext,
    shortcut: &str,
    current_shortcut: Option<&str>,
) -> ShortcutCheck {
    let normalized = match normalize_shortcut(shortcut) {
        Ok(normalized) => normalized,
        Err(message) => {
            return ShortcutCheck {
                ok: false,
                normalized: String::new(),
                display: shortcut.trim().to_string(),
                reason: "invalid".to_string(),
                message,
            };
        }
    };

    if let Err(error) = normalized.normalized.parse::<HotKey>() {
        return ShortcutCheck {
            ok: false,
            normalized: normalized.normalized,
            display: normalized.display,
            reason: "invalid".to_string(),
            message: format!("快捷键格式不可用：{error}"),
        };
    }

    let current_normalized = current_shortcut.and_then(|value| normalize_shortcut(value).ok());
    if current_normalized
        .as_ref()
        .is_some_and(|current| current.normalized == normalized.normalized)
        && app
            .host()
            .is_shortcut_registered(normalized.normalized.as_str())
    {
        return ShortcutCheck {
            ok: true,
            normalized: normalized.normalized,
            display: normalized.display,
            reason: "current".to_string(),
            message: "快捷键可用".to_string(),
        };
    }

    let _operation = lock_shortcut_operation();
    let global_shortcut = app.host();
    if global_shortcut.is_shortcut_registered(normalized.normalized.as_str()) {
        return ShortcutCheck {
            ok: false,
            normalized: normalized.normalized,
            display: normalized.display,
            reason: "cliply-conflict".to_string(),
            message: "该快捷键已被 Cliply 使用，请选择其他组合键。".to_string(),
        };
    }

    match global_shortcut.probe_shortcut(normalized.normalized.as_str()) {
        Ok(()) => ShortcutCheck {
            ok: true,
            normalized: normalized.normalized,
            display: normalized.display,
            reason: "available".to_string(),
            message: "快捷键可用".to_string(),
        },
        Err(error) => ShortcutCheck {
            ok: false,
            normalized: normalized.normalized,
            display: normalized.display,
            reason: "system-conflict".to_string(),
            message: format!("快捷键已被系统或其他应用占用：{error}"),
        },
    }
}

pub fn register_user_shortcut(app: &AppContext, shortcut: &str) -> Result<(), CliplyError> {
    register_shortcut(app, shortcut).map_err(|error| {
        CliplyError::PlatformUnavailable(format!(
            "快捷键已被占用或不可用，请选择其他组合键（{error}）"
        ))
    })
}

fn register_shortcut(app: &AppContext, shortcut: &str) -> Result<(), CliplyError> {
    let shortcut = normalize_shortcut(shortcut)
        .map_err(shortcut_validation_error)?
        .normalized;
    let _operation = lock_shortcut_operation();
    let global_shortcut = app.host();
    let _ = global_shortcut.unregister_all_shortcuts();

    bind_main_shortcut(app, &shortcut)
}

fn bind_main_shortcut(app: &AppContext, shortcut: &str) -> Result<(), CliplyError> {
    app.host().register_shortcut(shortcut)
}

/// Called from the paste worker. Actually unregister Ctrl+V so Windows delivers
/// the injected input to the target application instead of consuming a hotkey.
pub fn with_paste_shortcut_suspended(
    app: &AppContext,
    paste: impl FnOnce() -> Result<(), CliplyError>,
) -> Result<(), CliplyError> {
    let _operation = lock_shortcut_operation();
    // Inspect the live registration, not cached settings: this also covers
    // aliases and a settings update that has not yet reached the database.
    let global_shortcut = app.host();
    if !global_shortcut.is_shortcut_registered(PASTE_SHORTCUT) {
        return paste();
    }

    global_shortcut
        .unregister_shortcut(PASTE_SHORTCUT)
        .map_err(|error| {
            CliplyError::PlatformUnavailable(format!("无法暂时释放 Ctrl+V 粘贴快捷键：{error}"))
        })?;

    run_with_shortcut_restore(paste, || {
        // SendInput returns after enqueueing, not after delivery. Keep Ctrl+V
        // unregistered for a settling interval, even on a partial-send failure.
        // Hold the operation lock through this delay and restoration so another
        // paste, availability probe or settings update cannot re-register early.
        thread::sleep(PASTE_INPUT_SETTLE_TIME);
        bind_main_shortcut(app, PASTE_SHORTCUT).map_err(|error| {
            crate::logger::error(app, "paste_shortcut_restore_failed", &error);
            CliplyError::PlatformUnavailable(format!("无法恢复 Ctrl+V 全局快捷键：{error}"))
        })
    })
}

struct ShortcutRestore<F: FnOnce() -> Result<(), CliplyError>> {
    restore: Option<F>,
}

impl<F: FnOnce() -> Result<(), CliplyError>> ShortcutRestore<F> {
    fn finish(mut self) -> Result<(), CliplyError> {
        self.restore.take().expect("restore is only taken once")()
    }
}

impl<F: FnOnce() -> Result<(), CliplyError>> Drop for ShortcutRestore<F> {
    fn drop(&mut self) {
        // Also restore during unwinding; the production closure logs failures.
        if let Some(restore) = self.restore.take() {
            let _ = restore();
        }
    }
}

fn run_with_shortcut_restore(
    paste: impl FnOnce() -> Result<(), CliplyError>,
    restore: impl FnOnce() -> Result<(), CliplyError>,
) -> Result<(), CliplyError> {
    let guard = ShortcutRestore {
        restore: Some(restore),
    };
    let paste_result = paste();
    let restore_result = guard.finish();
    // Preserve a paste error; restoration errors are logged independently.
    paste_result.and(restore_result)
}

fn normalize_shortcut(shortcut: &str) -> Result<NormalizedShortcut, String> {
    let raw_parts = shortcut
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();

    if raw_parts.is_empty() {
        return Err("请先按下一个快捷键组合".to_string());
    }

    let mut has_control = false;
    let mut has_alt = false;
    let mut has_shift = false;
    let mut has_super = false;
    let mut key: Option<(String, String)> = None;

    for part in raw_parts {
        match part.to_lowercase().as_str() {
            "ctrl" | "control" => has_control = true,
            "shift" => has_shift = true,
            "alt" | "option" => has_alt = true,
            "win" | "cmd" | "command" | "meta" | "super" => has_super = true,
            _ => {
                if key.is_some() {
                    return Err("快捷键只能包含一个主按键".to_string());
                }
                key = Some(normalize_key(part)?);
            }
        }
    }

    if !has_control && !has_alt && !has_super {
        return Err("全局快捷键必须包含 Ctrl、Alt 或 Win".to_string());
    }

    let Some((key_normalized, key_display)) = key else {
        return Err("请按下一个非修饰键作为主按键".to_string());
    };

    let mut normalized_parts = Vec::new();
    let mut display_parts = Vec::new();
    if has_control {
        normalized_parts.push("Control".to_string());
        display_parts.push("Ctrl".to_string());
    }
    if has_alt {
        normalized_parts.push("Alt".to_string());
        display_parts.push("Alt".to_string());
    }
    if has_shift {
        normalized_parts.push("Shift".to_string());
        display_parts.push("Shift".to_string());
    }
    if has_super {
        normalized_parts.push("Super".to_string());
        display_parts.push("Win".to_string());
    }
    normalized_parts.push(key_normalized);
    display_parts.push(key_display);

    Ok(NormalizedShortcut {
        normalized: normalized_parts.join("+"),
        display: display_parts.join("+"),
    })
}

fn normalize_key(key: &str) -> Result<(String, String), String> {
    let lower = key.to_lowercase();
    let normalized = match lower.as_str() {
        "esc" | "escape" => ("Escape".to_string(), "Escape".to_string()),
        "space" | "spacebar" => ("Space".to_string(), "Space".to_string()),
        "del" | "delete" => ("Delete".to_string(), "Delete".to_string()),
        "backspace" => ("Backspace".to_string(), "Backspace".to_string()),
        "enter" | "return" => ("Enter".to_string(), "Enter".to_string()),
        "tab" => ("Tab".to_string(), "Tab".to_string()),
        "insert" | "ins" => ("Insert".to_string(), "Insert".to_string()),
        "home" => ("Home".to_string(), "Home".to_string()),
        "end" => ("End".to_string(), "End".to_string()),
        "pageup" | "page up" => ("PageUp".to_string(), "PageUp".to_string()),
        "pagedown" | "page down" => ("PageDown".to_string(), "PageDown".to_string()),
        "arrowup" | "up" => ("ArrowUp".to_string(), "ArrowUp".to_string()),
        "arrowdown" | "down" => ("ArrowDown".to_string(), "ArrowDown".to_string()),
        "arrowleft" | "left" => ("ArrowLeft".to_string(), "ArrowLeft".to_string()),
        "arrowright" | "right" => ("ArrowRight".to_string(), "ArrowRight".to_string()),
        "`" | "backquote" => ("Backquote".to_string(), "`".to_string()),
        "-" | "minus" => ("Minus".to_string(), "-".to_string()),
        "=" | "equal" | "equals" => ("Equal".to_string(), "=".to_string()),
        "," | "comma" => ("Comma".to_string(), ",".to_string()),
        "." | "period" => ("Period".to_string(), ".".to_string()),
        "/" | "slash" => ("Slash".to_string(), "/".to_string()),
        "\\" | "backslash" => ("Backslash".to_string(), "\\".to_string()),
        ";" | "semicolon" => ("Semicolon".to_string(), ";".to_string()),
        "'" | "quote" => ("Quote".to_string(), "'".to_string()),
        "[" | "bracketleft" => ("BracketLeft".to_string(), "[".to_string()),
        "]" | "bracketright" => ("BracketRight".to_string(), "]".to_string()),
        value if is_function_key(value) => {
            let display = value.to_uppercase();
            (display.clone(), display)
        }
        value if value.len() == 1 && value.chars().all(|c| c.is_ascii_alphabetic()) => {
            let display = value.to_uppercase();
            (format!("Key{display}"), display)
        }
        value if value.len() == 1 && value.chars().all(|c| c.is_ascii_digit()) => {
            (format!("Digit{value}"), value.to_string())
        }
        value if value.starts_with("key") && value.len() == 4 => {
            let suffix = value[3..].to_uppercase();
            (format!("Key{suffix}"), suffix)
        }
        value if value.starts_with("digit") && value.len() == 6 => {
            let suffix = &value[5..];
            (format!("Digit{suffix}"), suffix.to_string())
        }
        _ => return Err(format!("无法识别主按键：{key}")),
    };

    Ok(normalized)
}

fn is_function_key(value: &str) -> bool {
    value
        .strip_prefix('f')
        .and_then(|number| number.parse::<u8>().ok())
        .is_some_and(|number| (1..=24).contains(&number))
}

fn shortcut_validation_error(message: String) -> CliplyError {
    CliplyError::PlatformUnavailable(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[test]
    fn saved_shortcut_is_not_reported_available_without_live_registration() {
        let host = std::sync::Arc::new(crate::desktop::NativeHost::default());
        let (app, _) = AppContext::new(
            std::env::temp_dir().join("cliply-shortcut-probe-unused"),
            host,
        );
        let result = check_shortcut(&app, "Ctrl+V", Some("Ctrl+V"));
        assert!(!result.ok, "配置中保存的快捷键不等于已成功注册的快捷键");
        assert_ne!(result.reason, "current");
    }

    #[test]
    fn ctrl_v_aliases_identify_the_same_paste_shortcut() {
        for shortcut in ["Ctrl+V", "Control+KeyV", " v + CTRL "] {
            assert_eq!(
                normalize_shortcut(shortcut).unwrap().normalized,
                PASTE_SHORTCUT
            );
        }
        for shortcut in ["Ctrl+Shift+V", "Alt+V", "Ctrl+C", "Ctrl+Alt+V"] {
            assert_ne!(
                normalize_shortcut(shortcut).unwrap().normalized,
                PASTE_SHORTCUT
            );
        }
    }

    #[test]
    fn restores_once_after_successful_paste() {
        let events = RefCell::new(Vec::new());
        let result = run_with_shortcut_restore(
            || {
                events.borrow_mut().push("paste");
                Ok(())
            },
            || {
                events.borrow_mut().push("restore");
                Ok(())
            },
        );
        assert!(result.is_ok());
        assert_eq!(*events.borrow(), ["paste", "restore"]);
    }

    #[test]
    fn restores_after_failed_paste_and_preserves_the_error() {
        let restored = Cell::new(false);
        let result = run_with_shortcut_restore(
            || Err(CliplyError::PlatformUnavailable("粘贴失败".into())),
            || {
                restored.set(true);
                Ok(())
            },
        );
        assert!(restored.get());
        assert!(result.unwrap_err().to_string().contains("粘贴失败"));
    }

    #[test]
    fn reports_restoration_failure_after_successful_paste() {
        let result = run_with_shortcut_restore(
            || Ok(()),
            || Err(CliplyError::PlatformUnavailable("恢复失败".into())),
        );
        assert!(result.unwrap_err().to_string().contains("恢复失败"));
    }

    #[test]
    fn preserves_paste_error_when_restoration_also_fails() {
        let result = run_with_shortcut_restore(
            || Err(CliplyError::PlatformUnavailable("粘贴失败".into())),
            || Err(CliplyError::PlatformUnavailable("恢复失败".into())),
        );
        assert!(result.unwrap_err().to_string().contains("粘贴失败"));
    }

    #[test]
    fn restores_once_when_paste_unwinds() {
        let restored = Cell::new(0);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_with_shortcut_restore(
                || panic!("simulated paste panic"),
                || {
                    restored.set(restored.get() + 1);
                    Ok(())
                },
            )
        }));
        assert!(result.is_err());
        assert_eq!(restored.get(), 1);
    }
}
