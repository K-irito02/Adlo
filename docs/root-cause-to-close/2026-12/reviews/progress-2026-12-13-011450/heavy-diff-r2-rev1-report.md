## 范围

- scope：heavy-diff
- phase：r2
- rev：1
- 审查文件（12）：`diff-viewer/{heavyLineDiff.ts,heavyLineDiff.test.ts,heavyDegradation.test.ts,index.ts}`、`editor/{CodeEditor.tsx,cmCollapsedLines.ts,cmCollapsedLines.test.ts,cmLineNumberHighlights.ts,cmLineNumberHighlights.test.ts,index.ts}`、`regions/right-panel/panels/DiffEditorSection.tsx`、`styles/regions/rightpanel/cm-overrides.css`
- 本轮变更判定：对 12 个文件逐一做 `*-r1-rev4.diff` / `*-r2-rev1.diff` SHA256 比对，**12/12 完全相同**（`SAME`）；`commits-r1-rev4.txt` 与 `commits-r2-rev1.txt` 长度一致。即本 rev 相对于 R1 收尾状态无代码改动，本轮为「清理项定向复核 + 抗噪复查」。
- 证据来源（只读）：`.review-diffs/manifest-r2-rev1.md`、`.review-diffs/*-r2-rev1.diff`、工作区源码（绝对路径）、`frontend/node_modules/@codemirror/{state,view,merge}/dist/index.js`、`src/styles/{base.css,tokens.css,themes.css}`、`src/app/i18n/{types.ts,formatT.ts,useTCopy.ts}`。未启动 dev server / 浏览器 / 端口；未运行任何测试（结论均可由源码 + 快照 + 依赖源码静态判定）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上一轮（r1 rev4）主表 finding：**0 条**，无未关闭项。本轮 12 个文件与 rev4 逐字节相同，rev4 的两条关闭结论仍成立：
  - `computeHeavyLineChanges` 断言已带括号（`heavyDegradation.test.ts:123` 现为 `toContain('computeHeavyLineChanges(')`），全仓带括号形态只命中 `DiffEditorSection.tsx:187` 调用。
  - `collapsedLineRanges={` 透传断言已补（`heavyDegradation.test.ts:125`），全仓该形态只命中 `DiffEditorSection.tsx:542`。
- rev4「记录不修」5 条（本轮关注项）复核结论，逐条见末尾「记录不修」编号 1–6；均为**仍成立**，其中 4（无消费方 type 再导出）新增 barrel 约定反证，维持记录而非清理。

## 新增发现

- 无。以下为专项核对（不构成 finding）：
  - **诊断日志**：12 个文件对 `console.*` / `debugLog` 零命中，本轮无「应删或降级」的日志。
  - **死代码 / 重复分支**：`heavyLineDiff.ts:83-91` 的「双侧都为空」早退分支与 `:95-103` 的「base 为空」分支，对 `('','')` 产出逐字段相同的对象（`removed/added` 皆空、`unchangedRuns: []`、两个 count 为 0），前者可删且行为不变；纯冗余，非缺陷。
  - **重复谓词**：`heavyLineMarkersArmed`（`DiffEditorSection.tsx:173-176`）已含 `!!changePreview`，effect 内 `:178` 再判 `!changePreview`；后半句同时承担 `setTimeout` 回调内取 `changePreview.baseContent` 的 TS 收窄，不能当纯冗余守卫直接删。
  - **重复守卫**：`CodeEditor.tsx:183-195` 与新增 `:197-224` 两处 effect 的 `viewRef.current` 守卫形状相同，属同文件既有写法，非新增冗余。
  - **多余类型断言**：`CodeEditor.tsx:219` 的 `(t.cmFoldNoChanges as string)`；`t: CopyDict = Record<CopyKey, string>`（`i18n/types.ts:5`），同文件 `:121` 同一字段直接赋值不加断言 → 断言无作用。
  - **CSS 重复**：新增 `.adl-cm-collapsed-lines`（`cm-overrides.css:228-277`）与轻量档 `@codemirror/merge` 的 `.cm-collapsedLines`（`cmTheme.ts:408-433`、`cm-overrides.css:399-430`、`diff-viewer.css:237-266`、`editor-content.css:219-248`）在虚线 + `::before/::after` + 0.8em + muted 色 + hover 换字色上一致，是同一形态的第 4 份拷贝；共用类名可只写差异项（`width/box-sizing/padding/text-align`）。
  - **未消费字段**：`HeavyLineChanges.baseLineCount/currentLineCount` 由 `computeCollapsedUnchangedRangePairs` 读取；`LineNumberHighlight` 的 `lines/className` 均被 builder 消费；无「只排障不消费」字段。
  - **折叠/行号接线**：`CodeEditor.tsx:203/215` 两个 compartment 与 `baseExtensions` 中的 `lineMarkerCompartment.of([])` / `collapsedLinesCompartment.of([])`（`:144-145`）配对正确；`@codemirror/state` 的 `applyTransaction` 在 `Compartment.reconfigure` 与 `StateEffect.reconfigure` 两条路径都会搬运 `conf.compartments`（`state/dist/index.js:2584-2607`、`1973-1978`），故 `@uiw/react-codemirror` 的整表 reconfigure 不会清空这两个 compartment，不存在「切 wrap/主题后着色与折叠条消失」的接线缺口。
  - **测试有效性**：本轮新增/改写的源码字符串断言逐条删除性推演仍成立（`computeHeavyLineChanges(`、`collapsedLineRanges ?? []`、`collapsedLinesCompartment.reconfigure(`、`createScrollSync(`/`controller.attach()`、`lineNumberHighlights={`/`collapsedLineRanges={`、`lineMarkerCompartment.reconfigure`、两处行号类名、`setTimeout` 均只命中生产/消费点，不命中 import）；`heavyLineDiff.test.ts` 与 `cm{CollapsedLines,LineNumberHighlights}.test.ts` 的每个用例都能指出会变红的断言，`tests-ack-r2-rev1.md` 中 heavy-diff 各条行号已抽样复算（源码行 = diff 行 − 6），除记录不修 9 外一致。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0

