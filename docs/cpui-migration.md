# CPUI 原生迁移

主程序与安装器均改为 CPUI 0.1.4 原生 Rust 界面。窗口渲染不再经过 Tauri、WebView2、React 或 IPC 序列化。

当前版本对应上游 [`v0.1.4`](https://github.com/DEEIX-AI/cpui/releases/tag/v0.1.4)，提交 `ab9f1504a087748611b6c0405467c4d383aa3cce`。主程序保留居中弹窗尺寸、输入法 Esc、点状图标绘制修复及 Acrylic 子窗口适配；透明帧、文本排版和增量绘制使用新版上游实现。具体差异与包校验值见两个 `vendor/*/CLIPLY-PATCH.md`。

## 代码入口

| 位置 | 职责 |
| --- | --- |
| `src-tauri/src/lib.rs` | 初始化数据库、托盘、快捷键、监听器与 CPUI 生命周期 |
| `src-tauri/src/runtime.rs` | 应用数据路径、类型化事件和桌面宿主接口 |
| `src-tauri/src/desktop.rs` | 独立 Windows 消息循环中的托盘与全局快捷键 |
| `src-tauri/src/native_window.rs` | 单实例、面板位置、多显示器 DPI、置顶与隐藏 |
| `src-tauri/src/native_app/` | 搜索、虚拟列表、详情、图片、设置、同步和更新界面 |
| `src-tauri/src/commands/` | Rust 界面直接调用的业务入口 |
| `apps/cliply-installer/src-tauri/src/app.rs` | 安装、更新、卸载、进度与失败恢复界面 |
| `apps/cliply-installer/src-tauri/src/window.rs` | 首帧显示前按鼠标所在显示器工作区居中 |
| `scripts/build-modern-installer-app.ps1` | 编译主程序、校验并压缩载荷、编译安装器 |

旧 React 源码、Tauri 配置与未编译的旧命令文件暂时保留，保护迁移前工作区中的修改与行为参考。默认脚本和 CI 已切到 Cargo；只有 `legacy:*` 脚本会读取旧界面。`@tauri-apps/cli` 目前仅作为发布时的 Minisign 签名工具，客户端更新公钥独立保存在 `src-tauri/update-public-key.txt`。

## 数据与行为兼容

- 继续使用 `%APPDATA%\com.cliply.app` 下原有数据库、图片、设置与同步状态。没有新增数据库迁移，也不会自动转换或删除用户数据。
- 新安装默认用 `Alt+V` 唤起快速粘贴或历史管理，升级沿用已保存的快捷键。粘贴时恢复目标窗口；若用户将唤起键设为 `Ctrl+V`，发送粘贴按键前会临时注销该快捷键，发送后恢复。
- 快速面板最多读取 100 条摘要；管理窗口按类型筛选并加载详情。列表使用 CPUI 虚拟列表，搜索请求合并，旧查询和旧详情结果不会覆盖新选择。
- 数据库、图片解码、同步、更新下载在后台执行，通过 CPUI waker 请求重绘。图片缩略图缓存有容量限制，解码有内存上限。
- 保留 19 套原有配色、系统强调色、敏感内容与忽略应用设置、开机启动和托盘状态。
- 保留本地目录、WebDAV、FTP/FTPS、加密同步包、图片策略、自动同步和 DPAPI 凭据保护。SFTP、S3 没有新增实现。
- 保留现代安装器协议、安装路径验证、原子替换、用户数据保留、自清理和日志行为。更新仅允许启动已完成 SHA256 与发布者签名校验并锁定的安装器。

## 开发和构建

需要 Windows 10/11、Rust 1.89+ MSVC、C++ Build Tools 与 Windows SDK。

```powershell
cargo run --manifest-path src-tauri/Cargo.toml
cargo check --manifest-path src-tauri/Cargo.toml --locked
powershell -ExecutionPolicy Bypass -File scripts/build-modern-installer-app.ps1
```

主程序产物为 `src-tauri/target/release/cliply.exe`，安装器产物为 `apps/cliply-installer/src-tauri/target/release/cliply-modern-installer.exe`。构建安装器不会运行它。正式构建必须清除 `CLIPLY_INSTALLER_TEST_MANIFEST`；脚本会拒绝使用测试 manifest 生成发布安装器。

## 验证边界

原生测试覆盖搜索输入、列表选择、弹层键盘隔离、主题数据、更新清单验证以及离屏界面渲染。原有 Rust 测试继续覆盖查询、同步、签名、路径验证与安装文件处理。安装器界面测试使用合成状态，不读真实安装配置、不写注册表，也不执行安装或卸载。

```powershell
$env:CLIPLY_PREVIEW_DIR = "$PWD/.tools/cpui-migration/previews"
cargo test --manifest-path src-tauri/Cargo.toml native_app --locked
$env:CLIPLY_INSTALLER_TEST_MANIFEST = '1'
node scripts/prepare-installer-test-payload.mjs
cargo test --manifest-path apps/cliply-installer/src-tauri/Cargo.toml --locked
```

离屏图像不包含 Windows 标题栏，也不能代替真实窗口的多显示器、中文输入法、跨应用粘贴、托盘交互和 UAC 安装验收。正式安装、真实同步服务联调和发布仍需在专用环境中执行。
