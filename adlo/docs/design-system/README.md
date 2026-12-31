# Adlo 设计系统与组件库基线

> 状态：M0/M1 已实现并锁定基线（2026-12-31）。旧版 UI/UX 是硬基线（ADR 0011）；大型核心组件优先复用 Rune 官方/rune-kit，组件实现以 `rune-kit` 为基础。领域术语以 [GLOSSARY.md](../GLOSSARY.md) 为准。

## 1. 基础策略

- **大型组件优先官方**：Markdown、Diff、代码编辑器、Tree、Table、Dialog、Menu、Tooltip、Toast 等先评估并复用 `rune-kit` / `rune-kit-core` 官方组件与示例（例如 `markdown::Markdown`、`diff::DiffView`，以钉版源码为准）；只有官方能力缺口、与旧版硬基线冲突且无法通过主题/适配解决时，才在 `kit` 或 feature 内保留自研并在账本登记。
- **小型 UI 对齐旧版**：搜索条、标签行、工具条、按钮、标签、菜单项等先运行 `slot-2` dev + CDP 采集截图、computed style、几何、文案与键位，再按旧版实现；不使用官方默认皮肤替代旧版硬基线。详见 [ADR 0013](../adr/0013-official-components-and-legacy-ui.md)。
- **上游基础**：依赖钉版 Rune 的 `rune-kit` / `rune-kit-core`（当前 Rune rev `2327e704`；按需启用 features，避免默认全量 `studio` 造成编译膨胀）。
- **隔离层**：`rune-app/src/kit/` 作为 Adlo 组件 facade，应用代码不直接散落调用上游 builder；上游升级只改 `kit/` 与适配处。
- **主题层**：`rune-app/src/design/` 定义 Adlo `Kit` 主题与 `KitExt` 自定义 token（品牌色、亮暗中性灰、间距、圆角、字体、动效与布局尺寸）。
- **自研范围**：Adlo 特有复杂组件（CEF 浏览器画面、终端视图、Git 可视化、工作区树与变更等业务组合）在 features 或 kit 内实现；可复用官方 Markdown/Diff/编辑器/树表等内核时必须优先复用，不重复实现。

## 2. 初始视觉基线（来自旧版气质，可迭代）

| Token | Light | Dark |
| --- | --- | --- |
| 背景 `bg` | `#f8f8f8` | `#141414` |
| 卡片/浮层 `surfaceRaised` | `#ffffff` | `#1c1c1c` |
| 主文字 | `#222222` | `#d8d8d8` |
| 次文字 | `#767676` | `#9a9a9a` |
| 弱文字 | `#a0a0a0` | `#707070` |
| 边框 subtle/default/strong | 黑 8%/14%/22% | 白 8%/14%/24% |
| 强调色 `accent` | `#2563eb` | `#60a5fa` |
| 强调橙/紫 | `#d97706` / `#7c4dff` | `#fbbf24` / `#b49cff` |
| 语义 success/warning/info/danger | `#15803d` / `#b45309` / `#0b6bcb` / `#e9967a` | `#4ade80` / `#fbbf24` / `#60a5fa` / `#e9967a` |
| 窗口关闭 hover | `#e81123` | `#e81123` |

布局初始基线（可随新设计调整并记录）：标题栏 36px、左栏 180px（min 180 / max 260）、右栏 380px（min 280 / 窗口宽 50% 上限）、右侧导航栏按钮 30px、工具切换条 30px、圆角 2/4/6/8/12/16、4px 间距网格。

## 3. 组件与验收

- **组件画廊**：M0 建立 `--scene gallery`（或独立 example）展示所有 Adlo 基础组件 × 亮/暗 × 状态（default/hover/press/focus/disabled）。
- **截图回归**：组件画廊与壳场景输出 `--snap` 截图，变更需更新 golden 并在差异报告说明。
- **无障碍**：所有可交互组件必须有 role、label、checked、focusable 状态；验证 accessibility JSON 输出。
- **响应式**：定义断点与窄屏折叠规则，后续移动端复用；M1 保证最小宽度 640×480 下壳不溢出。
- **旧版视觉对比**：`adlo/scripts/visual-parity.mjs` 生成旧 Oracle 与新版界面并排/差异报告；因新设计允许，差异作为评审材料与有意差异记录，不作为硬失败门禁。
