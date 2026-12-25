## 范围

- scope：terminal-ui
- phase：r2
- rev：2
- 文件（17）：`adlo/frontend/src/app/components/Tooltip.tsx`、`components/terminal/{TerminalAddPaneButton,TerminalLayoutCard,TerminalPaneActions,TerminalPaneGrid,TerminalPaneView}.tsx`、`components/terminal/__tests__/{TerminalAddPaneButton,TerminalAddPaneButton.tooltip,TerminalLayoutCard,TerminalPaneGrid,TerminalPaneView}.test.tsx`、`features/center/{CenterTerminalView.tsx,__tests__/CenterTerminalView.test.tsx,useTerminalView.ts}`、`hooks/useTooltip.ts`、`icons/terminal-pane.tsx`、`styles/regions/rightpanel/terminal-panel.css`
- 本轮为 R2 rev2 定向复审：核对 R2 rev1 的 3 条 low（F1–F3）是否关闭，检查 CSS 完整声明块 / 过渡列表与共享按钮规则是否有遗留无效声明或回归，并核对进度文件记录的 CSS 变更后 preview 计算样式证据。文档本身（含进度文件事实与措辞）仍不在 R1/R2 范围，按 P5 处理。
- 只读约束：未修改任何源码 / 配置、未运行测试套件、未启动服务器或浏览器（无端口占用），仅填写本报告。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（死代码：`renderShortcut` 索引判断、`closeMenu` 恒真参数、`paneIdsRef`、`TooltipContentProps` 导出）— **已关闭**：
  1. `TerminalAddPaneButton.tsx:66-79` `renderShortcut` 已改为 `if (!match) return shortcut;`，后续直接使用数值 `match.index`，不可达的 `match.index === undefined` 分支已消失。
  2. `TerminalAddPaneButton.tsx:137-140` `closeMenu()` 已去掉参数并恒执行 `setMenuOpen(false)` + `buttonRef.current?.focus()`，唯一调用点 `:189` 无参数，恒真分支已消除。
  3. `TerminalLayoutCard.tsx:66-67` 已改为局部 `const paneIds = panes.map((pane) => pane.id);` 与 `setKey = [...paneIds].sort().join(' ')`，文件内不再存在 `paneIdsRef`（渲染期多余 ref 写入已移除）。
  4. `Tooltip.tsx:192` `interface TooltipContentProps` 已去掉 `export`；全 `frontend/src` grep 仅命中本文件 `:192,305` 与 `components/charts/tooltip/*` 的独立同名类型（后者由 charts 自身 `index.ts` 导出，与本文件无关），无外部消费方。
- F2（CSS 重复规则与 disabled hover 语义）— **已关闭**：
  - `terminal-panel.css` 已删除原先与共享 `.adl-tool-context__iconbtn` 完全重复的 `.adl-terminal-add-pane__btn:hover/:focus-visible/.is-open` 整块；现 `.adl-terminal-add-pane__btn`（`:574-577`）仅保留生产状态所需的 `position: relative; overflow: hidden;`。
  - 共享规则 `files-panel-core.css:333-339` 提供 hover（含 `:not(:disabled)`）/focus-visible/is-active/is-open 的 `background: var(--bg-hover); color: var(--text-primary)`；按钮同时带两个类（`TerminalAddPaneButton.tsx:247`），启用态取值与删除前一致。
  - 禁用态：共享 hover 选择器排除 `:disabled`，基类 `background: transparent`（`files-panel-core.css:328`），`:disabled` 规则（`browser-toolbar.css:90-93`）给 `opacity: 0.45; cursor: default`，不再出现禁用态悬停底色。
  - 完整声明块复核：`wedge` 的 `opacity` 过渡有 `[data-hover-dir]` 生产者；`.adl-terminal-add-pane__menu-item` 的 `--transition-colors` 有 hover/focus-visible 背景与 focus-visible inset 阴影；`.adl-layout-card__tile` 的 `transition: scale` 由 `.is-dragging` 的 `scale: 1.04` 驱动；`.adl-layout-card__tile-inner` 的 `transition: box-shadow, border-color` 分别由 is-active / is-dragging / is-drop-target / is-selected 驱动；未发现遗留的无生产者声明、no-op 过渡项或相邻 no-op 默认值。
