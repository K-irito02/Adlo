## 范围

- scope：heavy-diff
- phase：r1
- rev：4
- 审查文件（12）：`diff-viewer/{heavyLineDiff.ts,heavyLineDiff.test.ts,heavyDegradation.test.ts,index.ts}`、`editor/{CodeEditor.tsx,cmCollapsedLines.ts,cmCollapsedLines.test.ts,cmLineNumberHighlights.ts,cmLineNumberHighlights.test.ts,index.ts}`、`regions/right-panel/panels/DiffEditorSection.tsx`、`styles/regions/rightpanel/cm-overrides.css`
- 本轮 rev4 实际变更：对 `*-r1-rev3.diff` / `*-r1-rev4.diff` 逐文件 SHA256 比对，12 个文件中**仅 2 个**与 rev3 不同：`diff-viewer/heavyDegradation.test.ts`（1989→2057）、`styles/regions/rightpanel/cm-overrides.css`（1978→2032）。其余 10 个逐字节一致，只做上下文核对。
- 证据来源（只读 + 只写临时目录）：`.review-diffs/*-r1-rev4.diff`（含 rev1/rev3 对照）、工作区源码、`adlo/frontend/src/styles/themes.css` 与 `tokens.css` 的 token 定义、`adlo/frontend/node_modules/@codemirror/view/dist/index.js`（`.cm-content` 基础盒模型）、仓库根 `test-artifacts/heavy-diff-demo/adlo-heavy-diff-collapsed-final.png`（139151 B，2026/12/13 6:02:46，与 `%TEMP%/opencode/probe-collapse-width.mjs` 的 6:01:44 对得上）、`%TEMP%/opencode/probe-both-themes.mjs`。截图裁切与取色只用 PowerShell `System.Drawing` 写 `%TEMP%/opencode`。
- 未启动 dev server / 浏览器 / CDP，未占用任何端口；未运行任何 vitest / cargo 测试（全部结论可由源码 + 快照 + 现成截图静态判定）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 low（`computeHeavyLineChanges` 断言不带括号，命中 import）：**已关闭**。`heavyDegradation.test.ts:123` 现为 `toContain('computeHeavyLineChanges(')`；全仓该带括号形态在 `DiffEditorSection.tsx` 只出现于 `:187` 的调用（`:20` 的 import 是 `computeHeavyLineChanges,`，无括号）。删掉 `:187` 该行即红，调用级断言成立。`tests-ack-r1-rev4.md:9` 的删除性表述（`:187` 的 `computeHeavyLineChanges(...)`）随之变为真实。
- rev3「记录不修 2」（`collapsedLineRanges` 透传点无断言）：**已采纳**。`heavyDegradation.test.ts:125` 新增 `toContain('collapsedLineRanges={')`；该形态全仓仅 `DiffEditorSection.tsx:542` 一处（`CodeEditor.tsx` 的 props 声明 `:55`、解构 `:80`、消费 `:218` 均不是 `={`)；删掉 `:542` 的传参即红。链路首尾（生产者 `:542` + 消费者 `CodeEditor.tsx:218` 的 `?? []`）现都有守卫。
- rev3「记录不修 1」（`.adl-cm-collapsed-lines` 宽度实测证据待附）：**已附，成立**。
  - `width: 100%; box-sizing: border-box; margin: var(--space-1) 0; padding: 2px var(--space-3)` 与实测自洽：横向 margin 归零后，`width:100%` 的 border-box 宽 = 包含块内容盒宽；`.cm-content` 横向 padding 为 0（CM 基础 `.cm-content { padding: 4px 0 }`，应用侧 `cm-overrides.css:135-141` 只改 padding-top/bottom），故 bar 宽必然等于 content 盒宽——与主代理报告的 `barWidth=474 / contentWidth=474`、`scroller.scrollWidth-clientWidth=0` 完全一致，不存在 `width:100%` 叠加 margin 的溢出路径。
  - 截图像素复核：base 栏行号呈 `--danger` 鲑色（235/238/241），current 栏行号呈 `--success` 绿色（245/248/251），其余行号灰——证明两条着色规则真实命中，虚线折叠条横贯内容区并保留左右 12px 内缩，无裁切。
  - 残留（不入主表）：rev3 要求的 no-word-wrap 一轮仍未实测；但 `width:100%` 与 wrap 模式无关（见「记录不修 2」），代码层无溢出路径。