### 记录不修

1. **滚动期折叠装饰重复 reconfigure（仍成立，可选优化）**：`DiffEditorSection.tsx:542-546` 内联 `heavyCollapsedRanges?.flatMap(...)` 每次父渲染产新数组 → `CodeEditor.tsx:209-224` 的 effect 每次重配 decorations。建议 `useMemo` 到 `[heavyCollapsedRanges]`；`lineNumberHighlights` 已 memo（`:215-233`），折叠侧未 memo。
2. **切文件一帧旧标记（仍成立）**：`changePreview` 切换后、`setTimeout(0)` 落地前，旧 `heavyLineChanges` 仍下发给新文档；`cmLineNumberHighlights.ts:34` 与 `cmCollapsedLines.ts:49` 的 `doc.lines` 边界守卫是该帧唯一防线（越界 `doc.line()` 会抛错），必须保留。
3. **单 pane 陈旧 editor ref（仍成立）**：删除型只渲染 base（`heavyPreviewLimits.ts:80-92`），`heavyCurrentEditorRef` 可能仍指向已卸载 view 的 `.cm-scroller`（detached DOM 仍可被 `querySelector` 命中），`DiffEditorSection.tsx:200-214` 会 attach 到游离元素直至 `detach`；无可观测错误，属残留。
4. **三处无消费方 type 再导出（复核仍零外部 import，维持记录）**：`diff-viewer/index.ts:3` 的 `ScrollBox`、`:20` 的 `UnchangedLineRun`、`editor/index.ts:8` 的 `LineNumberHighlight`。三者分别是被导出签名引用的类型（`createScrollSync` 形参、`HeavyLineChanges.unchangedRuns` 元素、`CodeEditorProps.lineNumberHighlights` 元素），且同一 barrel 的 `PreviewDiffRange`（`index.ts:6`）、`DiffViewerProps`（`:1`）同样零消费 → 属 barrel 导出全 API 面的约定，不按死代码删除。
5. **折叠 CSS 未收口（仍成立）**：`.adl-cm-collapsed-lines`（`cm-overrides.css:238-277`）不在 `.adl-cm-editor` 之下，而同文件同形态规则（`:399-430`）与行号新规则（`:229-235`）均限定 `.adl-cm-editor`；另含与 `base.css:93-106` 重复的 `border: 0` / `background` / `cursor: pointer` / `font-family: inherit`，以及 flex 默认值 `gap: 0`。
6. **no-wrap 档宽度仍未实测（代码未变）**：`.adl-cm-no-word-wrap .cm-content` 为 `width:auto; min-width:max-content`，此时 `width:100%` 的折叠条停在文本 max-content 宽度，右缘比 `.cm-line`（`margin-right:-24px`）背景少 24px；纯观感，非溢出（`box-sizing: border-box` + 横向 margin 0 已消除溢出路径）。
7. **`:focus-visible` 只设 `border-radius`（`cm-overrides.css:258-260`）**：焦点环走 UA 默认；同文件 `.adl-cm-fold-marker:focus-visible` 用 `outline: 2px solid var(--accent)`（`:392-397`），属自 rev2 起的设计一致性小账。
8. **展开后焦点落回 `body`**：widget DOM 被重配替换，键盘用户丢失焦点位置；可用性缺口，非本轮回归。
9. **`tests-ack-r2-rev1.md:23-24` 行号漂移**：`cmCollapsedLines.ts` 实际 `.range(...)` 在 `:56`、`EditorView.decorations.of(...)` 在 `:61`，ack 写 `:55`/`:60`（文件 rev1→rev2 增 3 行注释后未重生成）；删除性结论本身仍成立（删 `:56` 后无 widget、删 `:61` 后不返回 decorations，对应用例都会变红），仅行号需下一轮随快照重生成。
10. **`CollapsedLinesWidget.eq`（`cmCollapsedLines.ts:20-22`）只比 `count`/`label` 不比 `onExpand`**：CM 复用 DOM 时会保留首次 widget 的 click 闭包。当前唯一调用端为 `useCallback` 稳定引用（`DiffEditorSection.tsx:165-172`），今日无可观测行为；若将来传入内联回调会点到旧回调。
11. **同文件 5 条 `@features/diff-viewer` import（`DiffEditorSection.tsx:14-25`）**：既有 1 条 + 新增 4 条可合并，纯风格。
12. **两处新用例在各自 `it` 内重复 `readFileSync('../editor/CodeEditor.tsx')`**（`heavyDegradation.test.ts:107,119`），纯风格。
