## 范围

- scope：diff-viewer
- phase：r1
- rev：3
- 审查文件：`DiffViewer.tsx`、`InlineDiffViewer.tsx`、`SideBySideDiffViewer.tsx`、`sharedExtensions.ts`、`heavyDegradation.test.ts`、`noGutters.test.ts`、`viewerSync.behavior.test.tsx`（r1-rev3 完整 diff 与当前源码；关联 `diffViewerUtils.ts`、`cmLanguages.ts`、`diffCostTier.ts` 只读核对）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- rev2 F1（low，heavyDegradation 的 inline 重型跳过语言包正则误匹配 useMemo 分支）：已关闭。`heavyDegradation.test.ts:46` 改为 `/if \(isHeavy\) \{\s*setEditorReady\(true\);\s*return;\s*\}/`，并在当前 `InlineDiffViewer.tsx` 中核对：全文件仅 `180-184` 行语言加载 effect 的 `if (isHeavy) { setEditorReady(true); return; }` 命中该模式；`activeLangExtensions` useMemo 的 `if (isHeavy) { return []; }`（`122-125`）缺少 `setEditorReady(true)` 不会命中。删除 effect 的重型早退分支后该正则无其它匹配点，用例会变红，不再依赖 `getLanguageExtensionSync` 的宽泛 `toContain`（第二断言仅作辅助）。修复完整，无新回归。
- rev2 F2（low，两个 viewer 提前返回分支残留不可达的 `if (fileChanged)` 滚动归零死代码）：已关闭。`InlineDiffViewer.tsx:371-378` 与 `SideBySideDiffViewer.tsx:348-356` 的提前返回路径已无内层 `if (fileChanged)`；因 `needsMergeReconfigure` 含 `fileChanged`，提前返回时 `fileChanged` 必为 false，滚动归零仅保留在外层统一路径（Inline `434-436`、SideBySide `403-406`，在 `fileKeyRef.current` 更新之后不再有可达性矛盾）。两处死分支均已删除，修复完整，无新回归。

## 新增发现

- 无。

## 记录不修

- `heavyDegradation.test.ts:45-48` 的 inline 重型守卫仍为源码正则（沿用该文件既有风格，且已能锁定 effect 早退分支）；如后续要更稳可补公共入口行为断言（mock `cmLanguages.getLanguageExtension` 断言重型不调用），不影响本轮结论。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
