# Cliply

[English](README.md) | [简体中文](README.zh-CN.md)

Cliply 是一个面向 Windows 的本地优先剪贴板管理器。它让剪贴板历史快速、
可搜索、可控——不需要账号，也不会把剪贴板内容发送到 Cliply 托管云服务。

状态：Beta。Cliply 是 Windows-first 项目，当前重点是稳定性、安装器验证和同步可靠性。

## 截图

### 主窗口

![Cliply 主窗口](docs/assets/screenshots/main-light.png)

### 深色模式

![Cliply 深色模式](docs/assets/screenshots/main-dark.png)

### 设置

![Cliply 设置](docs/assets/screenshots/settings-sync.png)

## 功能特性

**剪贴板历史**

- 支持文本、链接、代码片段和图片历史
- 即时搜索、类型筛选（全部、文本、链接、图片、代码、固定）、固定和详情预览
- 粘贴回上一个应用、`Ctrl + C` 复制、`Shift + Enter` 无格式粘贴
- 图片条目同时附带图片文件和路径，终端和 CLI 工具（Codex CLI、Claude Code
  等）可以直接粘贴使用
- 图片条目可在内置查看器中打开
- 可关闭图片与 HTML 富文本的保存

**隐私与本地存储**

- 剪贴板历史存放在本地 SQLite 数据库，可设置最大条数、自动清理天数和重复内容处理
- 可随时从窗口或托盘菜单暂停监听

**窗口与托盘**

- 全局快捷键呼出窗口（默认 `Ctrl + Shift + V`，可自定义）
- 窗口置顶与系统托盘菜单
- 开机自启、启动时最小化到托盘，以及暂停监听开关

**外观**

- 浅色 / 深色 / 跟随系统主题、13 套内置配色方案，强调色可自定义

**同步**

- 加密 `.cliply-sync` 同步包导入和导出
- 通过用户自有存储同步：本地文件夹、WebDAV、FTP 和 FTPS
- 可配置间隔的自动同步、可查看并可放弃的同步队列，以及四种图片同步模式
  （不同步图片、同步压缩图、同步原图、原图 + 预览）

**安装与更新**

- Windows 安装器支持安装、更新、卸载、开机自启和用户数据保留控制
- 在“关于”页一键更新：自动下载、SHA-256 校验并启动 Modern Installer；
  更新通道可选测试版 / 稳定版，支持按天、按周自动检查或手动触发
- “关于”页内置诊断信息：版本、数据库大小、记录数量、数据与日志目录、最近错误

## 快捷键

| 快捷键 | 作用 |
| --- | --- |
| `Ctrl + Shift + V` | 打开 Cliply 主窗口（全局，可配置） |
| `↑` / `↓` | 选择记录 |
| `Enter` | 粘贴所选记录 |
| `Shift + Enter` | 无格式粘贴 |
| `Ctrl + C` | 复制所选记录到剪贴板 |
| `Ctrl + P` | 固定 / 取消固定所选记录 |
| `Delete` | 删除所选记录 |
| `Ctrl + K` | 聚焦搜索框 |
| `Esc` | 逐层后退：关闭图片查看器 → 关闭右键菜单 → 清空搜索框 → 隐藏窗口 |

在输入框内输入或页面上有选中文本时，`Ctrl + C` 保持系统默认行为。
全局快捷键可在 **设置 → 快捷键** 中修改。

## 隐私

Cliply 采用本地优先设计：

- 剪贴板历史保存在你的 Windows 本机。
- Cliply 不需要账号。
- Cliply 不提供、也不使用托管云服务保存你的剪贴板数据。
- 可随时从窗口或托盘菜单暂停监听。
- 同步包会在写入磁盘或上传到你配置的 provider 之前加密。
- 远程同步 provider 接收的是加密同步包，不是明文剪贴板历史。
- 检查更新只请求 GitHub Releases 的更新元数据，不会包含剪贴板历史、同步密码或本地数据库内容。
- 日志和诊断信息不得包含剪贴板正文、同步密码、provider 密码、token、
  Authorization header、private key 或图片内容。

