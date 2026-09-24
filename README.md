# Cliply

[English](README.md) | [Simplified Chinese](README.zh-CN.md)

Cliply is a local-first clipboard manager for Windows. It keeps clipboard
history fast, searchable, and under your control — no account required, and
clipboard contents are never sent to a Cliply-hosted cloud service.

Status: Beta. Cliply is Windows-first and currently focused on stabilization,
installer validation, and sync reliability.

## Screenshots

### Main Window

![Cliply main window](docs/assets/screenshots/main-light.png)

### Dark Mode

![Cliply dark mode](docs/assets/screenshots/main-dark.png)

### Settings

![Cliply settings](docs/assets/screenshots/settings-sync.png)

## Features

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

**Window and tray**

- Global shortcut to open the window (default `Ctrl + Shift + V`, customizable)
- Always-on-top window and system tray menu
- Start on boot, start minimized to tray, and a switch to pause capture

**Appearance**

- Light, dark, and system-follow themes, 13 built-in color schemes, and a
  customizable accent color

**Sync**

- Encrypted `.cliply-sync` package import and export
- Sync through user-controlled storage: Local Folder, WebDAV, FTP, and FTPS
- Automatic sync with configurable intervals, an inspectable sync queue, and
  four image sync modes (skip images, compressed preview, original, original
  plus preview)

**Install and updates**

- Windows installer with install, update, uninstall, startup, and data-retention controls
- One-click in-app updates from the About tab: automatic download, SHA-256
  verification, and Modern Installer launch — on the beta or stable channel,
  checked daily, weekly, or manually
- Diagnostics in the About tab: version, database size, record count, data and
  log locations, and recent errors

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl + Shift + V` | Open the Cliply window (global, customizable) |
| `↑` / `↓` | Select an item |
| `Enter` | Paste the selected item |
| `Shift + Enter` | Paste as plain text |
| `Ctrl + C` | Copy the selected item to the clipboard |
| `Ctrl + P` | Pin or unpin the selected item |
| `Delete` | Delete the selected item |
| `Ctrl + K` | Focus the search box |
| `Esc` | Step back: close the image viewer, close the context menu, clear the search box, then hide the window |

`Ctrl + C` keeps the native behavior while you are typing in a field or have
text selected on the page. The global shortcut can be changed in
**Settings → Shortcuts**.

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
Modern Installer asset and includes a SHA256 checksum. In the About tab, one
click on "Update Now" downloads the update package, verifies its SHA-256
checksum, and launches the Modern Installer in update mode. Update checks can
run automatically on a daily or weekly schedule, or be triggered manually.

During installation, Cliply temporarily closes while Modern Installer replaces
program files, preserves user data, updates shortcuts, and starts Cliply again.
If automatic installation fails, download the full
`Cliply_*_x64-modern-installer.exe` from GitHub Releases and run it manually.

## Development

Prerequisites: Windows 10/11, the latest Node.js 22 LTS release, and the current
stable Rust release with the MSVC toolchain.

Clone the repository:

```powershell
git clone https://github.com/Earl9/cliply.git
cd cliply
```

Install dependencies:

```powershell
npm install
```

Run the desktop app in development:

```powershell
npm run tauri dev
```

Checks (these are the commands CI runs):

| Command | Purpose |
| --- | --- |
| `npm run typecheck` | TypeScript type-check (`npm run lint` is an alias) |
| `npm run test` | Frontend tests (Vitest + Testing Library) |
| `npm run build` | Type-check and build the frontend bundle |
| `cargo fmt --manifest-path .\src-tauri\Cargo.toml -- --check` | Rust formatting |
| `cargo check --manifest-path .\src-tauri\Cargo.toml` | Rust compile check |
| `cargo test --manifest-path .\src-tauri\Cargo.toml` | Rust tests |

Build the modern installer (the NSIS fallback installer can be built with
`npm run build:tauri-nsis`):

```powershell
npm run build:modern-installer
```

The modern installer is a second Tauri app under `apps/cliply-installer` with
its own dependencies, so run `npm install` in that directory once before
building it. Other scripts: `npm run dev` (frontend only), `npm run preview`,
`npm run build:installer` (NSIS-based installer), and `npm run build:msi`.

## Documentation

Project documents:

- [Privacy Policy](PRIVACY.md)
- [Security Policy](SECURITY.md)
- [Changelog](CHANGELOG.md)
- [Contributing Guide](CONTRIBUTING.md)
- [Roadmap](ROADMAP.md)
- [Design System](DESIGN.md)

Engineering notes:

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

- Desktop shell: Tauri v2
- Frontend: React 19, TypeScript, Vite, Tailwind CSS v4, `lucide-react` icons
- Backend: Rust
- Storage: SQLite via `rusqlite`
- Sync crypto: AES-256-GCM with Argon2id key derivation
- Installer: Tauri app-based modern installer plus NSIS fallback

## License

Cliply is licensed under the [MIT License](LICENSE).
