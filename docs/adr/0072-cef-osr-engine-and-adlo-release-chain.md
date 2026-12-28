# 桌面浏览器使用 CEF 158.1.0 OSR sidecar，由 Adlo 自建引擎发布链并裁剪移植 OpenCode MIT 源码

桌面浏览器改为 CEF 离屏（OSR）sidecar，帧作为共享纹理进 Rune 场景，使 Rune 浮层/菜单/对话框与网页在同一 GPU 场景共排 z-order。版本基线钉 CEF `158.1.0`（CEF `158.0.7`，OpenCode `ENGINE_REVISION = 77`），与参考 `anomalyco/opencode` `dev@71b3473c` 一致；底层 CEF 归档取 `anomalyco/cef-builds` 钉版 `158.1.0`。`browser-pane` 与 `apps/browser-engine` 以 OpenCode MIT 源码裁剪移植（保留版权与许可声明），但引擎由 Adlo 自己构建、签名、发布索引并做 SHA-256（+ 可行时 Authenticode 发布者）校验与信任记录；Windows x64 先行，其余平台结构预留。

**Considered Options**: 直接消费 OpenCode 官方发布索引与引擎——省构建，但供应链、签名身份、rev 升级与可用性绑死在 Anomaly，且与 Adlo 自建发布链和自主修补冲突；直接以 git 依赖引用 OpenCode crates——被其单一 workspace、Rune rev 与协议演进绑定，无法按需修改；Spotify 官方 CEF 构建 + 自研 wrapper——编解码能力与参考实现不一致且 wrapper 仍需自研；完全自研 CEF sidecar——工作量数倍于移植。

**Consequences**: Adlo 承担 CEF/Chromium/编解码许可核对与 notices、引擎构建/签名/更新/回滚与安全补丁责任；沿用 OpenCode 的 `ENGINE_REVISION` 协议版本机制；CEF 在首启即作为环境基础依赖安装（ADR-0073），浏览器 pane 只运行已安装且受信任的引擎，不再按需下载。
