## 范围

- scope：frontend
- phase：r1
- rev：2

- 审查 27 个 frontend 归属文件（清单以 `.review-diffs/manifest-r1-rev2.md` 为准）：本轮 rev2 实际变更 5 个文件（`dev/previewWorkspaceService/files.test.ts`、`src/app/features/preview/openByMethod.ts`、`src/app/features/preview/__tests__/openByMethod.test.ts`、`src/shared/ipc/searchIgnore.ts`、`src/shared/ipc/__tests__/searchIgnore.test.ts`）；其余 preview files/search、四端桥接（http/tauri/mock/preview/shared ipc/types）、`file-tree` / `workspace-file-tree` UI、CSS 与样式锁在本 rev 与 rev1 相同，已按 rev2 快照复核无新增回归。
- Spec 轴复核：#16 故事 1–23 与 Implementation Decisions 在 frontend 侧保持满足——引用式/目录式本地链接经 `ensureWorkspacePathLoaded` 路径链加载后揭示或回退打开，文件名检索走 `searchFileNames` 四端桥接契约，preview `listTreeChildren`/`searchFileNames` 无节点预算且与后端同语义，忽略树/文件树加载延迟 150ms + 最短 300ms 的既有实现与测试未受 rev2 改动影响。
- Standards 轴复核：删除死导出与旧流程注释后，前端范围内 `revealWorkspaceDirectory` / `sortGitignoreRuleSets` / `collectGitignorePathsFromTree` 均无残留引用；无硬编码 UI 文案或新增蓝色提示色；CSS 计算样式证据沿用 progress 文件 63–66 行亮/暗 `ui-probe` 实测（值匹配 `--text-secondary` / `--text-muted` / `--danger`，对应新增规则未在 rev2 改动），本次未启动任何 dev server/端口。
- 未运行测试套件；对 rev2 改动用例做了删除性推演（见上轮关闭情况与记录不修）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 [low 正确性] preview 无预算/完整树用例标题承诺过强：**已关闭**。`files.test.ts` 已将标题改为「returns every direct child sorted」与「returns the complete tree for a multi-level fixture」，fixture 规模（302 项 / 26 节点）与标题一致，不再声称区分旧 200k 上限或「无预算」；真实 21 万节点完整返回由 progress 文件 P3 三工作树探针记录（root/nested/legacy totalNodes 209510/217225/187100）覆盖，符合上轮降级方案。
- F2 [low 死代码] `revealWorkspaceDirectory` 失去生产调用方：**已关闭**。`openByMethod.ts` 已删除该导出及仅覆盖它的测试；全前端检索无该符号引用；`openMarkdownFileLink` 保留 `ensureWorkspacePathLoaded` → `findTreeNode` → 目录/文件揭示 → `openFileByMethod(..., { skipChainLoad: true })` 的单一链路，异步 await 后均重新读取 store 状态，失败回退与防重复链加载用例仍在（删除缺失文件回退分支或目录形回退分支会用例变红）。
- F3 [low 死代码/注释漂移] `sortGitignoreRuleSets` 死导出与旧流程头注释：**已关闭**。函数与对应测试已删除，无残留引用；文件头注释已改为当前实际消费者（mock 桥、preview dev 服务、忽略树勾选/持久化辅助）并注明文件名检索已迁移到后端同语义实现；`GitignoreRuleSet` 收窄为非导出本地类型，preview `search.ts` 本地同形类型注释一致。

## 新增发现

- 无。

## 记录不修

- 可选清理（非 rev2 引入，不影响行为/不进入主表）：`adlo/frontend/src/app/features/preview/__tests__/openByMethod.test.ts:18,39-50` 中 `workspaceTreeLoadedDirs` Proxy 与 `loadedDirsByWorkspace` 未被任何用例或被测代码读取，属 rev1 遗留的无效测试脚手架，后续可顺手移除。
- 流程备注（非代码 finding）：`.review-diffs/tests-ack-r1-rev2.md` 中 frontend 改名/新增用例条目仍为 `[ ]`，需主代理按流程回填/运行 red-proof；经阅读断言，这些用例均有与标题一致的可失败断言（删去对应实现分支或回退保护会变红）。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0
