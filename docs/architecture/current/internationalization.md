# 国际化架构

本页记录偏好归属与运行时接缝。文案标准与验收归 [工程约束](../../development/constraints.md#界面语言与主题)和 [i18n 规则](../../../.agents/rules/i18n-dictionary-domain-split-organization.md)；界面规范归 [设计系统](../../design-system/README.md)。

- **偏好**：后端经类型化接口持久化语言（默认 `system`）；WebView 用偏好更新接口重建状态，不直接写配置。前端将系统语言解析到支持的 `zh-CN`/`en-US`，未知值按前端的保守回退；切换无需重启。实现定义支持集合和默认值，文档不维护计数。
- **上下文**：[i18n 入口](../../../adlo/frontend/src/app/i18n/index.ts)通过 [TCopyContext](../../../adlo/frontend/src/app/i18n/TCopyContext.tsx) 与 [`useTCopy`](../../../adlo/frontend/src/app/i18n/useTCopy.ts)提供 `{ t, locale, formatT }` 及格式化功能；组件不逐层传完整字典，无 Provider 即失败，模板点使用命名变量。
- **边界**：UI 文案以稳定语义键表达，错误码与用户提示分离；数字、日期、相对时间交给 locale 格式化，语言切换时不丢从易变 Store 派生的标题/面包屑。路径、内部 ID、用户内容、网站标题不作翻译键。新增文案须中英同改并通过 key 契约，模式细则见 [上下文规则](../../../.agents/rules/usetcopy-i18n-context-pattern.md)。
- **组织**：领域字典及入口由 barrel 拆分，新增 UI 域不等于新增 IPC 域；开发接线见 [新增 IPC 域](../../development/adding-an-ipc-domain.md)。当前实现落点见 [Renderer 源码](../../analysis/adlo/frontend.md)，不在这里复制词典。
