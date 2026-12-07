# Cliply 修复与安全加固验收记录（2026-11-05）

## 最终结论

按 `.pi/goal/完成-cliply-审查问题修复-安全加固与回归验证-20261105-0758.md` 实施。
用户后续授权补齐缺失环境，并指定放在项目目录、不安装到 C 盘。

**已在 `E:/Cliply/.tools/windows-build` 部署项目本地 MSVC/Windows SDK，解除上一轮环境阻挡。合同要求的本地检查全部通过，12 条本地验收均满足。** 真正发布、生产密钥可用性、真实 UAC 和安装/卸载仍未执行，不在本轮结果中推定成立。

本轮保留原有未提交实现，在其上补齐调用链、回归及文档，不将已有代码冒充从零实现。没有改版本、提交、推送、发布、修改 `.pi/` 或生产公钥；没有访问真实剪贴板数据库或 provider 凭据，没有真实远端同步或安装/卸载/UAC 更新。既有 payload、dist 和构建缓存保留。

## 工具链部署

- 安装位置：`E:/Cliply/.tools/windows-build`，使用微软官方归档直接解压，不运行 Visual Studio Installer/MSI，不更改系统 PATH 或注册表，不向 C 盘安装工具。
- MSVC：14.44 工具集（目录 `14.44.35207`，编译器包 `14.44.35229`）。
- SDK：微软 NuGet `Microsoft.Windows.SDK.CPP` / `Microsoft.Windows.SDK.CPP.x64`，包版本 `10.0.26100.7705`，SDK 目录 `10.0.26100.0`。
- MSVC 各归档 SHA-256 与包清单匹配。`cl.exe`、`link.exe`、`lib.exe`、SDK `rc.exe`、`mt.exe` 均通过微软 Authenticode 校验；SDK 归档完整性检查通过。
- 上游 VS 渠道索引与实际清单哈希/大小不一致，清单只用于定位包；逐包哈希与工具签名另行检查。SDK SHA-512 sidecar 返回 404，未声称校验该 sidecar。详细来源及限制保存在本地 `.tools/windows-build/README.md` 和 `packages/msvc-inventory.json`。
- 最小 Rust 程序成功编译、链接并运行，实际 linker 指向项目内 MSVC。
- `.git/info/exclude` 仅本地忽略 `/.tools/windows-build/`，工具/包/日志不会进入正常 Git 改动；未修改项目共享忽略规则。
- 用户指定项目目录之前，曾在 D 盘下载约 95 KB 索引文件，未安装工具；没有擅自删除该目录。

使用入口（项目根目录的独立 PowerShell 窗口）：

```powershell
. .\.tools\windows-build\env.ps1
# 仅修改本进程环境，关闭窗口即恢复；不持久更改系统变量。
cargo check --manifest-path .\src-tauri\Cargo.toml --locked

# 隔离测试、日志与安装器测试 manifest：
powershell -NoProfile -ExecutionPolicy Bypass -File .tools/windows-build/validate.ps1 -Project main -Check test
powershell -NoProfile -ExecutionPolicy Bypass -File .tools/windows-build/validate.ps1 -Project installer -Check test
```

`Check` 支持 `fmt`、`check`、`test`、`clippy`。

## 隔离与实际检查结果

本轮 `TEMP`、`TMP`、`APPDATA`、`LOCALAPPDATA` 均指向项目内 `.tools/windows-build/validation` 的专用目录。所有程序/数据库/图片/provider 测试使用合成数据。前端构建输出为该目录下新建的 `frontend-main`、`frontend-installer`，不覆盖既有 `dist`。

测试自身仅清理本轮生成的合成文件/专属目录；自清理测试先等待指定假卸载器进程退出，再删除其假 EXE，检查邻居哨兵保留。未删除历史临时目录、既有缓存、载荷或用户文件。上一轮 scratch 证据仍保留。

| 指定检查 | 主程序 | 安装器/补充证据 |
|---|---|---|
| `npm run lint` | **通过** | 同一命令覆盖安装器前端，0 warning；两前端 Hooks 内存反例均触发 error |
| `npm run typecheck` | **通过** | 独立 TypeScript 检查保留；安装器构建也执行其类型检查 |
| `npm test` | **通过：13 文件、73 项测试** | 含 27 项交互/详情、7 项更新前端、8 项签名夹具/工作流测试 |
| 前端 `build -- --outDir <isolated>` | **通过** | **通过**；未运行真实应用/安装器 |
| `cargo fmt -- --check` | **通过** | **通过** |
| `cargo check --locked` | **通过** | **通过** |
| `cargo test --locked` | **通过：100 passed，1 ignored** | **通过：13 passed，1 ignored**（补充并发回归后） |
| `cargo clippy --all-targets --locked -- -D warnings` | **通过** | **通过** |
| `git diff --check` | **通过** | 无空白错误 |

