# 全面迁移 Rune：1:1 对等基线、分片顺序与冻结 React 新功能

Adlo 主桌面壳按 ADR 0071 的目标全面迁到 Rune：最终移除 Tauri 2.x + React/Zustand 壳（`adlo/frontend`、`adlo/src-tauri` 与 Tauri 依赖/打包链），保留 `adl-server`/Rust crates 业务后端，Rune UI 经本地 HTTP/WS 消费；迁移以 **1:1 视觉/交互/文案对等**为基线（不借迁移重设计），按 `壳基座 → 工作区/文件 → 编辑器/差异/预览 → 终端 → 设置全集/Harness → 浏览器对等 → 周边功能 → 移除 Tauri/React` 分片推进，过渡期冻结 React 新功能（只修阻断 bug），新功能只进 Rune。桌面 + Web 共用同一套 Rune 源码（wasm32 可编译），桌面功能对等为先，Web 端跟随并按 wasm32 能力补齐/明确降级；Tauri-only 能力能下沉 `adl-server` 的下沉，纯窗口/系统壳能力由 Rune 原生承担，最终不保留任何 Tauri 依赖。

**Considered Options**: 一次性重写全部 365k 行前端（ADR 0071 预估 699 个测试文件）——多会话不可行、期间产品不可用；借迁移重做 UI——扩大范围且与用户确认的 1:1 对等基线冲突；保留 Tauri 作为原生能力 sidecar——与「全面迁移 Rune」及消除双栈目标冲突；继续在 React 壳加新功能直到 Rune 完成——双栈继续分叉，迁移永远追不上。

**Consequences**: 迁移是跨多会话的多里程碑工程，每片独立可验收；React 壳进入冻结维护直到最终删除；旧 React 测试作为对等验收基线随切片迁入 Rune 无头测试；Rune 壳顶部需建立主题 token、全量 i18n、快捷键与壳布局基座（Slice 1）供后续切片复用；桌面原生能力要在 Slice 8 前完成下沉/原生化与发布链迁移。
