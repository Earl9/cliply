# Release Checklist

Use this checklist for GitHub releases and beta builds.

## Pre-Release

- [ ] Confirm the release version in:
  - `package.json`
  - `package-lock.json`
  - `src-tauri/Cargo.toml`
  - `apps/cliply-installer/package.json`
  - `apps/cliply-installer/src-tauri/Cargo.toml`
- [ ] Update `CHANGELOG.md`.
- [ ] Update README release status.
- [ ] Update docs/manual-test-checklist.md results or stabilization report.
- [ ] Confirm no generated artifacts are staged.
- [ ] Confirm no local databases, logs, sync packages, certificates, or secrets are staged.

## 自动检查

按 CONTRIBUTING.md 先设置隔离目录，再执行主程序和安装器测试。安装器测试必须使用 `CLIPLY_INSTALLER_TEST_MANIFEST=1`。

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
node --test scripts/create-native-update-manifest.test.mjs
```

正式构建前清除测试 manifest 环境变量，运行 `scripts/build-modern-installer-app.ps1`。检查 CPUI 离屏截图和 Windows 实际窗口，并确认主程序与安装器 Cargo 版本、package.json 与发布标签一致。

## Manual Checks

- [ ] Clipboard core workflows pass.
- [ ] Paste workflows pass.
- [ ] Sync package import/export pass.
- [ ] WebDAV pass/fail paths pass.
- [ ] FTP pass/fail paths pass.
- [ ] FTPS pass/fail paths pass.
- [ ] About > Update shows current version, channel, last checked time, and manual check status.
- [ ] Current version lower than GitHub `latest.json` discovers an update.
- [ ] Current version equal to GitHub `latest.json` shows "already up to date".
- [ ] Network failure shows an inline update error.
- [ ] Update available state shows version, published time, and release notes.
- [ ] Installing an update warns that Cliply may temporarily close.
- [ ] `latest.json` contains `modernInstaller.version`, `notes`, `published_at`, `url`, `sha256` and the mandatory `signature` text from the final modern EXE's `.sig`.
- [ ] Update downloads `Cliply_*_x64-modern-installer.exe` to the temp update directory.
- [ ] Download progress displays normally.
- [ ] Download completion verifies publisher signature with the embedded updater public key AND SHA256 before enabling installation.
- [ ] SHA256 mismatch deletes the temporary installer and shows "更新包校验失败".
- [ ] Missing/invalid/wrong-key signatures and tampered packages stop automatic installation; old unsigned manifests display an explicit compatibility error. No SHA-only fallback.
- [ ] After both checks succeed, Cliply launches only this session's verified download with `--mode update`, `--install-dir`, `--source-version`, `--target-version`, `--preserve-user-data`, `--launch-after-install`, and `--parent-pid`.
- [ ] Windows isolated tests confirm file/ancestor replacement is denied until process creation and launch failure retains safe retry; manually check genuine UAC success/cancellation in a release test environment.
- [ ] Cliply exits after launching Modern Installer.
- [ ] Modern Installer update mode shows "正在更新 Cliply".
- [ ] Modern Installer closes the running Cliply process, preserves user data, overwrites program files, updates shortcuts, and relaunches Cliply.
- [ ] Modern Installer failure shows an error and offers log directory / Release page actions.
- [ ] Automatic install failure in Cliply shows the GitHub Release fallback and logs `update_install_failed`.
- [ ] Release contains `latest.json`, `Cliply_*_x64-modern-installer.exe` and its matching `.exe.sig`, plus the existing signed NSIS assets.
- [ ] Release notes tell users to download the modern installer and treat NSIS setup as fallback.
- [ ] Release is not marked as a GitHub Pre-release while the updater endpoint uses `/releases/latest/download/latest.json`.
- [ ] Update flow never forces updates, silently installs in the background, uses a custom update server, skips SHA256 verification, accepts unsigned updates, or lets Cliply directly replace the exe.
- [ ] Installer matrix passes.
- [ ] Logs and diagnostics are redacted.
- [ ] DPI and multi-monitor smoke tests pass.

## Artifacts

Expected local artifacts:

```text
apps\cliply-installer\src-tauri\target\release\cliply-modern-installer.exe
release-assets\Cliply_0.4.1-beta.14_x64-modern-installer.exe
release-assets\Cliply_0.4.1-beta.14_x64-modern-installer.exe.sig
release-assets\latest.json
```

For each release artifact:

- [ ] Record SHA256 checksum.
- [ ] Verify the modern EXE signature with the configured updater public key after all binary modifications; confirm `.sig` and manifest bytes match. This is separate from Authenticode.
- [ ] Confirm Authenticode signature status.
- [ ] Run a smoke install on Windows.
- [ ] Upload only final release artifacts to GitHub Releases.

## GitHub Release Notes

Include:

- Version
- Release date
- Highlights
- Known manual validation status
- Checksums
- Installation notes
- Privacy/security notes
- Upgrade notes

## Final Gate

- [ ] No P0 release blockers remain.
- [ ] P1 issues are fixed or documented.
- [ ] Maintainer has approved release.
