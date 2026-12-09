## 范围

- scope：fold-titles
- phase：r2
- rev：1
- 文件（11）：`diff-viewer/{InlineDiffViewer,SideBySideDiffViewer}.tsx`、`diff-viewer/{nativeFoldTitles.dom.test.ts,nativeFoldTitles.test.ts,sharedExtensions.ts}`、`editor/{CodeEditor.tsx,FoldTooltipOverlay.tsx,cmFoldGutter.ts,cmTheme.ts,useFoldMarkerAutoHide.ts,useFoldTooltipState.ts}`
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-09-212417.md` 事项 5
- 验证方式：只读 `*-r2-rev1.diff` 快照 + 工作区源码；对 11 个 r2-rev1 diff 与同名 r1-rev4 快照做 SHA256 逐对比（全部 SAME，说明本 scope 自 R1 零问题后未再改动）；未运行测试套件、未启动服务、未执行 git。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R1 rev1 主表无 finding（需修复项 0）；R1 rev2 主表无 finding（需修复项 0）。本轮无待关闭项。
- R1「记录不修」4 项复核后维持原判（均为可选优化 / 测试加固 / 文档漂移 / 预存 i18n 缺口，不属本轮引入的死代码、无效守卫或失效注释），逐项见下方「记录不修」。

## 新增发现

- 无。

核对结论（非 finding，逐条对应 R2 清理重点）：

1. **死代码 / 未使用分支：无。** `nativeTitles` 的 4 个读取点均可达且被消费（`FoldTooltipOverlay.tsx:31` 传参、`:161` 渲染门；`useFoldTooltipState.ts:67` 形参、`:122` 观察者门、`:162` 占位符门、`:194` gutter 结果门、`:283` 依赖数组）；两个 diff viewer 传 `true`、`CodeEditor.tsx:214` 不传，两条分支都有真实消费方。`foldTitles` 传入的三个出口也都被消费（`cmFoldGutter.ts:35/46/57`、`sharedExtensions.ts:37/51`、`useFoldMarkerAutoHide.ts:50/167/191`；viewer 侧 `InlineDiffViewer.tsx:93/146/265`、`SideBySideDiffViewer.tsx:94/151/286/314`）。
2. **native 模式下仍有无用计算（维持 R1 记录的可选优化）。** `useFoldTooltipState.ts:193` 在每次 gutter `mousemove` 调 `computeTooltipFromEvent`（含 `getGutterRowAtY` 的 `getBoundingClientRect` 与 `foldedRanges` 遍历），结果在 `:194` 因 `!nativeTitles` 被丢弃；native 模式下 `tooltipVisibleRef` 恒为 `false`（仅在 `!nativeTitles` 分支置 true、清理时置 false），因此无行为影响，纯冗余计算。评估结论：属「可选优化」而非死代码/无效守卫，按 review-brief §5 复审收敛规则留在「记录不修」，不进主表。
3. **冗余守卫：无重复空串回退。** `cmFoldGutter.ts:24` 的 `if (this.title)` 是 `string | null` 的 null 守卫（`initialSpacer` 与未传 `titles` 的 CodeEditor 路径产生 `null`，见 `:65`、`:46/:57`）；i18n 文案不会产生空串，且全仓仅 `cmFoldGutter.ts:25` 一处写 `marker.title`（grep 复核），不存在第二处空串回退。`FoldMarker.eq`（`:31`）纳入 title，语言切换时能触发 marker 重建，与两套文案一致。
4. **遗留诊断日志 / 临时样式：无。** `features/diff-viewer/` 与 `features/editor/` 下无 `console.*`（grep 零命中）；本 scope 无 CSS 文件改动，`cmTheme.ts` 仅新增 phrase 映射，无临时样式或调试残留。
5. **无用防御 / 投机抽象：无新增。** `FoldTitles` 的可选参数有真实缺省消费方（`CodeEditor.tsx:126/172` 调 `createFoldGutterExtension()` 不传 titles），非投机抽象；`FoldTitles` 仅两个字段，均被 `lineMarker` 两个分支使用。`lineMarker` 的 `try/catch` 为既有实现，未在本轮改动。
6. **测试有效性（R1 已记录，维持）。** `nativeFoldTitles.test.ts` 5 条为源码字符串接线锁，单删某处实参不会变红；真正的行为锁在 `nativeFoldTitles.dom.test.ts:47-55`——删除 `cmFoldGutter.ts:24-26` 的 `marker.title = this.title` 后 `markerTitles` 不再含 `fold-to-3`，`toContain` 断言变红。`:57-68` 的占位符用例自注册 `EditorState.phrases`，不经过 `nativeTitles` 分支，删修复后仍绿（R1 已记录为可接受，另由源码文本锁兜底）。维持，不新增处理。

## 记录不修

- [可选优化，延续 R1] native 模式下 `useFoldTooltipState.ts:193-207` 仍计算并丢弃 gutter tooltip。无功能影响；若要清理，可把该段置于 `if (!nativeTitles)` 内（native 模式 `tooltipVisibleRef` 恒 false，行为等价）。按复审收敛规则不升级为主表项。
- [测试加固，可选，延续 R1] `nativeFoldTitles.dom.test.ts:57-68` 未走 `useFoldTooltipState` 的 `nativeTitles` 分支；可补「native 模式下折叠后 placeholder title 仍存在」的组件级行为断言。现状有 DOM 锁 + 文本锁，可接受。
- [风格，可选] 两个 viewer 的 `foldTitles` useMemo（`InlineDiffViewer.tsx:62-68`、`SideBySideDiffViewer.tsx:64-70`）为 6 行同形重复，可提取共享工厂；`nativeFoldTitles.dom.test.ts:21` 内联 `{ fold; unfold }` 未复用 `FoldTitles`。均为风格项，且文本锁按现状断言两处 `formatT`，暂不动。
- [非问题说明] `CodeEditor.tsx:108` 的 `unfold: t.expand` 在非 native 路径会被 `useFoldTooltipState` 移除 placeholder title，无用户可见效果；该字段在 `CmPhrases` 为必填（`cmTheme.ts:484`），保留用于满足类型并服务变更面板，不按死代码处理。
- [文档漂移，P5] `docs/design-system/components/components.md`、`docs/design-system/foundations/themes.md` 仍称 fold gutter tooltip 走 `FoldTooltipOverlay`；变更面板已改原生 title，留 P5 同步。
- [预存，不在本轮范围] `.cm-foldPlaceholder` 的 `aria-label` 仍为 CodeMirror 英文默认（`getPhrasesExtension` 未映射该 phrase），与本次 title 改动无因果。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
