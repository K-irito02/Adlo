## 范围

- scope：diff-viewer
- phase：r2
- rev：2
- 审查文件：`DiffViewer.tsx`、`InlineDiffViewer.tsx`、`SideBySideDiffViewer.tsx`、`sharedExtensions.ts`、`heavyDegradation.test.ts`、`noGutters.test.ts`、`viewerSync.behavior.test.tsx`（r2-rev2 完整 diff 与当前源码）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 已关闭 — F1（`DiffViewer.tsx` 内层三元不可达 `: null`）：当前源码 `DiffViewer.tsx:77-80` 已简化为 `confirmTick === heavyConfirmKey(workspaceId, fileKey)`，外层 `fileKey !== undefined` 判定保留，`fileKey` 已被窄化为 string，无不可达分支。
- 已关闭 — F2（`noGutters.test.ts:10` 旧「构造期选项」口径）：当前源码 `noGutters.test.ts:10` 已改为「merge 变更条由 `gutter` 选项控制（切换行号时原位 reconfigure）」，与 35-41 行守卫及 `SideBySideDiffViewer.tsx:393-397` 的 `mv.reconfigure` 一致。
- 已关闭 — F3（`viewerSync.behavior.test.tsx` 标题/注释承诺超过断言）：当前源码 `viewerSync.behavior.test.tsx:364` 标题已改为「reuses viewers when optional extensions are omitted or callback props change identity」，与两段断言（省略 `extensions`、调整 callback 引用后 editor DOM 身份不变）相符；98 / 139 行注释已改为「跨语言切换仍复用同一实例/MergeView（语言扩展异步加载），不销毁编辑器/实例」，不再承诺未断言的 extensions 复用或断言外语言重配。

## 新增发现

- 无。复核 `DiffViewer.tsx` 稳定 `EMPTY_EXTENSIONS` 默认参数与改后确认判断、`noGutters.test.ts` 删除 `mergeViewEffectDeps` 后的守卫、`heavyDegradation.test.ts` 的 forceParsing 依赖守卫，均无新死代码、注释漂移或测试文案失配；未重复报告 R1 已关闭设计。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0。

<!-- 返回前运行：pnpm --dir adlo run review:report -- check <本文件>（退出码 0 才算完成） -->
