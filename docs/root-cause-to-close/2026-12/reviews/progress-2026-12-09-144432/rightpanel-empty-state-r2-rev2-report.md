## 范围

- scope：rightpanel-empty-state
- phase：r2
- rev：2
- 审查文件（只读本轮 `.review-diffs/*-r2-rev2.diff`，未复用旧快照，未跑 git 命令）：
  - `adlo/frontend/src/styles/regions/rightpanel/tree-shared.css`
  - `adlo/frontend/src/styles/regions/rightpanel/search-panel.css`
  - `adlo/frontend/src/styles/preview-loading-empty-state.test.ts`
  - `adlo/frontend/src/app/regions/right-panel/FileNavigatorShell.tsx`
  - `adlo/frontend/src/app/regions/right-panel/panels/ChangesTreePanel.tsx`
  - `adlo/frontend/src/app/regions/right-panel/outlinePanelWiring.test.ts`
- 未运行测试套件、dev server 或浏览器，未占用端口。判断依据为本轮 diff、工作区最终源码（CSS 层叠、DOM 结构、测试提取器语义）与进度文件记录的 `ui-probe` 实测结论。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，重复基线 `text-align` 并锁进测试）：**已关闭**。
  - `.adl-empty-hint--fill`（`tree-shared.css:241-247`）现为 `flex:1 / min-height:0 / display:flex / align-items:center / justify-content:center`，无 `text-align`；`.adl-multitree__empty`（`:278-285`）同理。基线 `.adl-empty-hint`（`:227-235`）的 `text-align: center` 仍在。
  - `preview-loading-empty-state.test.ts:185-209` 的两段断言体只校验四项布局属性，删除了原 `:196` / `:208` 的 `text-align` 断言；基线锁 `:172-183`（含 `text-align: center`）保持不动。
  - 无回归：两个类名均与 `.adl-empty-hint` 同挂一个元素（`FileNavigatorShell.tsx:1057`、`ChangesTreePanel.tsx:198`），删掉的声明与原值同源，计算样式不变；`.adl-multitree__empty` 的四个渲染点（`SectionTreeShell.tsx:95-97`、`BrowserNavigator.tsx:421/422`、`:425-432`、`BrowserOpenTabFlatList.tsx:89-91`、`MultiWorkspaceBrowser.tsx:16-22`）子节点全是 `.adl-empty-hint`，包装层原本就没有命中对象。
- F2（low，测试注释「search-panel 已无覆盖」失真）：**已关闭**。
  - `preview-loading-empty-state.test.ts:234-236` 改为「search-panel 有一条布局覆盖（`.adl-search-results-wrap > .adl-empty-hint` 的 margin-block），字号/颜色/行高/居中仍只在基线」，与 `search-panel.css:85-89` 一致。
  - 同处新增 `:237-239` 的 `searchPanelCss` 规则计数 `toBeGreaterThan(0)`；「面板规则只覆盖布局」循环（`:227-233`）保留。

## 新增发现

- 无。本轮仅删两条冗余声明、同步两条断言与一处注释，未引入新的布局/契约变化。

## 专项核对（均无 finding）

- **换行逐行居中仍来自基线**：`tree-shared.css:234` 的 `text-align: center` 未被本轮触碰；`.adl-empty-hint--fill` 只是 `display:flex` 的两轴居中包装，正文仍是该元素自身文本，仍继承同一元素上基线声明的 `text-align`。`search-panel.css:85-89` 同理只有 `margin-block: auto`。进度文件 `:105`（`changesOutline: class=adl-empty-hint--fill, display=flex, lineCenters=[90.5, 90.5]`）的多行居中实测在本轮后仍成立——删掉的声明与基线同值，计算样式不变，无需重跑探针。
- **CSS 锁仍可证伪（删除性推演）**：删 `.adl-empty-hint--fill` 规则 → `:188-197` 的 `some` 为假变红；删其中 `flex:1` / `display:flex` / `align-items` / `justify-content` 任一 → 同断言变红；删 `.adl-multitree__empty` 规则同理（`:199-208`）。删 `.adl-multitree-scroll > .adl-multitree` 的 `min-height:100%` → `:211-217` 变红。删 `search-panel.css` 的 `margin-block:auto` → `:219-225` 与新增的计数断言 `:237-239` 同时变红。未见「锁住已不存在规则」或断言与规则体不符。
- **接线锁逐字一致**：`outlinePanelWiring.test.ts:74-75` 的两条 `className="adl-empty-hint adl-empty-hint--fill"` 与 `FileNavigatorShell.tsx:1057`、`ChangesTreePanel.tsx:198` 完全相同；删任一 JSX 类名即变红。
- **注释与实现仍相符**：`tree-shared.css:224-226`（换行逐行居中靠 `text-align`）、`:237-240`（fill 只负责两轴居中，水平居中归基线）、`:265-269`（嵌套树高度下限）、`:274-277`（整树空态消费剩余高度）在删除声明后描述依旧准确；`outlinePanelWiring.test.ts:72-73`、`preview-loading-empty-state.test.ts:186-187` 无绝对化失实断言。
- **跨 scope 记录跟进**：R2 rev1 记录不修的 `files-panel-core.css` 旧 `.adl-plugin-tree__empty-hint--fill` 重复 `text-align`，按进度文件 `:129`（删除三处重复 `text-align`）已随本批收口；`files-panel-core.css` 属 `plugin-panel`，由该 scope 复核。

## 记录不修

- `.adl-empty-hint--fill`（`tree-shared.css:241-247`）与 `.adl-multitree__empty`（`:278-285`）仍重复 `flex/min-height/display/align-items/justify-content` 五项：角色与内距语义不同（段落修饰类 vs 布局包装，内距 16px/8px vs `space-2 space-3`），合并会耦合两个独立演进点，属可读性重复（沿用 R2 rev1 结论）。
- 两条规则的 `min-height: 0` 属防御性残留，无测试锁定，删与不删渲染一致（沿用 R2 rev1 结论）。
- `tree-shared.css:274-276`「固定高度的工具栏」实测为 `min-height`（`files-navigator.css:19`、`:25`），并非严格定高，且复述了调用点清单；措辞精度问题，下次触碰该行时改为「不参与剩余高度分配的工具栏」并去清单。
- `MultiWorkspaceBrowser.tsx:12-25` 仍零消费方（仅 `workspace-browser/index.ts` 导出），不在任何 scope 内，留 P5 / 后续清理。
- `preview-loading-empty-state.test.ts:188-209` 两段断言体逐字复制，可提取小 helper；纯风格。
- 证据说明：本轮未实跑测试与浏览器；F1/F2 属静态可证项（源码层叠 + 提取器口径 + 删除性推演），运行时居中结论沿用进度文件已记录的 `ui-probe` 实测。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
