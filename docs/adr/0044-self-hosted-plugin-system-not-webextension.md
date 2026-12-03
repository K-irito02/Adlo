# 0044 自研 Adlo 插件系统，不做 Chrome/Edge 扩展兼容

- Status: Accepted
- Date: 2026-12-03
- Domain: 插件系统 / 浏览器

## Context

Adlo 的浏览器需要一个插件系统。WebView2 的原生扩展能力（`ICoreWebView2Profile7::AddBrowserExtension`，SDK 1.0.2210.55 / Runtime 116 起）虽然存在，但只能加载本地 unpacked 目录、无 `.crx`、无商店、profile 级持久化，且**没有任何 UI 入口**（无工具栏图标 / badge / popup 宿主，此类扩展“能跑但缺入口”）；改动扩展目录内容会触发该扩展被卸载。MV2 已全渠道退役，MV3 在 WebView2 下缺少 `chrome.tabs` / `chrome.windows` 等宿主概念。证据见 [webview2-profile-and-events.md](../analysis/browser-embedding/webview2-profile-and-events.md) E20/E21。兼容轨带来的清单双轨、能力映射与不可控运行时版本，收益不足以抵消复杂度。

## Decision

走完全自研的 APS（Adlo Plugin Spec）路线，不兼容 Chrome/Edge 的 WebExtension / MV2 / MV3 清单与 `chrome.*` API：

1. 唯一清单 `adlo-plugin.json`，最小稳定字段集，未知字段/未知能力一律拒绝。
2. 稳定能力 ID（只增不改）、类型化消息总线、按插件身份记账的授权。
3. 宿主只做“宿主能做的事情”：清单校验、副本管理、授权、生命周期与总线；不做 `chrome.*` 兼容层。

## Alternatives considered

- **兼容 MV3 并复用社区插件生态**：受限于 WebView2 只支持无 UI 加载、无宿主通信、无商店分发，无法提供可用体验。
- **双轨（自研 + 兼容）**：维护成本翻倍，两套权限/信任模型难以对齐。

## Consequences

- 无法直接使用 Chrome/Edge 扩展生态；插件必须按 APS 规范开发。
- “插件能做什么、用户同意了什么”完全掌握在宿主手里，权限/信任模型单一可控。
- 规范见 [SPEC.md](../plugin-spec/SPEC.md)。
