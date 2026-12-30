# 彻底移除 WebView2

新体系不再包含 `webview2` 环境项：协议 DTO、领域模型与适配器、环境状态、UI、基线、诊断与测试中均不出现该依赖，旧备份与旧桌面 Oracle 除外。Adlo 的浏览器能力由 CEF 与 Rune 壳承担，保留 WebView2 会制造错误的依赖假设并增加 Windows 专属分支。

## Considered Options

- 保留 `webview2` 作为可选依赖：增加分支，并与 CEF 同源方向冲突。
- 仅从 UI 隐藏但保留协议字段：仍会把过时概念泄漏到新协议。

## Consequences

- 通过协议、场景、源码 grep 与测试断言移除彻底性；旧 Oracle 数据中的 `webview2` 被忽略。
