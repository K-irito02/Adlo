---
description: Design system constraints, theming, component specifications, and accessibility (Rune shell)
globs: adlo/rune-app/**
alwaysApply: false
---

# 设计系统（Rune 壳）

设计契约文档见 [docs/design-system/README.md](../../docs/design-system/README.md)；当前实现 token 在 `adlo/rune-app/src/theme.rs`，组件在 `adlo/rune-app/src/components.rs` 与各域 `*_ui.rs`。

## 核心约束

| 约束 | 规则 |
|------|------|
| 颜色 | 只用 `Theme` 语义 token（`bg`/`text_primary`/`accent`/`border_*` 等），禁止在界面模块长期硬编码色值 |
| 图标 | 内联 SVG，继承 `currentColor`，禁止 emoji；图标常量集中在 `components.rs` |
| 窗口 | 最小宽度 640px；侧栏/右侧面板宽度使用 `theme.rs` 布局常量 |
| Tooltip | 使用 Rune 现有浮层/hint 组件或原生提示，具体方案开发时由用户决策 |
| 主题 | 支持 `light`/`dark`/`system`；`ThemeMode::resolve(system_dark)` 派生实际值，首帧即按解析后 token 绘制 |

## 空态与区域提示文案

- **水平居中包含换行**：提示必须在所在区域水平居中，换行后的每一行也要居中。
- **独占区域时两轴居中**：提示是该区域剩余空间的唯一可伸缩内容时同时垂直居中。
- 字号、颜色、行高由共享主题/组件基线决定；单个面板只覆盖必要的间距与对齐，禁止反向覆盖 `text-align: left` 等。

## 交互状态

控件必须覆盖默认 / 悬停 / 聚焦 / 激活 / 禁用 / 加载状态，且焦点可读、键盘可达；状态不能只靠颜色表达。

- 表单聚焦使用高对比中性边线或焦点 token，不使用品牌强调色替代。
- Surface 交互态使用语义 token（悬停/激活/抬升），不靠透明度微调。
- 禁用/加载态要有明确视觉与可访问性语义，不能只是文案消失。

## 提示色（Hint）

拖拽手柄 / 分界线的悬停提示必须使用中性文字/边线 token（`text_secondary` 等），禁用 `accent` 蓝色；完整规范见 [hint-color-usage.md](./hint-color-usage.md) 与 [tokens.md](../../docs/design-system/foundations/tokens.md)。

## 工具条/标签栏

工具切换器/中心标签条使用共享组件与 `components.rs` 图标常量；相邻按钮悬停/激活态通过语义边框 token 表达，不新增独立彩色。按钮高度、圆角、留白沿用现有壳布局常量。

## 第三方嵌入面

- CEF 浏览器帧是图片像素，按浏览器容器裁剪；网页自身配色不由 `Theme` 改写。
- 编辑器/差异/预览/媒体嵌入面使用同一语义背景基线；第三方对象接口由适配器解析为实际色值。
- 富媒体控件（音频/视频/PDF）复用共享媒体控件样式与状态，不在各面板复制。

## 可访问性

- 交互控件提供可读 label/role 与键盘可达焦点；状态变化有对应语义。
- 尊重减少动态偏好；动画只表达状态变化，不阻塞输入。
- 与 [docs/design-system/guidelines/accessibility.md](../../docs/design-system/guidelines/accessibility.md) 冲突时，以其内容与当前 `theme.rs` token 为准。

## 相关文件

- [design-system README](../../docs/design-system/README.md)
- [ui-patterns.md](./ui-patterns.md)（按需速查；示例代码可能来自历史前端，设计原则仍适用）
- [hint-color-usage.md](./hint-color-usage.md)
- [theming.md](../../docs/architecture/current/theming.md)
