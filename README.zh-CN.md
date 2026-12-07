# Cliply

[English](README.md) | [简体中文](README.zh-CN.md)

Cliply 是一个面向 Windows 的本地优先剪贴板管理器。它让剪贴板历史快速、
可搜索、可控——不需要账号，也不会把剪贴板内容发送到 Cliply 托管云服务。

状态：Beta。Cliply 是 Windows-first 项目，当前重点是稳定性、安装器验证和同步可靠性。

当前源码中的主程序与安装器均采用 CPUI 0.1.4 和 Rust 原生界面，无需 WebView2。

## 安装与使用

1. 在 Windows 10/11（x64）上，从 [GitHub Releases](https://github.com/Earl9/cliply/releases)
   下载 `Cliply_*_x64-modern-installer.exe`。
2. 运行安装器，选择安装目录，完成后启动 Cliply。
3. 复制文本或图片，按 `Ctrl + V` 打开快速粘贴面板，双击记录或按 `Enter` 粘贴回上一个应用。

默认快捷键会先打开 Cliply，再由你选择记录粘贴。可在 **设置 → 快捷键** 中更换组合键；
升级时会保留已保存的快捷键和本地历史。

## 截图

以下截图为原生 CPUI 离屏渲染，使用示例数据。

### 快速粘贴

![Cliply 快速粘贴面板](docs/assets/screenshots/cpui-quick.png)

### 快速粘贴 · 深色模式

![Cliply 深色模式](docs/assets/screenshots/cpui-quick-dark.png)

### 历史管理

![Cliply 历史管理窗口](docs/assets/screenshots/cpui-manager.png)

### 设置

![Cliply 设置](docs/assets/screenshots/cpui-settings.png)

### 安装器

![Cliply 原生安装器](docs/assets/screenshots/cpui-installer.png)

## 功能特性

**快速粘贴与历史管理**

- 快速粘贴小窗提供“最近”和“固定”视图，最多显示 100 条匹配记录，搜索覆盖完整历史
- 历史管理大窗提供类型筛选、完整详情与图片预览
- 可从标题栏切换两种模式，也可在 **设置 → 通用 → 默认窗口模式** 中选择默认入口
- 快速面板可拖动、调整大小，在鼠标所在显示器附近打开，失去焦点时自动隐藏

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
- 可设置是否保存敏感内容，以及需要忽略剪贴板活动的应用

**窗口与托盘**

- 全局快捷键呼出窗口（默认 `Ctrl + V`，可自定义）
- 窗口置顶与系统托盘菜单
- 开机自启、启动时最小化到托盘，以及暂停监听开关

**外观**

- 浅色 / 深色 / 跟随系统主题、19 套内置配色方案，强调色可自定义

**同步**

- 加密 `.cliply-sync` 同步包导入和导出
- 通过用户自有存储同步：本地文件夹、WebDAV、FTP 和 FTPS
- 可配置间隔的自动同步、可查看并可放弃的同步队列，以及四种图片同步模式
  （不同步图片、同步压缩图、同步原图、原图 + 预览）

**安装与更新**

- Windows 安装器支持安装、更新、卸载、开机自启和用户数据保留控制
- 在“关于”页一键更新：自动下载、发布者签名及 SHA-256 双重校验并启动 Modern Installer；
  更新通道可选测试版 / 稳定版，支持按天、按周自动检查或手动触发
- “关于”页内置诊断信息：版本、数据库大小、记录数量、数据与日志目录、最近错误

## 快捷键

| 快捷键 | 作用 |
| --- | --- |
| `Ctrl + V` | 打开默认窗口模式，初始为快速粘贴（全局，可配置） |
| `↑` / `↓` | 选择记录 |
| `Enter` | 粘贴所选记录 |
| `Shift + Enter` | 无格式粘贴 |
| `Ctrl + C` | 复制所选记录到剪贴板 |
| `Ctrl + P` | 固定 / 取消固定所选记录 |
| `Delete` | 删除所选记录 |
| `Ctrl + K` | 聚焦搜索框 |
| `Esc` | 逐层后退：关闭图片查看器 → 关闭右键菜单 → 清空搜索框 → 隐藏窗口 |

输入框内的编辑快捷键保持系统默认行为。
全局快捷键可在 **设置 → 快捷键** 中修改，已保存的快捷键设置保持不变。
使用默认快捷键时，`Ctrl + V` 呼出 Cliply，选择记录后按 `Enter` 粘贴到上一个应用。

## 隐私

Cliply 采用本地优先设计：

- 剪贴板历史保存在你的 Windows 本机。
- Cliply 不需要账号。
- Cliply 不提供、也不使用托管云服务保存你的剪贴板数据。
- 可随时从窗口或托盘菜单暂停监听。
- 同步包会在写入磁盘或上传到你配置的 provider 之前加密。
- 远程同步 provider 接收的是加密同步包，不是明文剪贴板历史。
- 检查更新只请求 GitHub Releases 的更新元数据，不会包含剪贴板历史、同步密码或本地数据库内容。
- Windows 下保存的 WebDAV、FTP/FTPS 登录密码使用 DPAPI 保护；连接身份变更后须重新输入密码。详见 [凭据存储与迁移](docs/privacy-and-logs.md)。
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
Installer 资产，并包含 SHA256 校验值和发布者数字签名。在“关于”页点击“立即更新”，Cliply
会自动下载更新包、用应用内公钥验签并校验 SHA-256，再以 update mode 启动 Modern Installer。
更新检查支持每天、每周自动执行，也可以手动触发。
缺失、无效或不匹配的签名会停止自动安装；旧版无签名清单不受支持，也不会降级为仅哈希校验。

安装阶段 Cliply 会暂时关闭，Modern Installer 会保留用户数据、覆盖程序文件、
更新快捷方式，并在完成后重新启动 Cliply。如果自动安装失败，请从 GitHub
Releases 下载完整的 `Cliply_*_x64-modern-installer.exe` 安装器手动更新。

## 开发

环境要求：Windows 10/11、Rust 1.89 或更新版本（MSVC 工具链）、Visual Studio C++ Build Tools
与 Windows SDK。Node.js 22 仅用于辅助脚本、发布签名和保留的旧界面参考。

克隆仓库并启动原生应用：

```powershell
git clone https://github.com/Earl9/cliply.git
cd cliply
cargo run --manifest-path src-tauri/Cargo.toml --locked
```

静态检查：

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo check --manifest-path src-tauri/Cargo.toml --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
```

执行 `cargo test` 前，请按 [CONTRIBUTING.md](CONTRIBUTING.md) 设置隔离数据目录。
该文档同时说明安装器测试所需的测试 manifest 和合成载荷；安装器测试不执行真实安装。

构建程序及原生安装器：

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build-modern-installer-app.ps1
```

主程序位于 `src-tauri/target/release/cliply.exe`；安装器位于 `apps/cliply-installer/src-tauri/target/release/cliply-modern-installer.exe`。
正式构建前需清除 `CLIPLY_INSTALLER_TEST_MANIFEST`。构建脚本只生成安装器，不运行安装器。

`npm run dev`、`npm run check`、`npm test`、`npm run build` 是对应 Cargo 命令的便捷入口；
`npm run build:installer` 调用安装器构建脚本。两处 `src-tauri` 目录沿用原路径，内部已是普通
Rust crate。`src/` 和安装器的旧 React 源码作为迁移参考保留，仅由 `legacy:*` 脚本使用。

主程序使用 `vendor/` 中的本地 CPUI 补丁，安装器使用上游 CPUI 0.1.4。
参见 [CPUI 迁移说明](docs/cpui-migration.md)、[CPUI 补丁说明](vendor/cpui/CLIPLY-PATCH.md)
和 [cpui-render 补丁说明](vendor/cpui-render/CLIPLY-PATCH.md)。

## 文档

项目文档：

- [隐私政策](PRIVACY.md)
- [安全政策](SECURITY.md)
- [更新日志](CHANGELOG.md)
- [参与贡献](CONTRIBUTING.md)
- [路线图](ROADMAP.md)
- [设计系统](DESIGN.md)

工程文档：

- [CPUI 原生迁移](docs/cpui-migration.md)
- [CPUI 验证记录](docs/cpui-validation.md)
- [快速粘贴面板](docs/quick-paste-panel.md)
- [安装器说明](docs/installer.md)
- [同步设计](docs/sync-design.md)
- [隐私和日志](docs/privacy-and-logs.md)
- [Provider 测试](docs/provider-testing.md)
- [发布检查清单](docs/release-checklist.md)
- [手工测试清单](docs/manual-test-checklist.md)
- [性能优化](docs/performance-optimization.md)

`docs/` 还保留了历史版本的手工测试清单和稳定性测试结果。

## 技术栈

- 原生界面与安装器：CPUI 0.1.4、Rust
- Windows 集成：原生窗口消息、托盘、全局快捷键、剪贴板监听
- 数据：SQLite（`rusqlite`）、本地图片文件
- 同步加密：AES-256-GCM + Argon2id 密钥派生
- 更新：Minisign 发布者签名与 SHA-256 校验

## 许可证

Cliply 使用 [MIT License](LICENSE) 授权。
随项目收录的 CPUI 库保留 Apache-2.0 许可证和相关声明。
