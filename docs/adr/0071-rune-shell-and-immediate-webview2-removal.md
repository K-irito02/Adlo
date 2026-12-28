# 桌面壳迁 Rune（桌面 + Web 同期），立即移除 WebView2 与旧浏览器数据

Adlo 桌面 UI 从 React/Tauri WebView 迁到 Rune（`anomalyco/rune` 钉 `dev` rev，MIT），桌面与 Web 共用同一套 Rust/Rune 源码（Web 走 `wasm32`）。为彻底消除 WebView2 窗口式子 HWND 的 airspace 与双栈维护成本，按用户决定第一批即移除桌面 WebView2 浏览器路径与旧浏览器数据（不迁移任何标签/书签/历史/下载/Profile/Cookies，旧代码与本机旧 profile/UDF 一并清理），接受浏览器功能在 CEF OSR 对等前短暂缺失；Web 端浏览器保留 iframe/受限降级，CEF 只在桌面运行。既有 `adl-server`/Rust 后端资产保留，Rune UI 经本地服务消费。

**Considered Options**: 保留 WebView2 作为过渡回退或渐进替换部分 React 组件——Rune 有独立窗口/事件循环/GPU 表面，不是跑在 Tauri WebView DOM 里的 React 替代渲染器，无法“一半 React 一半 Rune”；保留窗口式 WebView2 又会继续保留 airspace 与双栈成本；仅靠 `El::native_view` 装 WebView2 仍是原生表面，不获得共排 z-order。

**Consequences**: 365k 行前端与 699 个测试文件需分片重写为 Rune 视图/无头测试；Web 端依赖 Rune Web 基线（JSPI/WebGPU 等）；Rune 预发布、钉 `dev` rev、不收外部 PR，升级与 fork 由 Adlo 自担；旧 WebView2 能力的对等清单需在 CEF OSR 上逐项重建。
