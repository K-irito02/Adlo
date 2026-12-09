## 范围

- scope：fold-titles
- phase：r1
- rev：2
- 文件（11）：`diff-viewer/{InlineDiffViewer,SideBySideDiffViewer}.tsx`、`diff-viewer/{nativeFoldTitles.dom.test.ts,nativeFoldTitles.test.ts,sharedExtensions.ts}`、`editor/{CodeEditor.tsx,FoldTooltipOverlay.tsx,cmFoldGutter.ts,cmTheme.ts,useFoldMarkerAutoHide.ts,useFoldTooltipState.ts}`
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-09-212417.md` 事项 5
- 验证方式：只读快照 diff + 只读源码；对 11 个 `*-r1-rev2.diff` 与 rev1 同名快照做 SHA256 逐对比（全部 SAME），并逐份复读 diff；未运行测试、未启动服务、未执行 git。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- rev1 主表无 finding（首选轮结论「需修复项：0」），本轮无待关闭项。
- rev1「记录不修」4 项复核后维持原判（见下），无一项属于本轮改动引入的死代码 / 无效守卫 / 失效注释。

## 新增发现

- 无。

核对结论（非 finding）：

1. **与 rev1 完全一致，无回归**：11 个 diff 文件 rev1/rev2 的 SHA256 全部相同，说明本 scope 源码在 rev2 修复轮未被改动；rev1 已验证的实现结论（原生 title 落 DOM、`FoldMarker.eq` 纳入 title、重建/重配路径保留 `foldTitles`、`nativeTitles` 仅两个 diff viewer 传入、CodeEditor 保持自定义 tooltip）继续成立。
2. **未受其它 scope 修复影响**：
   - 公共扩展函数 `buildSharedExtensions` / `createFoldGutterExtension` / `useFoldMarkerAutoHide` / `useFoldTooltipState` 仅由本 scope 文件定义与消费（全仓 `buildSharedExtensions` 消费者只有两个 diff viewer），其它 scope 的 rev2 改动不涉及这些模块。
   - i18n：本轮其它 scope 只改 `i18n/{zh-CN,en-US}/environment.ts`（首启向导文案），与 `changesCollapseToLine` / `changesExpandToLine`（`changes.ts`）和 `t.expand`（`common.ts`）无交集；四项 key 在当前源码中仍存在且文案未变。
   - 其它 scope 改动的文件（fxtranslate / translate crate / 内置翻译插件 / 首启向导 / 导航高亮）与本 scope 的 diff-viewer、editor 模块无导入或调用关系。
3. **断言措辞**：`claims-r1-rev2.md` 未新增本 scope 的绝对断言；本轮新增注释（`FoldTitles`、`nativeTitles`、原生 title 模式说明）均与最终分支一致。

## 记录不修

- [测试加固，可选，延续 rev1] `nativeFoldTitles.dom.test.ts:57-68` 自注册 `EditorState.phrases.of({ unfold: '展开' })`，不经过 `useFoldTooltipState` 的 `nativeTitles` 分支；删掉 nativeTitles 修复后该用例仍绿，真正兜底的是 `nativeFoldTitles.test.ts` 的源码文本锁。删除 viewer 内单处 `foldTitles` 实参也不会让用例变红。现状有 DOM 锁 + 文本锁，可接受。
- [文档漂移，P5] `docs/design-system/components/components.md:465`、`docs/design-system/foundations/themes.md:48` 仍称 fold gutter tooltip 走 `FoldTooltipOverlay`；变更面板已改为原生 title，留 P5 同步。
- [预存，不在本轮范围] `.cm-foldPlaceholder` 的 `aria-label` 仍取 CodeMirror 英文默认 `folded code`（`getPhrasesExtension` 未映射该 phrase）；既有 i18n 缺口，与本次 title 改动无因果。
- [可选优化] `nativeTitles` 模式下 `useFoldTooltipState` 仍在每次 `mousemove` 调用 `computeTooltipFromEvent`（含 `getBoundingClientRect`）后丢弃结果；无功能影响。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
