**Cliply 本地架构与性能检查及修复记录**

初次检查：2026-09-23；修复验证：2026-09-24。对象为 `E:/Cliply`，版本 `0.4.1-beta.13`。修改在已有未提交工作基础上进行，使用修改前快照核对，保留原有改动。

审查发现的八项问题已完成修复，并按职责拆分相关模块。React → IPC repository → Tauri commands → Rust services / platform → SQLite 的分层继续沿用；现有列表虚拟化、连接复用、关联数据批量加载及后台退避也予以保留。本文替代初次报告中的待修复结论和旧代码行号。

**修复结果**

| 编号 | 初次发现的问题 | 当前实现及回归证据 |
| --- | --- | --- |
| 1 / P1 | 列表、单条读取及搜索先聚合整张 formats 表 | [查询模块](../src-tauri/src/services/clipboard_query_service.rs) 使用按 item_id 和 data_kind 索引查找的 NOT EXISTS。性能用例直接测生产列表 SQL，验证结果一致性及 SQLite VM 执行步数。 |
| 2 / P1 | 主体、格式、FTS 和同步事件分别提交，失败留下部分记录 | [写入模块](../src-tauri/src/services/clipboard_write_service.rs) 以短事务提交文本/图片主体、格式、FTS、图片同步记录和事件；固定状态与同步事件也共同提交。[图片文件管理](../src-tauri/src/services/blob_service.rs) 在事务外准备文件，提交失败或准备失败时清理新文件。故障注入覆盖格式、同步事件、固定状态及图片失败路径。 |
| 3 / P1 | 图片查询先 LIMIT 200，已有文件挡住后续缺失记录；无新快照时不重试下载 | [图片同步查询](../src-tauri/src/services/sync_blob_service.rs#L109) 按主键游标分批扫描，越过已有文件，每批最多返回 200 个缺失文件。覆盖 201 / 1,000 条记录以及空路径、失效路径。[同步编排](../src-tauri/src/services/remote_sync_service.rs#L431) 将补齐文件独立于新快照导入，测试上轮下载失败、本轮无新快照仍重试。 |
| 4 / P2 | 搜索尚未返回时清空搜索，loading 持续为 true | [列表 hook](../src/stores/useClipboardList.ts) 分别管理默认列表与筛选列表的加载/错误状态，按当前视图返回状态。回归覆盖清空搜索和初始加载与搜索同时进行。 |
| 5 / P2 | 旧全量快照覆盖新 upsert，删除记录也可能复活 | 同一 hook 为每个在途请求记录并重放期间的变更，过滤待删除项，删除完成时补记移除。删除失败仅恢复对应条目，并检查筛选视图是否变化。[竞态测试](../src/__tests__/clipboardRaces.test.tsx) 共 6 项，覆盖新增、固定和删除交错。 |
| 6 / P2 | FTP/FTPS 建连后缺少控制流、数据流与退出等待边界 | [FTP provider](../src-tauri/src/services/sync_storage_provider.rs) 在欢迎消息和 TLS 握手前设置底层连接/读写超时，被动数据连接也使用同一配置。NOOP、传输、DNS 等待检查取消或截止时间，释放连接直接关闭 socket。调度器停止时传递取消信号；[本地 TCP 测试](../src-tauri/src/services/ftp_deadline_tests.rs) 覆盖欢迎、登录、控制命令、TLS 握手、被动读写停滞及取消。 |
| 7 / P2 | 长代码详情为全文创建 DOM | [预览截取](../src/lib/codePreview.ts) 限制为 300 行和 32,768 个 UTF-16 代码单元，同时限制扫描量并避免拆开代理对。界面提示预览被截断，复制/粘贴仍使用全文。[预览测试](../src/__tests__/codePreview.test.tsx) 验证万行输入最多 300 行 / 900 个 span，也覆盖单行压缩代码和代理对边界。 |
| 8 / P2 | 安装/卸载 command 同步执行长任务 | [安装器命令](../apps/cliply-installer/src-tauri/src/commands.rs#L24) 改为 async + spawn_blocking，继续发送日志与进度事件。快捷方式操作在执行线程内部初始化和释放 COM；安装器构建与现有 4 项测试通过。 |

图片同步变体准备失败时，仍按原行为记录错误并保留本地剪贴板图片；数据库事务失败则回滚该条记录。文件清理只接管新建文件，使用 create_new 防止覆盖已有同名文件，并在数据库提交后立即释放清理责任。

推送前复查另外修复了搜索防抖回调覆盖外部查询的问题：外部搜索条件生效时取消尚未提交的输入计时器；新测试先复现旧输入覆盖，再验证修复后后续输入仍正常防抖。见 [搜索回归测试](../src/__tests__/searchDebounce.test.tsx)。同时将设置窗口的 Hook 移到提前返回之前，补测关闭、打开、再关闭和重新打开的完整顺序；修复前该顺序会触发 React Hook 数量变化错误。

**架构调整**

| 原职责集中位置 | 当前边界 |
| --- | --- |
| [clipboardStore.ts](../src/stores/clipboardStore.ts) | 列表、请求、事件合并与删除恢复收敛到 useClipboardList；详情、设置、快捷键与外部公开 API 保持在原 store。 |
| [commands/mod.rs](../src-tauri/src/commands/mod.rs) | 按 clipboard / settings / sync / window / diagnostics / update 分模块；公共错误翻译保留。诊断、更新下载及进程启动实现移至 [diagnostics_service](../src-tauri/src/services/diagnostics_service.rs) / [update_service](../src-tauri/src/services/update_service.rs)。 |
| [clipboard_service.rs](../src-tauri/src/services/clipboard_service.rs) | 保留采集和公开操作编排，拆出查询与详情补齐、事务写入、[保留策略](../src-tauri/src/services/clipboard_retention_service.rs)。 |
| [SyncSettingsTab.tsx](../src/components/settings/SyncSettingsTab.tsx) | 页面组合、[草稿与操作 hook](../src/components/settings/useSyncSettings.ts)、[provider 表单](../src/components/settings/SyncProviderForms.tsx)、[图片设置](../src/components/settings/ImageSyncSettingsSection.tsx) 分离。 |

未引入新的状态框架或数据库。拆分围绕并发状态、事务边界与已有测试展开。

**查询测量**

相同进程、内存 SQLite、5,000 条记录 / 8,000 条格式，每次 LIMIT 200；两种查询分别预热后执行 200 次。旧聚合 SQL 仅作为测试基线保留，新查询取自生产常量。修复验证中的一次完整 Rust 测试输出如下：

| 指标 | 旧聚合 JOIN | 修复后的索引 NOT EXISTS |
| --- | ---: | ---: |
| 每次查询平均耗时 | 5,034 μs | 266 μs |
| SQLite VM 执行步数 | 211,555 | 9,413 |

本组合成数据下约快 18.9 倍，执行步数减少约 95.6%。新计划按 `idx_clipboard_formats_item_kind_priority` 查找，旧计划包含 `MATERIALIZE cf_content` 和格式表扫描。测试比较返回行数与每列结果，并断言新查询执行步数低于旧查询的四分之一；不以某种 SQL 语法是否出现作为性能标准。

耗时受机器负载影响，上述数字仅表示 SQL 层结果，不代表应用启动或滚动加速同样倍数。初次审查测得旧查询 6,551 μs、索引查询 329 μs，同样显示聚合回退；当前表格使用修复后的最终运行数据。

**最终验证**

| 检查 | 结果 |
| --- | --- |
| 主程序 npm test | 9 个文件、27 项通过（初次为 6 个文件、17 项） |
| 主程序 npm run build | 通过，包含 TypeScript 构建检查 |
| 主程序 cargo test --locked | 78 项通过、1 项真实 FTP 集成测试按原标记忽略（初次为 65 项通过、1 项忽略） |
| 主程序 cargo fmt / 严格 Clippy | 通过；Clippy 使用 --all-targets --locked -- -D warnings |
| 安装器前端 build | 通过，包含 TypeScript 检查 |
| 安装器 cargo test --locked | 4 项通过，使用 CLIPLY_INSTALLER_TEST_MANIFEST=1 |
| 安装器 cargo fmt / 严格 Clippy | 通过 |
| CI 载荷脚本 | 验证环境变量保护、空目录生成、gzip 可解压、图标一致及已有文件保留 |
| 安装器干净副本 | 不含原有 payload、dist 或该副本的构建产物，由脚本生成编译载荷后，cargo test --offline --locked 通过 4 项；复用本机依赖编译缓存 |
| CI 配置 | 已补前端测试、主程序严格 Clippy、安装器前端/格式/Clippy/Rust 测试；远端结果以对应提交的 GitHub Actions 记录为准 |

主入口 JS 从 295.73 kB / gzip 88.88 kB 变为 297.65 kB / gzip 89.52 kB，约增加 1.92 kB / gzip 0.64 kB，主要优化目标是查询工作量、长内容节点数量和状态正确性。安装器前端 JS 为 228.49 kB / gzip 71.16 kB。Vite 构建有插件耗时提示，构建成功。

初次 Rust 格式检查和严格 Clippy 未通过；本次统一格式并修复诊断，包括无用 return/借用、整数向上取整及重复分支。安装器清除只读属性按平台处理，并用 Windows 错误码保持声明的 MSRV 兼容。npm lint 明确为 typecheck 兼容别名；项目未配置 ESLint。

[CI](../.github/workflows/ci.yml)、[编译载荷脚本](../scripts/prepare-installer-test-payload.mjs) 和 [贡献指南](../CONTRIBUTING.md) 已同步。测试载荷只用于编译检查，正式安装包仍由原发布脚本嵌入真实程序。

**验证边界**

- [同步控制](../src-tauri/src/services/sync_control.rs) 使用 5 分钟协作式预算，在 provider 操作之间、FTP 命令和传输块之间检查。FTP 默认 socket 超时为 12 秒，并受剩余预算约束；取消不能立即中断已进入的阻塞调用。
- 该预算不是硬性退出时限。持续缓慢返回数据的协议内部循环、系统 DNS 解析以及本地文件 I/O 仍受依赖和操作系统行为影响；DNS 超时停止等待，不能强制终止系统解析。WebDAV 沿用原有连接/读/写各 15 秒超时。
- 图片游标扫描修复“前 200 条文件均存在”造成的遗漏；没有实现跨轮次的下载失败公平调度，前批文件长期不可用仍可能影响后续补齐。
- FTP/FTPS 使用 localhost 模拟停滞场景验证，未连接真实服务。未执行实际安装/卸载，也未测量真实 WebView 的 FPS、启动 P95、空闲 CPU 或长期内存增长。
- 验证使用测试数据库、合成内容和临时目录，没有读写真实剪贴板数据库或执行真实远端同步。

**复验命令**

在 E:/Cliply 下执行；完整安装器步骤见贡献指南：

```powershell
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
cargo test --manifest-path src-tauri/Cargo.toml --lib --locked compare_list_query_plans -- --nocapture

$env:CLIPLY_INSTALLER_TEST_MANIFEST = '1'
node scripts/prepare-installer-test-payload.mjs
cargo test --manifest-path apps/cliply-installer/src-tauri/Cargo.toml --locked
Remove-Item Env:\CLIPLY_INSTALLER_TEST_MANIFEST
```

初次审查报告、独立探针和构建校验记录保存在本机 node_modules/.cache 下，不纳入版本控制。旧行号和按原文件布局提取 SQL 的脚本已不适用于拆分后的源码；原失败场景已进入正常测试，不再依赖缓存脚本。本文保留独立可复验的结果和命令。
