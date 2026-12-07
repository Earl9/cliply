# Cliply

[English](README.md) | [Simplified Chinese](README.zh-CN.md)

Cliply is a local-first clipboard manager for Windows. It keeps clipboard
history fast, searchable, and under your control — no account required, and
clipboard contents are never sent to a Cliply-hosted cloud service.

Status: Beta. Cliply is Windows-first and currently focused on stabilization,
installer validation, and sync reliability.

The current source uses a native Rust interface built with CPUI 0.1.4 for both
the app and the installer. WebView2 is not required.

## Install and Get Started

1. On Windows 10/11 (x64), download `Cliply_*_x64-modern-installer.exe` from
   [GitHub Releases](https://github.com/Earl9/cliply/releases).
2. Run the installer, choose the installation folder, and launch Cliply.
3. Copy some text or an image, press `Ctrl + V` to open the quick paste panel,
   then double-click an item or press `Enter` to paste it into the previous app.

The default shortcut opens Cliply instead of pasting immediately. Change it in
**Settings → Shortcuts** if you prefer another key combination. Existing saved
shortcuts and local history are preserved when upgrading.

## Screenshots

These are native CPUI offscreen renders with sample data.

### Quick Paste

![Cliply quick paste panel](docs/assets/screenshots/cpui-quick.png)

### Quick Paste — Dark Mode

![Cliply dark mode](docs/assets/screenshots/cpui-quick-dark.png)

### History Manager

![Cliply history manager](docs/assets/screenshots/cpui-manager.png)

### Settings

![Cliply settings](docs/assets/screenshots/cpui-settings.png)

### Installer

![Cliply native installer](docs/assets/screenshots/cpui-installer.png)

## Features

**Quick paste and history management**

- A compact quick paste panel with recent and pinned views, showing up to 100
  matching records; search queries the full history
- A history manager with type filters, full details, and image previews
- Switch modes from the title bar, or choose the default in
  **Settings → General → Default window mode**
- A draggable, resizable quick panel that opens near the pointer on the active
  monitor and hides when it loses focus

**Clipboard history**

- Text, link, code snippet, and image history
- Instant search with type filters (all, text, link, image, code, pinned),
  pinned items, and a detail preview
- Paste back to the previous app, copy with `Ctrl + C`, or paste as plain text
  with `Shift + Enter`
- Image items also carry the image file and its path, so terminals and CLI
  tools (Codex CLI, Claude Code, etc.) can paste them directly
- Image items open in a built-in viewer
- Image and HTML capture can be turned off

**Privacy and local storage**

- Clipboard history lives in a local SQLite database with a configurable size
  limit, automatic cleanup, and duplicate handling
- Capture can be paused at any time from the window or the tray menu
- Controls for sensitive content and applications whose clipboard activity
  should be ignored

**Window and tray**

- Global shortcut to open the window (default `Ctrl + V`, customizable)
- Always-on-top window and system tray menu
- Start on boot, start minimized to tray, and a switch to pause capture

**Appearance**

- Light, dark, and system-follow themes, 19 built-in color schemes, and a
  customizable accent color

**Sync**

- Encrypted `.cliply-sync` package import and export
- Sync through user-controlled storage: Local Folder, WebDAV, FTP, and FTPS
- Automatic sync with configurable intervals, an inspectable sync queue, and
  four image sync modes (skip images, compressed preview, original, original
  plus preview)

**Install and updates**

- Windows installer with install, update, uninstall, startup, and data-retention controls
- One-click in-app updates from the About tab: automatic download, publisher
  signature and SHA-256 verification, and Modern Installer launch — on the beta or stable channel,
  checked daily, weekly, or manually
- Diagnostics in the About tab: version, database size, record count, data and
  log locations, and recent errors

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl + V` | Open the preferred window mode; quick paste by default (global, customizable) |
| `↑` / `↓` | Select an item |
| `Enter` | Paste the selected item |
| `Shift + Enter` | Paste as plain text |
| `Ctrl + C` | Copy the selected item to the clipboard |
| `Ctrl + P` | Pin or unpin the selected item |
| `Delete` | Delete the selected item |
| `Ctrl + K` | Focus the search box |
| `Esc` | Step back: close the image viewer, close the context menu, clear the search box, then hide the window |

Editing shortcuts keep their native behavior inside text fields. The global shortcut can be changed in
**Settings → Shortcuts**. Existing saved shortcuts are preserved. With the default
shortcut, `Ctrl + V` opens Cliply; select an item and press `Enter` to paste it into
the previous app.

## Privacy

Cliply is local-first by design:

- Clipboard history is stored locally on your Windows machine.
- Cliply does not require an account.
- Cliply does not provide or use a hosted cloud service for your clipboard data.
- Capture can be paused at any time from the window or the tray menu.
- Sync packages are encrypted before they are written to disk or uploaded to a
  provider you configure.
- Remote sync providers receive encrypted sync packages, not plaintext
  clipboard history.
- Update checks contact GitHub Releases for update metadata and do
  not include clipboard history, sync passwords, or local database content.
- On Windows, saved WebDAV and FTP/FTPS login passwords are protected with
  DPAPI. Changing the connection identity requires entering the password again.
- Logs and diagnostics must not contain clipboard body text, sync passwords,
  provider passwords, tokens, Authorization headers, private keys, or image
  contents.

Default Windows data location:

```text
%APPDATA%\com.cliply.app\
```

For more detail, see [PRIVACY.md](PRIVACY.md) and
[docs/privacy-and-logs.md](docs/privacy-and-logs.md).

## Security

Security-sensitive areas include clipboard capture, paste behavior, sync
package encryption, remote provider authentication, diagnostics, and installer
upgrade/uninstall flows.

Please do not paste production secrets into public issues. If you discover a
security or privacy issue, follow [SECURITY.md](SECURITY.md).

## Updates

Cliply checks GitHub Releases for `latest.json`. The manifest points to the
Modern Installer asset and includes a SHA256 checksum and publisher signature. In
the About tab, "Update Now" downloads the package, verifies its signature against
the embedded public key and its SHA-256, then launches update mode. Update checks can
run automatically on a daily or weekly schedule, or be triggered manually.
Missing, invalid or mismatched signatures stop automatic installation. Older
unsigned modern manifests are unsupported; there is no hash-only fallback.

During installation, Cliply temporarily closes while Modern Installer replaces
program files, preserves user data, updates shortcuts, and starts Cliply again.
If automatic installation fails, download the full
`Cliply_*_x64-modern-installer.exe` from GitHub Releases and run it manually.

## Development

Prerequisites: Windows 10/11, Rust 1.89 or newer with the MSVC toolchain,
Visual Studio C++ Build Tools, and the Windows SDK. Node.js 22 is used only for
helper scripts, release signing, and the retained legacy interface.

Clone the repository and start the native app:

```powershell
git clone https://github.com/Earl9/cliply.git
cd cliply
cargo run --manifest-path src-tauri/Cargo.toml --locked
```

Run static checks:

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo check --manifest-path src-tauri/Cargo.toml --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
```

Before running `cargo test`, follow the isolated data-directory setup in
[CONTRIBUTING.md](CONTRIBUTING.md). That guide also covers the installer test
manifest and synthetic payload; installer tests do not perform a real install.

Build the app and the native installer:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build-modern-installer-app.ps1
```

The app is written to `src-tauri/target/release/cliply.exe`; the installer is
written to `apps/cliply-installer/src-tauri/target/release/cliply-modern-installer.exe`.
Clear `CLIPLY_INSTALLER_TEST_MANIFEST` before a release build. The build script
creates the installer without running it.

`npm run dev`, `npm run check`, `npm test`, and `npm run build` wrap the native
Cargo commands; `npm run build:installer` runs the installer build script.
Both `src-tauri` directories retain their original paths but now contain ordinary
Rust crates. The React sources in `src/` and the installer are retained as
migration references and run only through `legacy:*` scripts.

The app uses the local CPUI patches in `vendor/`; the installer uses upstream
CPUI 0.1.4. See the [migration notes](docs/cpui-migration.md) and the patch notes
for [CPUI](vendor/cpui/CLIPLY-PATCH.md) and
[cpui-render](vendor/cpui-render/CLIPLY-PATCH.md).

## Documentation

Project documents:

- [Privacy Policy](PRIVACY.md)
- [Security Policy](SECURITY.md)
- [Changelog](CHANGELOG.md)
- [Contributing Guide](CONTRIBUTING.md)
- [Roadmap](ROADMAP.md)
- [Design System](DESIGN.md)

Engineering notes:

- [CPUI Migration](docs/cpui-migration.md)
- [CPUI Validation](docs/cpui-validation.md)
- [Quick Paste Panel](docs/quick-paste-panel.md)
- [Installer Notes](docs/installer.md)
- [Sync Design](docs/sync-design.md)
- [Privacy And Logs](docs/privacy-and-logs.md)
- [Provider Testing](docs/provider-testing.md)
- [Release Checklist](docs/release-checklist.md)
- [Manual Test Checklist](docs/manual-test-checklist.md)
- [Performance Optimization](docs/performance-optimization.md)

`docs/` also keeps the manual test checklists and stabilization results of past
releases.

## Tech Stack

- Native app and installer: CPUI 0.1.4 and Rust
- Windows integration: native window messages, tray, global shortcuts, and clipboard monitoring
- Storage: SQLite via `rusqlite` and local image files
- Sync encryption: AES-256-GCM with Argon2id key derivation
- Updates: Minisign publisher signatures and SHA-256 verification

## License

Cliply is licensed under the [MIT License](LICENSE).
The vendored CPUI libraries retain their Apache-2.0 licenses and notices.