上述 Rust 命令分别使用 `--manifest-path src-tauri/Cargo.toml` 和 `--manifest-path apps/cliply-installer/src-tauri/Cargo.toml`。安装器全部验证设置 `CLIPLY_INSTALLER_TEST_MANIFEST=1`，使用 `asInvoker` manifest 和内置合成 gzip 文本载荷，不嵌入/执行现有真实发布程序。

跳过说明：
- 主工程唯一 ignored 是需要 `CLIPLY_TEST_FTP_*` 的真实 FTP 集成测试，遵守不连接真实 provider 的边界。
- 安装器 ignored 是仅供父回归调用的 `cleanup_test_child`。父测试实际复制并调用该子测试，清理/等待行为已执行通过；不是遗漏自清理回归。
- 主程序 main harness 及 doctest 均无测试；未启动真实 Cliply 监听。

日志保存在 `.tools/windows-build/validation/logs`：`main-{fmt,check,test,clippy}.log`、`installer-{fmt,check,test,clippy}.log`、`frontend-{lint,typecheck,test,build}.log`、`installer-frontend-build.log`。PowerShell 5 将原生 stderr 的首条普通编译进度包装为 `NativeCommandError`，但实际 Cargo 退出码均为 0，日志末尾明确显示成功；不是 Rust 编译错误。

### 上一轮环境阻挡（现已解除）

先前 Git Bash 的 GNU `link.exe` 导致 `missing operand`；安装器还缺 `RC.EXE`。尝试 Rust 自带 lld 时缺 `kernel32.lib` 等 SDK 库。项目本地 MSVC/SDK 已提供这些组件。首次完整验收通过；随后用户要求继续验证，重复执行发现并修复了测试目录命名的并发碰撞，见下节。未因此修改生产清理逻辑或扩大重构范围。

## 追加重复验证与测试稳定性修复

第一次补充验证对 6 组 Windows 安全回归各执行 10 轮（60 次 harness 调用），结果 **279 passed、1 failed、10 ignored**，不能标为全通过：

- 更新签名/会话绑定：90 passed；凭据/DPAPI：100 passed；blob 公平恢复：30 passed。
- 安装路径：30 passed；原子替换：10 passed；自清理：19 passed、1 failed、10 ignored。
- 第 7 轮 `wrong_process_wrong_image_and_missing_process_fail_closed` 在初始化测试目录时收到 Windows 183 / `AlreadyExists`；尚未执行生产清理行为断言。目录名仅使用 PID 与 `SystemTime::now().as_nanos()`，并行读取时钟不保证唯一。
- 仅修改 `self_cleanup.rs` 的测试辅助函数：加入原子序号及 `AlreadyExists` 重试；新增 16 个线程使用相同时间戳的确定性回归。生产调度/清理脚本未改。
- 修复后安装器完整 `cargo test` 为 **13 passed、0 failed、1 ignored**，`fmt`、`check`、Clippy `-D warnings` 均再次通过。
- 最新完整安装器 harness 默认并发连续 **20 轮：260 passed、0 failed、20 ignored，全部退出码 0**。新增目录唯一性回归及原失败用例均 **20/20** 通过；执行前后 harness SHA-256 一致。
- 每轮分别隔离 `TEMP/TMP/APPDATA/LOCALAPPDATA`。ignored 均为由父测试精确调用的 `cleanup_test_child`，没有全局运行 `--ignored`。

证据保留于 `.tools/windows-build/validation-repeat-20261105-192524-455/{summary.json,diagnosis.md,results.csv}`（含 `round-07/installer-self-cleanup.log` 原始失败），以及 `.tools/windows-build/validation-repeat-fixed-20261105-200438-840/{summary.json,results.csv}` 和 20 份逐轮日志。没有删除失败证据或旧测试缓存。

### 新生成非生产签名的交叉验证

使用现有 Tauri CLI 新建非生产密钥，对 3,584 字节惰性合成 EXE 签名，未执行 EXE、未更改生产公钥或读取生产私钥。证据位于 `.tools/windows-build/validation-signing-2026-11-05T12-14-57-364Z/`：

