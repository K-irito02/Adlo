# 03: 设计系统基座与组件画廊垂直切片

**What to build:** 在 Rune 应用中落地 Adlo 设计系统的亮暗主题、token 与基础组件 facade，并交付可无头验证的组件画廊场景：全部基础组件在亮暗主题与交互状态下展示、可截图回归，并通过 accessibility tree 断言角色、标签与状态。

**Blocked by:** 01: 归档旧实现并建立空 workspace

**Status:** ready-for-agent

- [ ] 设计层提供 Adlo `Kit` 主题（亮/暗）与 `KitExt` 扩展 token（品牌色、中性灰、间距、圆角、字体、动效与布局尺寸），上游 `rune-kit` / `rune-kit-core` 钉版 Rune rev `2327e704` 且只启用所需 features
- [ ] 布局常量基线落实：标题栏 36、左栏默认 180（min 180 / max 260）、右栏默认 380（min 280）、按钮 30/36、4px 间距网格与圆角梯度，具体值由测试锁定
- [ ] 组件 facade 封装 Button、IconButton、Input、Select、Checkbox、Radio、Switch、Badge、Card、Divider、Dialog、Menu、Tooltip、Toast、Tree、Table，并隔离上游 API
- [ ] `--scene gallery` 展示全部基础组件 × 亮/暗主题，带稳定 key 与 default/hover/press/focus/disabled 等状态示例
- [ ] 画廊无头输出包含组件 key、role、label、checked 与 focusable，并能断言核心 key
- [ ] 画廊亮/暗截图生成并建立 golden 回归；变更需显式更新并说明
- [ ] 主题 token 与布局常量有纯函数单测锁定；组件外观只消费设计 token
