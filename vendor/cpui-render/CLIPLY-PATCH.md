# Cliply Windows 透明合成适配

基于 cpui-render 0.1.4（Apache-2.0），保留原许可证。主程序通过 Cargo patch 使用本地副本；安装器使用 crates.io 的同版本上游包。

0.1.4 已支持透明画布和增量绘制，主程序通过 `Options::transparent(true)` 启用。不再保留 0.1.3 的黑白双次绘制、整帧复制及渲染器改动。

为保留 Cliply 的 Windows Acrylic 毛玻璃，只适配呈现窗口：

- `present/alpha.rs` 创建不接管鼠标或焦点的 layered 子窗口，父窗口继续呈现系统 Acrylic；调整尺寸时保持父客户区 Alpha 为空。
- `present/soft.rs` 将上游 `Layered` 呈现目标设为该子窗口。帧缓冲、透明混合、增量绘制和文本排版使用上游实现，普通不透明窗口保持上游路径。
- `Cargo.toml` 启用子窗口类注册所需的 `Win32_System_LibraryLoader`。

上游标签：`v0.1.4`，提交 `ab9f1504a087748611b6c0405467c4d383aa3cce`；crates.io 包 SHA256：`0fb06242112e4dd945b1ec8752e1b9fbd3a80f36d4f4481607daf9f371b4caa3`。

与上游更新合并时必须检查真实窗口透明合成、鼠标命中、隐藏窗口唤醒和大小窗切换，不能仅以离屏截图验收桌面透明。
