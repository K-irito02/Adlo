# 0047 插件双端一致性例外：导入仅桌面、注入不支持

- Status: Accepted
- Date: 2026-12-03
- Domain: 插件系统 / 双端一致性

## Context

仓库要求功能在 Tauri 桌面应用与浏览器模式中**行为一致**。插件的多数能力（面板 UI、私有存储、注册表、授权、生命周期）两端同构，但有两处受运行环境硬限制，无法做到行为等价：目录选择与副本复制依赖桌面壳（浏览器无文件系统对话框），网页内容脚本注入依赖 WebView（浏览器模式没有等价的 DOM 注入通道）。

## Decision

对插件域登记两处**显式一致性例外**，用「声明式能力可用性 + 明确不支持结果」表达，而不是伪造等价行为或按 `isTauriShell()` 在前端隐式分叉：

1. **导入仅桌面**：浏览器模式禁用导入入口并说明原因；直接调用 `importFolder` 返回 `NOT_SUPPORTED`。
2. **内容脚本注入仅桌面**：浏览器模式 `browser.contentScript` 标为不可用（`capabilityUnsupportedReason` 返回 `NOT_SUPPORTED_IN_BROWSER`），`injectContent`/`browser.inject` 返回 `NOT_SUPPORTED`，不伪造 DOM 变更。
3. 预览/纯前端（ad-server 不可达）返回空注册表，导入/卸载等一律 `NOT_SUPPORTED`。
4. 其余能力两端一致：面板沙箱渲染、私有存储读写、授权与生命周期语义相同。

## Alternatives considered

- **浏览器模式也用受限目录导入**：Web 无等价的原生目录选择与可写副本语义，做出来的“导入”与桌面行为不一致，反而更迷惑。
- **浏览器模式用 iframe/mutation 模拟注入**：与桌面 `eval` 主世界注入语义不同（跨域、CSP、执行时机皆异），属于伪造等价。
- **前端判 `isTauri` 隐式降级**：环境知识散落，容易“界面说可用、调用却失败”的静默不一致。

## Consequences

- 浏览器模式与桌面在导入、注入两项上明确不同；能力可用性在界面显式展示原因（见 SPEC §10）。
- 其余契约保持一致；`check-bridge-parity` 保证四端接口形状不漂移。
- 规范见 [SPEC.md](../plugin-spec/SPEC.md) §10；对应 README §7 决策 D / K。
