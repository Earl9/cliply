# Installer Notes

Cliply 使用 CPUI 原生 Modern Installer；当前构建不生成 NSIS/MSI。

## Outputs

Modern installer:

```text
apps\cliply-installer\src-tauri\target\release\cliply-modern-installer.exe
GitHub Release: Cliply_0.4.1-beta.14_x64-modern-installer.exe
```

## 原生构建

主程序和安装器使用 CPUI 0.1.4 与 Rust，无需 WebView2。运行：

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build-modern-installer-app.ps1
```

脚本编译原生主程序，校验 PE 文件与压缩后的 SHA256，再替换安装载荷，最后编译安装器。无需安装前端依赖。已完成主程序发布构建时可传 `-SkipAppBuild`。

主程序：`src-tauri/target/release/cliply.exe`。安装器：`apps/cliply-installer/src-tauri/target/release/cliply-modern-installer.exe`。

`CLIPLY_INSTALLER_TEST_MANIFEST=1` 仅用于隔离测试，会使用合成载荷和非提权 manifest。发布脚本拒绝此配置。界面通过 CPUI Offscreen 测试检查；真实安装、UAC 和跨应用粘贴另行验收。

## 安装器界面

安装器采用与主程序一致的品牌图标和蓝色强调色，支持浅色、深色外观。默认窗口为 780×600，最小为 620×540；窄窗口收起左侧步骤栏，内容独立滚动，底部操作保持可见。Windows manifest 启用 PerMonitorV2，避免高 DPI 下系统缩放造成文字模糊。

安装、更新、卸载、完成和失败分别显示对应状态；更新展示版本变化与进度，卸载默认保留用户数据并继续二次确认，失败可以重试和打开日志。新版界面截图：

![CPUI 安装器](assets/screenshots/cpui-installer.png)

页面验证使用合成状态和 CPUI Offscreen，覆盖默认/最小尺寸、长路径、长错误、深色外观及滚动后按钮边界。交互测试验证安装选项、完成后启动选项、卸载确认与取消、工作中禁止关闭；不执行真实安装或卸载。

## Install Behavior

The modern installer:

- Requires administrator privileges.
- Installs the main `cliply.exe` into the selected install directory.
- Writes install information to the registry.
- Creates Start Menu shortcuts.
- Can create or remove a Desktop shortcut.
- Can create or remove a startup entry.
- Attempts to stop a running Cliply process before replacing files.
- Preserves user data during install and update.

原生发布只生成 CPUI Modern Installer、其签名和更新清单。旧版本的 NSIS 安装器仍可从历史发布中下载。 The in-app update path reads `latest.json`, downloads the
Modern Installer asset, verifies both its publisher signature and SHA256 checksum,
and launches the Modern Installer in update mode.

## Update Manifest

`latest.json` 保留现有版本、说明、时间与 `modernInstaller` 协议，由 `scripts/create-native-update-manifest.mjs` 生成：

```json
{
  "version": "0.4.1-beta.14",
  "notes": "Release notes",
  "published_at": "2026-05-10T00:00:00Z",
  "modernInstaller": {
    "version": "0.4.1-beta.14",
    "notes": "Release notes",
    "published_at": "2026-05-10T00:00:00Z",
    "name": "Cliply_0.4.1-beta.14_x64-modern-installer.exe",
    "url": "https://github.com/Earl9/cliply/releases/download/v0.4.1-beta.14/Cliply_0.4.1-beta.14_x64-modern-installer.exe",
    "sha256": "<64 hex characters>",
    "signature": "<base64 text from the modern installer .exe.sig file>"
  }
}
```

Do not put signed URLs with sensitive query parameters in the manifest. If a
future provider requires signed URLs, logs must redact query strings.

The modern EXE is signed **after staging its final bytes** with `tauri signer sign`,
using the existing `TAURI_SIGNING_PRIVATE_KEY` and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` release secrets. The workflow uploads both
the EXE and `.exe.sig`, and embeds the signature text in `modernInstaller.signature`.
The client verifies Minisign using the public key compiled from
`src-tauri/update-public-key.txt`; it never trusts a public key supplied by the manifest.
This updater signature is separate from Windows Authenticode.

