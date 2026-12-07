# Contributing To Cliply

Thanks for your interest in Cliply. The project is currently preparing for a
beta release, so changes should stay focused on stability, tests, security,
performance, documentation, and release readiness.

## 原生开发与验证

环境要求：Windows 10/11、Rust 1.89 或更新版本（MSVC 工具链）、Visual Studio C++ Build Tools 与 Windows SDK。主程序和安装器均使用 [CPUI 0.1.4](https://github.com/DEEIX-AI/cpui)，无需 WebView2 或前端开发服务器。Node.js 22 仅用于辅助脚本、发布签名和保留的旧界面参考。

```powershell
cargo run --manifest-path src-tauri/Cargo.toml
cargo check --manifest-path src-tauri/Cargo.toml --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

构建程序及原生安装器：

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build-modern-installer-app.ps1
```

主程序位于 `src-tauri/target/release/cliply.exe`；安装器位于 `apps/cliply-installer/src-tauri/target/release/cliply-modern-installer.exe`。

`npm run dev`、`npm run check`、`npm test`、`npm run build` 是对应 Cargo 命令的便捷入口。`src/` 和安装器的旧 React 源码作为迁移参考保留，只能通过 `legacy:*` 脚本单独查看，不参与原生构建。两处 `src-tauri` 目录沿用原路径，内部已是普通 Rust crate。参见 [CPUI 迁移说明](docs/cpui-migration.md)。

安装器测试使用非提权 manifest 和合成载荷，不执行真实安装：

```powershell
$env:CLIPLY_INSTALLER_TEST_MANIFEST = '1'
node scripts/prepare-installer-test-payload.mjs
cargo clippy --manifest-path apps/cliply-installer/src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path apps/cliply-installer/src-tauri/Cargo.toml --locked
Remove-Item Env:\CLIPLY_INSTALLER_TEST_MANIFEST
```

测试载荷不会覆盖已有发布载荷；生产构建必须清除测试环境变量。通过 `CLIPLY_PREVIEW_DIR` 可以让原生离屏测试保存界面图像，测试不读取真实剪贴板、不修改启动项。

Before filesystem tests, isolate temporary and application data directories:

```powershell
$testRoot = Join-Path $env:TEMP ("cliply-checks-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path "$testRoot\temp", "$testRoot\roaming", "$testRoot\local" | Out-Null
$env:TEMP = "$testRoot\temp"
$env:TMP = $env:TEMP
$env:APPDATA = "$testRoot\roaming"
$env:LOCALAPPDATA = "$testRoot\local"
```

Use a dedicated shell so these overrides do not leak into normal app use. Tests
use synthetic databases, provider data and non-elevated dummy processes; do not
run real install/uninstall/update commands during regression checks. Windows Rust
checks require MSVC C++ build tools and a Windows SDK. A Git Bash `link.exe` is
**not** the MSVC linker; report missing prerequisites instead of claiming tests
passed. Never run `cargo clean` or delete pre-existing payloads to fix this.

If a project-local toolchain has been provisioned under `.tools/windows-build`,
activate it in a dedicated PowerShell session with
`. .\.tools\windows-build\env.ps1`. This changes only the current process environment,
not system PATH. The local `validate.ps1` wrapper supports `-Project main|installer`
and `-Check fmt|check|test|clippy`, isolates application/test data, and enables the
installer test manifest. Tool archives and logs stay locally ignored; see
`docs/repair-validation-2026-11-05.md` for the verified setup and results.

Modern update regression fixtures contain only nonproduction public keys and an
inert signed test executable. See `src-tauri/src/services/update_service/fixture.md`
and `docs/installer.md`; do not generate tests with production signing secrets.

## Pull Request Guidelines

- Keep changes focused and small.
- Do not include generated build outputs.
- Do not include local runtime data, logs, databases, sync packages, secrets, or certificates.
- Add tests for backend behavior when possible.
- Update docs when behavior changes.
- For UI changes, include screenshots or a concise before/after description.
- For sync, logging, installer, or clipboard changes, describe privacy and rollback considerations.

## Commit Style

Use short imperative commit messages, for example:

```text
Fix remote sync password redaction
Update release checklist
```

## Stability Phase Rules

During `v0.4.1-beta` stabilization:

- Do not add new product features unless explicitly approved.
- Prefer tests and fixes over refactors.
- Keep logging free of clipboard body text, passwords, tokens, Authorization headers, and private keys.
- Treat installer, sync, paste, and local data retention changes as high risk.

## 发布检查

先完成上面的隔离验证，再执行 `scripts/build-modern-installer-app.ps1`。正式发布使用现有 Minisign 私钥签署最终 EXE，由 `scripts/create-native-update-manifest.mjs` 生成与字节对应的清单。参见 [发布清单](docs/release-checklist.md)。

只在需要检查迁移参考时运行 `npm run legacy:lint`、`npm run legacy:typecheck` 和 `npm run legacy:test`；这些结果不能代替原生界面验证。
