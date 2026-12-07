use super::command_error;
use crate::models::update::{
    LaunchModernUpdateInstallerRequest, ModernUpdateDownloadRequest, ModernUpdateDownloadResult,
};
use crate::runtime::AppContext;
use crate::services::update_service::{
    download_modern_update_installer_inner, launch_verified_modern_installer, open_url,
    sanitize_log_value, update_manifest_agent, validate_install_dir,
};
use crate::{logger, platform};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

const CLIPLY_GITHUB_PAGE_URL: &str = "https://github.com/Earl9/cliply";
const CLIPLY_RELEASE_PAGE_URL: &str = "https://github.com/Earl9/cliply/releases/latest";
const CLIPLY_UPDATE_MANIFEST_URL: &str =
    "https://github.com/Earl9/cliply/releases/latest/download/latest.json";
const UPDATE_EXIT_GRACE_PERIOD: Duration = Duration::from_secs(4);

pub fn get_current_install_dir(app: AppContext) -> Result<String, String> {
    if let Some(install_dir) = platform::read_install_dir_from_registry() {
        let install_dir = validate_install_dir(&install_dir)?;
        logger::info(&app, "command.get_current_install_dir", "source=registry");
        return Ok(install_dir.to_string_lossy().into_owned());
    }

    let current_exe = std::env::current_exe()
        .map_err(|error| command_error(&app, "get_current_install_dir.current_exe", error))?;
    let install_dir = current_exe
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| command_error(&app, "get_current_install_dir.parent", "安装目录不可用"))?;
    logger::info(
        &app,
        "command.get_current_install_dir",
        "source=current_exe",
    );
    let install_dir = validate_install_dir(&install_dir.to_string_lossy())?;
    Ok(install_dir.to_string_lossy().into_owned())
}

pub fn fetch_cliply_update_manifest(app: AppContext) -> Result<serde_json::Value, String> {
    logger::info(
        &app,
        "update_check_started",
        "source=github_latest_manifest",
    );

    let response = match update_manifest_agent()
        .get(CLIPLY_UPDATE_MANIFEST_URL)
        .set("Accept", "application/json")
        .set("Cache-Control", "no-cache")
        .set("Pragma", "no-cache")
        .call()
    {
        Ok(response) => response,
        Err(error) => {
            logger::error(
                &app,
                "update_check_failed",
                format!(
                    "kind=network error={}",
                    sanitize_log_value(&error.to_string())
                ),
            );
            return Err("无法检查更新。请检查网络连接后重试。".to_string());
        }
    };

    let mut body = String::new();
    if let Err(error) = response.into_reader().read_to_string(&mut body) {
        logger::error(
            &app,
            "update_check_failed",
            format!("kind=read error={}", sanitize_log_value(&error.to_string())),
        );
        return Err("无法读取更新清单。请稍后重试。".to_string());
    }

    let manifest = match serde_json::from_str::<serde_json::Value>(&body) {
        Ok(manifest) => manifest,
        Err(error) => {
            logger::error(
                &app,
                "update_check_failed",
                format!(
                    "kind=parse error={}",
                    sanitize_log_value(&error.to_string())
                ),
            );
            return Err("更新清单格式无效。请稍后重试。".to_string());
        }
    };

    logger::info(
        &app,
        "update_check_success",
        "source=github_latest_manifest",
    );
    Ok(manifest)
}

pub fn download_modern_update_installer(
    app: AppContext,
    request: ModernUpdateDownloadRequest,
) -> Result<ModernUpdateDownloadResult, String> {
    logger::info(
        &app,
        "update_modern_installer_download_started",
        "asset=modern-installer",
    );
    let result = download_modern_update_installer_inner(&app, request)
        .map_err(|error| command_error(&app, "download_modern_update_installer", error))?;
    logger::info(
        &app,
        "update_modern_installer_download_success",
        format!(
            "size_bytes={} sha256={}",
            result.size_bytes,
            sanitize_log_value(&result.sha256)
        ),
    );
    Ok(result)
}

pub fn launch_modern_update_installer(
    app: AppContext,
    request: LaunchModernUpdateInstallerRequest,
) -> Result<(), String> {
    let installer_path = PathBuf::from(&request.installer_path);
    let install_dir = validate_install_dir(&request.install_dir)?;

    let current_pid = std::process::id();
    let args = vec![
        "--mode".to_string(),
        "update".to_string(),
        "--install-dir".to_string(),
        install_dir.to_string_lossy().into_owned(),
        "--source-version".to_string(),
        request.source_version.clone(),
        "--target-version".to_string(),
        request.target_version.clone(),
        "--preserve-user-data".to_string(),
        "--launch-after-install".to_string(),
        "--parent-pid".to_string(),
        current_pid.to_string(),
    ];
    let safe_source_version = sanitize_log_value(&request.source_version);
    let safe_target_version = sanitize_log_value(&request.target_version);
    launch_verified_modern_installer(&installer_path, &args)
        .map_err(|error| command_error(&app, "launch_modern_update_installer.spawn", error))?;

    logger::info(
        &app,
        "update_modern_installer_launched",
        format!(
            "source_version={} target_version={}",
            safe_source_version, safe_target_version
        ),
    );

    arm_update_exit_watchdog();
    app.publish(crate::runtime::AppEvent::Action(
        crate::runtime::UiAction::Quit,
    ));
    Ok(())
}

fn arm_update_exit_watchdog() {
    let _ = std::thread::Builder::new()
        .name("cliply-update-exit".to_string())
        .spawn(|| {
            std::thread::sleep(UPDATE_EXIT_GRACE_PERIOD);
            std::process::exit(0);
        });
}

pub fn open_cliply_release_page(app: AppContext) -> Result<(), String> {
    open_url(CLIPLY_RELEASE_PAGE_URL)
        .map_err(|error| command_error(&app, "open_cliply_release_page.open", error))?;
    logger::info(&app, "command.open_cliply_release_page", "ok");
    Ok(())
}

pub fn open_cliply_github_page(app: AppContext) -> Result<(), String> {
    open_url(CLIPLY_GITHUB_PAGE_URL)
        .map_err(|error| command_error(&app, "open_cliply_github_page.open", error))?;
    logger::info(&app, "command.open_cliply_github_page", "ok");
    Ok(())
}

pub fn log_update_install_failed(app: AppContext, version: String) -> Result<(), String> {
    logger::error(
        &app,
        "update_install_failed",
        format!("version={}", sanitize_log_value(&version)),
    );
    Ok(())
}