- `result.json`：**15 项检查通过**，含密钥生成/签名 CLI 退出码 0、Node 独立 Ed25519/BLAKE2b 验签、内容篡改/截断/追加/错误公钥/签名及 trusted comment 篡改拒绝；实际发布 JS 在假 GitHub API 上保留新签名和 SHA-256，缺签名拒绝及发布门禁正常。
- `rust-verifier-result.json`、`rust-verifier.log`：直接引用项目实际 `signature.rs` 的隔离验证程序编译及执行退出码均为 0，**9 项检查通过**。新签名接受；异常字节、错误公钥、空/格式错误签名、trusted comment 篡改拒绝；生产信任公钥明确拒绝新生成的非生产签名。
- 合成载荷 SHA-256：`aeccac98017a9f7fcf07d62f4d3ce6e5829672c172339a0a54bb9c280ed2f9b6`。非生产测试密钥仅保留在本地忽略的证据目录；未写入源码夹具。
- 首次补充脚本把签名环境变量设为空值，CLI 将其视为 `--private-key`，与 `-f` 冲突并退出 2；改为子进程不继承签名变量后通过。原失败记录保留于 `validation-signing-2026-11-05T12-11-55-863Z/failure.json`，不是产品验签失败。

### Release 构建及 PE 静态检查

**2026-11-11 更正：**以下历史构建确实成功，但其临时 overlay 使用 Windows 绝对 `frontendDist`，被 Tauri 解析为外部 URL，并未嵌入页面。因此这些证据仅证明编译/PE 检查，不证明界面可用。后续首次本地安装包也犯了同样错误，用户实际启动显示目录列表；旧包已标记失效。根因使用真实 `tauri_utils::config::FrontendDist` 解析器复现，修正采用相对 `src-tauri` 的路径，并新增正常测试入口的 5 项回归。新的交付须另有资源嵌入及实际 WebView 页面验证记录，不能沿用这里的产物作为可用安装包。

使用新的独立 target（`.tools/windows-build/validation-release-20261105/{main,installer}/target`）构建，不清理旧缓存；`TAURI_CONFIG` 指向已验证的隔离前端输出。安装器保持测试 manifest 和惰性文本载荷，**不是可发布安装包**。

最初优化构建日志已有 `Finished release`，但旧 `Start-Process` 包装脚本超时；一次较短的主程序确认也超时，因此未仅凭文件存在宣称成功。将本地 wrapper 改为直接调用 Cargo 并持久化 `$LASTEXITCODE` 后，分别确认：

| 项目 | 命令及实际结果 | EXE 大小 | SHA-256 |
|---|---|---:|---|
| 主程序 | `cargo build --manifest-path src-tauri/Cargo.toml --release --locked --jobs 4`；**退出码 0**，optimized，2m 31s | 18,735,616 字节 | `B00A2813BF03AD8212D0526D833572C0C044AFAA85DA7EB05538CD3F2F42EBDD` |
| 测试安装器 | `cargo build --manifest-path apps/cliply-installer/src-tauri/Cargo.toml --release --locked --jobs 4`；**退出码 0**，optimized，2m 20s | 10,267,648 字节 | `DFA45BB7B7C0A88F98DF7FB15E3989104D189AE4B89E92C924B4BBE5A89A25E4` |

- 直接退出码证据：各 scope 下 `build-direct-20261105-200943-831.log.result.json`（main）、`build-direct-20261105-201236-638.log.result.json`（installer）及对应日志。原始超时日志保留。
- 项目内微软 SDK `mt.exe` 提取资源 #1、MSVC `dumpbin /headers` 均退出 0。两个文件均为 `8664 machine (x64)`、PE32+，检查前后哈希未变，**未执行产物**。
- 安装器资源确认为 `requestedExecutionLevel="asInvoker"`、`uiAccess="false"`。主程序资源仅有 Common-Controls 依赖，**未声明 requestedExecutionLevel/uiAccess，不能声称其 asInvoker 字段验证通过**；这是默认构建清单的观察，不属于原合同需要修改的项，也没有运行主程序推断权限行为。
- 静态证据：main 的 `static-validation-20261105-201617-445.json` / `manifest-resource1-20261105-201617-445.xml`；installer 的 `static-validation-20261105-201617-860.json` / `manifest-resource1-20261105-201617-860.xml`。构建和静态检查均隔离四个应用/临时目录变量。
- 没有执行 Tauri/NSIS 发布打包、Authenticode 签名或真实安装；上述 Cargo 优化构建不等于发布流程验证。

### 最终补充复查

追加签名验证后再次运行 `npm run lint`、`npm run typecheck`、`npm test`，退出码均为 0，仍为 **13 文件、73 项测试全部通过**。本轮日志保存在 `.tools/windows-build/validation-final-20261105-201812-418/{result.json,lint.log,typecheck.log,test.log}`。未更新 npm 或安装额外依赖。

## 12 条验收逐项结论