默认 Windows 数据位置：

```text
%APPDATA%\com.cliply.app\
```

更多信息见 [PRIVACY.md](PRIVACY.md) 和
[docs/privacy-and-logs.md](docs/privacy-and-logs.md)。

## 安全

安全敏感区域包括剪贴板捕获、粘贴行为、同步包加密、远程 provider 认证、
诊断信息和安装器升级/卸载流程。

请不要在公开 issue 中粘贴生产密钥或敏感剪贴板内容。若发现安全或隐私问题，
请按照 [SECURITY.md](SECURITY.md) 处理。

## 更新

Cliply 会从 GitHub Releases 获取 `latest.json`。该清单指向 Modern
Installer 资产，并包含 SHA256 校验值。在“关于”页点击“立即更新”，Cliply
会自动下载更新包、校验 SHA-256，并以 update mode 启动 Modern Installer。
更新检查支持每天、每周自动执行，也可以手动触发。

安装阶段 Cliply 会暂时关闭，Modern Installer 会保留用户数据、覆盖程序文件、
更新快捷方式，并在完成后重新启动 Cliply。如果自动安装失败，请从 GitHub
Releases 下载完整的 `Cliply_*_x64-modern-installer.exe` 安装器手动更新。

## 开发

环境要求：Windows 10/11、Node.js 22 LTS 最新补丁版本、Rust 当前稳定版
（MSVC 工具链）。

克隆仓库：

```powershell
git clone https://github.com/Earl9/cliply.git
cd cliply
```

安装依赖：

```powershell
npm install
```

运行桌面应用开发模式：

```powershell
npm run tauri dev
```

检查命令（与 CI 使用的命令一致）：

| 命令 | 用途 |
| --- | --- |
| `npm run typecheck` | TypeScript 类型检查（`npm run lint` 是它的别名） |
| `npm run test` | 前端测试（Vitest + Testing Library） |
| `npm run build` | 类型检查并构建前端产物 |
| `cargo fmt --manifest-path .\src-tauri\Cargo.toml -- --check` | Rust 格式检查 |
| `cargo check --manifest-path .\src-tauri\Cargo.toml` | Rust 编译检查 |
| `cargo test --manifest-path .\src-tauri\Cargo.toml` | Rust 测试 |

构建现代安装器（NSIS 备用安装器可使用 `npm run build:tauri-nsis`）：

```powershell
npm run build:modern-installer
```

现代安装器是 `apps/cliply-installer` 下的第二个 Tauri 应用，依赖独立，
首次构建前需要在该目录里执行一次 `npm install`。其他脚本：`npm run dev`
（仅前端）、`npm run preview`、`npm run build:installer`（NSIS 系安装器）、
`npm run build:msi`。

## 文档

项目文档：

- [隐私政策](PRIVACY.md)
- [安全政策](SECURITY.md)
- [更新日志](CHANGELOG.md)
- [参与贡献](CONTRIBUTING.md)
- [路线图](ROADMAP.md)
- [设计系统](DESIGN.md)

工程文档：

- [安装器说明](docs/installer.md)
- [同步设计](docs/sync-design.md)
- [隐私和日志](docs/privacy-and-logs.md)
- [Provider 测试](docs/provider-testing.md)
- [发布检查清单](docs/release-checklist.md)
- [手工测试清单](docs/manual-test-checklist.md)
- [性能优化](docs/performance-optimization.md)

`docs/` 还保留了历史版本的手工测试清单和稳定性测试结果。

## 技术栈

- 桌面外壳：Tauri v2
- 前端：React 19、TypeScript、Vite、Tailwind CSS v4，图标库 `lucide-react`
- 后端：Rust
- 存储：SQLite via `rusqlite`
- 同步加密：AES-256-GCM + Argon2id 密钥派生
- 安装器：Tauri 应用式现代安装器，另有 NSIS 备用安装器

## 许可证

Cliply 使用 [MIT License](LICENSE) 授权。