- F3（4 处失效注释）— **已关闭**：
  1. `icons/terminal-pane.tsx:100-103` 已去掉「与『增加终端』同为…」比较，仅说明魔棒 SVG 与 `makeFilledStroked` 加粗，与同文件 `:4-28` 的纯描边 `IconAddTerminal` 及唯一 `makeFilledStroked` 调用（`:104`）一致。
  2. `CenterTerminalView.tsx:33-39` 头注释已改为「顶部工具栏含布局模式分段、恢复自动布局、增加终端、自定义布局（均分模式）与更多操作，不含左侧目录导航；内容区按窗格渲染实时 `TerminalView` 网格」，与 `:203-283` 实际渲染（均分/自由分段、恢复自动布局、`TerminalAddPaneButton`、仅 `isEqualLayout` 渲染自定义布局按钮与卡片、更多操作菜单）一致。
  3. `TerminalPaneGrid.tsx:61-64` 已改为「每段携带 path 并写到 data-divider-path」，与 `TerminalPaneGrid` 的 `data-divider-path={segment.path}` 及 `TreeDividerSegment.path` 一致，不再出现 `nodePath`。
  4. `TerminalPaneView.test.tsx:15` 已改为「内部 pointerdown 会 stopPropagation；父级用捕获阶段 onPointerDownCapture 激活」，与 `TerminalPaneView.tsx:45` 捕获监听一致。

## 新增发现

- 无。本轮 3 项修复本身为等价清理，未引入行为或契约回归；CSS 改为复用共享规则后启用态取值不变、禁用态恢复共享语义。

## 记录不修

- 进度文件（文档，P5）：`docs/root-cause-to-close/2026-12/progress-2026-12-25-204900.md:280` 的 CSS 后计算样式记录与工作区 CSS / token 基本一致（hover+is-open light `rgba(34,34,34,0.06)` / `rgb(34,34,34)`、dark `rgba(255,255,255,0.08)` / `rgb(216,216,216)`；focus-visible dark 同值；disabled+hover `rgba(0,0,0,0)`、opacity `0.45`、cursor `default`；radius `0px` / `30×30` / `overflow: hidden` 分别对应 `files-panel-core.css:223-229`、`themes.css:44,75,398,436`、`browser-toolbar.css:90-93`、`terminal-panel.css:574-577`），仅其中 focus-visible light 的 `color: rgb(35,35,35)` 与 token `--text-primary: #222222`（`rgb(34,34,34)`）不一致，疑为记录转录误差而非 CSS 规则差异（同一共享规则同时给 hover 与 focus-visible 设 `color: var(--text-primary)`）；按文档 P5 同步时顺手校正。
- 沿用 R2 rev1 记录不修项：`TerminalPaneGrid.tsx:85-94` 的 `useRevealScrollbar` 对象依赖经 `deps.join` 后无效；`TerminalPaneGrid.tsx:135`、`TerminalLayoutCard.tsx:266` 的 `?? autoRectForIndex(...)` 冗余兜底；拖拽对调后撤回需进入交换模式；`useTerminalView` 的 `swapPaneRects` 命名；`pct` 格式化在两文件重复；`CenterTerminalView.test.tsx` 的 layout mock 额外 `paneIds` 字段；`Tooltip.tsx:301-302` 的 `align` / `sideOffset` 仅改名丢弃；`useTooltip.ts:313` 的 `&& isOpen` 恒真守卫。
- `.adl-layout-card__actions` 基础块与 `--swap .adl-btn` 块的背景/hover 有部分重叠，但属未改动的既有 CSS（不在本轮 diff 内），且 `--swap` 需要继承基础块的 padding/radius/字体/cursor，不构成本轮需修复项。
- 文档 / ADR / GLOSSARY 类漂移按 P5 同步，不进入本轮需修复项。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