| # | 结论 | 修复位置及本轮观察证据 |
|---|---|---|
| 1 快捷键隔离 | **满足** | `src/stores/clipboardStore.ts`、`AppWindow.tsx`；交互回归覆盖输入框、文本域、contenteditable/SVG、IME/229、真实冒泡入口及列表既有快捷键，全部通过。 |
| 2 按身份复用凭据 | **满足** | `remote_sync_service/credentials.rs` 按协议/主机/有效端口/精确用户名/TLS 匹配；空密码只复用匹配活动或缓存凭据。身份变更矩阵、同身份规范化、缓存选择、显式新密码及原配置保留测试实际通过。 |
| 3 DPAPI 存储迁移 | **满足** | 版本记录、当前用户 DPAPI、活动/缓存统一事务迁移、不明文回退。10 个凭据测试全部通过，包括真实 `actual_dpapi_roundtrip_protects_active_and_cached_configs`、逻辑明文检查、保护/解密/写入/读取故障回滚、错误和响应不泄密。 |
| 4 详情一致性 | **满足** | 通知立即失效、generation 拒绝旧请求、同 ID/upsert 重新读取。旧请求晚返回、条目消失、失败不污染列表测试通过。 |
| 5 安装路径 | **满足** | 共享 `install_path.rs` 接入安装/更新/卸载/启动及 updater；有效 PathBuf 一致传给文件、注册表和快捷方式。绝对路径字面保留、相对/驱动器相对/父跳转/设备别名拒绝，以及实际入口副作用前拒绝测试全部通过。 |
| 6 卸载自清理 | **满足** | `self_cleanup.rs` 固定脚本、环境路径数据、进程身份握手/句柄等待、非递归删除。完整 Rust 子进程回归实际通过：中文/空格/特殊字符、指定进程退出前不删除、错误/不存在 PID/错误文件名拒绝、相邻文件和子目录保留。未运行真实卸载。 |
| 7 强制验签 | **满足** | `update_service/signature.rs` 用编译内公钥流式验签；models/前端/IPC/release.yml 接通。Rust 合法非生产签名、缺失/无效/错误密钥、篡改/截断/签名注释篡改测试通过；SHA/长度检查保留。前端无签名拒绝及离线发布签名传递/门禁测试通过；文档明确无 SHA-only 降级。 |
| 8 校验执行绑定 | **满足** | `DownloadSession` 精确会话登记；文件和祖先锁持有至 `ShellExecuteExW` 进程句柄确认；失败保留重试、篡改撤销登记。Windows 回归实际通过未登记拒绝、已验证合成 EXE 非提权启动、一次性资格、内容篡改、文件及祖先写入/重命名竞争、启动失败重试。 |
| 9 重试公平性 | **满足** | 持久轮转 cursor、单轮最多 200 条；201/205/1000 条合成记录跨轮推进、首批持续失败/不可用后续成功、回绕重试、取消/截止测试全部实际通过，没有真实 provider 连接。 |
| 10 静态检查与 CI | **满足** | 两前端实际 ESLint/Hooks，独立 typecheck；冗余 install job 已取消且无 needs；各实际作业保留依赖安装和原检查、配置双 Rust 缓存；测试目录隔离及 installer check 补齐。离线 CI 断言通过。 |
| 11 完整验证 | **满足** | 合同指定前端及两套 Rust 命令全部通过。发布 JS 对假 GitHub API 离线执行，验证 `.sig` 上传、精确签名/SHA 写入清单、缺签名拒绝及发布门禁；配置本地断言通过。未把这些结果宣称为远端 Actions 已通过。 |
| 12 交付说明 | **满足** | 本文、README 中英、CONTRIBUTING、installer、release-checklist、privacy-and-logs 已更新，工具链使用入口、测试证据、迁移/无签名兼容性及发布待办均列明。 |

## 兼容性及仍需真实环境验证

- 旧版无签名现代清单停止自动安装，无 SHA-only 降级。现代 EXE 的最终字节须生成匹配 Minisign `.sig`，其文本写入 `modernInstaller.signature`。沿用现有公钥和 release secrets。Minisign 不等于 Authenticode。
- DPAPI 迁移仅保证逻辑记录；不声称消除历史 WAL、备份或磁盘残留。密文绑定 Windows 用户/配置文件，不保证跨用户可移植。
- **当前没有阻挡本地验收的未解决项。** 仍需发布流程确认生产 Secrets 可用、最终 Release 资产签名和清单一致、真实 GitHub Actions 结果。
- 专用 Windows 发布测试环境仍需人工确认真实 UAC 同意/取消、实际安装/升级/卸载、注册表/快捷方式、用户数据保留和跨机器行为。本轮只运行隔离假进程，不执行这些真实操作。