**Compatibility change:** missing, invalid, wrong-key or mismatched signatures
stop automatic installation, including older unsigned modern manifests. There
is no SHA-only fallback; the UI explains the failure and offers the official
Release page. 历史版本的签名 NSIS 安装器可手动使用，不会绕过自动更新的签名校验。

Downloads use unique directories and exclusive creation. After hash and signature
verification, a session registry retains read-only file locks and non-delete-sharing
ancestor directory handles. Only the exact registered path can launch. Locks remain
held through synchronous `ShellExecuteExW` process-handle confirmation; failed
launches keep the registration for safe retry. Reparse-point paths are rejected.

All installation entry points use the same literal absolute-path validator;
relative/drive-relative paths, parent traversal and Win32 device/alias paths are
rejected. Chinese text, spaces and valid punctuation are not shell-expanded.
Uninstaller self-cleanup passes paths as environment data to a fixed PowerShell
script, checks process identity and waits for that process before literal,
nonrecursive deletion. Run its isolated dummy-process tests before release.

## In-App Update Install UX

The About tab is the primary update experience:

- Check for updates.
- Read GitHub Release `latest.json`.
- Show the release metadata.
- Show download progress in Cliply.
- Verify the downloaded Modern Installer publisher signature and SHA256.
- Show a preparation state after the installer has downloaded.
- Tell the user that Cliply will temporarily close during installation.

After signature and checksum verification, Cliply starts:

```text
cliply-modern-installer.exe --mode update --install-dir "<current install dir>" --source-version "<current>" --target-version "<latest>" --preserve-user-data --launch-after-install --parent-pid <pid>
```

Argument meanings:

- `--mode update`: run the modern update UI instead of the fresh install setup.
- `--install-dir`: overwrite the current Cliply install directory.
- `--source-version`: version currently running.
- `--target-version`: version being installed.
- `--preserve-user-data`: never delete local history or settings during update.
- `--launch-after-install`: start Cliply after a successful update.
- `--parent-pid`: wait for the launching Cliply process to exit before replacing files; terminate its process tree if graceful shutdown exceeds the limit.

Modern Installer update mode:

- Shows "正在更新 Cliply".
- Waits for the parent Cliply process to exit.
- Closes any remaining running `cliply.exe`.
- Replaces program files atomically and retries transient Windows sharing locks for up to 30 seconds.
- Preserves `%APPDATA%\com.cliply.app` and `%LOCALAPPDATA%\com.cliply.app`.
- Overwrites program files from the embedded payload.
- Updates registry information and shortcuts.
- Starts Cliply after a successful update.

当前构建不再生成 Tauri NSIS/MSI 包。

If automatic installation still fails, the update screen stops its progress
animation and offers direct actions to retry or close the installer.

## Uninstall Behavior

The uninstaller:

- Stops the running Cliply process.
- Removes program files.
- Removes shortcuts.
- Removes startup entry.
- Removes install registry entries.
- Preserves user data by default.
- Deletes local user data only when the user chooses that option.

User data locations considered for deletion:

```text
%APPDATA%\com.cliply.app
%LOCALAPPDATA%\com.cliply.app
```

## Manual Test Matrix

- [ ] Fresh default install.
- [ ] Fresh custom path install.
- [ ] Update over existing install.
- [ ] Update while Cliply is running.
- [ ] Desktop shortcut checked.
- [ ] Desktop shortcut unchecked.
- [ ] Startup checked.
- [ ] Startup unchecked.
- [ ] Uninstall preserving user data.
- [ ] Uninstall deleting user data.
- [ ] Reinstall after preserved-data uninstall.
- [ ] No visible console windows during install/uninstall.

## Release Notes

- Public release binaries should be signed when possible.
- Record SHA256 checksums for uploaded artifacts.
- Do not commit installer binaries, payload archives, or target directories.