## 新增发现

- 无。逐条核对如下（不构成 finding）
  - **调用级断言可红**：本轮新增/改写的 `computeHeavyLineChanges(`、`collapsedLineRanges={` 均只命中生产/消费点，删除性推演全部成立；同用例原有 `lineNumberHighlights={` (`:539`)、`adl-cm-line-number--removed` (`:221`)、`--added` (`:230`)、`setTimeout` (`:184`)、`lineMarkerCompartment.reconfigure` (`CodeEditor.tsx:203`) 未受影响，标题「重型确认后异步计算行号标记并下发给 plain 双栏」每条承诺仍有会变红的断言。
  - **宽度修复合理**：`box-sizing: border-box` 显式写死，抵消了「100% + 左右 padding」本会产生的 24px 外溢；纵向留白仍为 `var(--space-1)`，与 rev3 持平。注释「满宽由内容区决定 / 横向留白放进 padding」与实现逐句相符。
  - **主题数值相符**：`themes.css` 亮色 `--success: #15803d` → `rgb(21,128,61)`、`--border-subtle: rgba(34,34,34,0.08)`；暗色 `--success: #4ade80` → `rgb(74,222,128)`、`--border-subtle: rgba(255,255,255,0.08)`；`--danger: #e9967a` 两套一致。主代理报告的 computed style 与 token 定义逐一吻合，`probe-both-themes.mjs` 读取的正是 `data-theme` 切换后的 `color` / `borderTopColor`，与 `themes.css` 的 `[data-theme]` 选择器入口一致。
  - **新回归扫描**：其余 10 个文件与 rev3 逐字节相同；本轮 CSS 只动了 `.adl-cm-collapsed-lines` 一条规则的 width/margin/padding 与注释，未触碰选择器名、未新增重复定义（全仓 `.adl-cm-collapsed-lines` 规则仍只有这一组），`noGutters.test.ts` / `workspace-settings.test.ts` 读取该 CSS 的既有断言不涉及本规则。未发现新回归。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0

### 记录不修

1. **`tests-ack-r1-rev4.md:9` 未收录本轮新增的 `collapsedLineRanges={` 断言**：该行内容仍全部真实（不属失效文案），只是删除性清单未覆盖新断言。建议下一轮顺手补「删掉 `DiffEditorSection.tsx:542` 的 `collapsedLineRanges={…}` 后此用例变红」。不入主表。
2. **no-word-wrap 档的宽度实测仍缺**：`.adl-cm-no-word-wrap .cm-content` 是 `width:auto; min-width:max-content; padding-right:24px`，此时 `width:100%` 的 bar 右缘停在文本 max-content 宽度处，会比 `.cm-line`（`margin-right:-24px`）的背景少 24px——纯观感一致性差异，非溢出；若要两种 wrap 档视觉同宽，需在 no-wrap 下补 `padding-right:24px` 或改用 `margin-inline: 0` + 显式 `inline-size`。本轮不改。
3. **主题 computed style 未落盘**：只有 probe 脚本 + 截图，证据以主代理本轮口头数值为准（已逐项对照 token 定义，全部吻合）。后续复测建议把 probe 返回值写成 `.review-diffs/` 下的 JSON，避免下一轮再靠截图取证。
4. **`:focus-visible` 只设 `border-radius`**：焦点环走 UA 默认，同文件 `.adl-cm-fold-marker:focus-visible` 用的是 `outline: 2px solid var(--accent)`。自 rev2 起存在，非本轮引入，属设计一致性小账。
5. 沿用既有「记录不修」（本轮未变、复核无新反证）：滚动期重复 reconfigure（内联 `flatMap` 未 `useMemo`）、切文件一帧旧标记、单 pane 陈旧 editor ref、`ScrollBox` / `UnchangedLineRun` / `LineNumberHighlight` 零外部 import、`.adl-cm-collapsed-lines` 未收口到 `.adl-cm-editor`、`heavyLineMarkersArmed` / `heavyConfirmed` 重复谓词、`background/border` 复位与 `base.css:101-106` 重复（纯风格）、展开后焦点落回 `body`、两处重复 `readFileSync('../editor/CodeEditor.tsx')`。
