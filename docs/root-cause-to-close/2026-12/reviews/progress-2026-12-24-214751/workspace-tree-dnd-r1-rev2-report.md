## 范围

- scope：workspace-tree-dnd
- phase：r1
- rev：2
- 归属文件：`adlo/frontend/src/app/features/workspace-file-tree/useWorkspaceTreeDnd.ts`（rev2 diff 与 rev1 逐字节一致，SHA256 相同）、`adlo/frontend/src/app/features/workspace-file-tree/__tests__/workspaceTreeDnd.test.ts`（rev2 改动：新增 `unreadable.children` getter 守卫）
- 只读上下文：`manifest-r1-rev2.md`、`tests-ack-r1-rev2.md`、`workspace-tree-dnd-r1-rev1-report.md`、`MultiWorkspaceFileTree.tsx`（调用方 `useWorkspaceTreeDnd(workspaces, orderedTreeData)`）、`docs/root-cause-to-close/2026-12/progress-2026-12-24-214751.md` 事项 2 需求真源
- 实跑：`pnpm --dir adlo/frontend run test:one -- src/app/features/workspace-file-tree/__tests__/workspaceTreeDnd.test.ts`（`Test Files 1 passed (1)` / `Tests 8 passed (8)`）；`pnpm --dir adlo/frontend run typecheck`（通过）。未起 dev server / 浏览器，无后台进程残留。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，测试有效性：标题「不遍历整棵树」缺会失败的守卫断言）— **已关闭**。
  - 位置：`adlo/frontend/src/app/features/workspace-file-tree/__tests__/workspaceTreeDnd.test.ts:64-90`。
  - 验证：rev2 新增 `unreadable`（directory，`children` 由 `Object.defineProperty` getter 提供，读取即 `throw new Error('findNodeInfoByPath must not read unrelated subtrees')`）并追加到根层 `treeWithDecoy`。`findNodeInfoByPath` 两次查询（`src/app.ts`、`README.md`）均由 `currentLevel.find()` 命中目标即止，只读取路径经过的兄弟数组，不读 `unreadable.children`，8/8 通过。删除性推演：若实现改为旧 `buildNodeMap` 式全树遍历（访问 `node.kind === 'directory'` 节点的 `children`），遍历到根层 `unreadable` 时读取 `children` getter 即抛错，两个 `toEqual` 断言均失败；从根出发的任何整树遍历都无法绕过该 getter，故标题「按路径定位嵌套节点（不遍历整棵树）」的承诺已由可观察断言锁住。
  - 修复未引入副作用/类型问题：getter 只读抛错、不修改夹具；无 `as unknown as`、无私有方法直调、无对象原型链键查找，测试夹具类型 `Object.defineProperty` 后仍满足 `WorkspaceTreeNode[]` 且 `tsc --noEmit` 通过；`tests-ack-r1-rev2.md` 第 12 条关于新增 getter 守卫的说明属实。
  - 源码无回归：`useWorkspaceTreeDnd.ts` 的 rev2 diff 与 rev1 diff 哈希相同（`EF05DF29…`），本轮未改实现；重新核对完整 diff 后，事项 2 的「拖拽按路径按需解析、模式切换不随节点数增长」实现与 rev1 一致。

## 新增发现

- 无。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0

## 记录不修

- 可选加固（不阻塞）：新单测锁住的是导出纯函数 `findNodeInfoByPath` 不遍历无关子树；若未来有人保留该导出却在 `useWorkspaceTreeDnd` hook 内恢复挂载期全树建 Map，现单测不会变红（需 hook/组件级渲染用例才能观察挂载成本）。当前生产代码仅 `useWorkspaceTreeDnd.ts:227` 调用该函数，全仓 grep 无 `buildNodeMap` / `nodeMapRef` 残留，上轮 F1 所给建议 (2) 已落实。
- 范围外只读核对：`useBrowserTreeDnd.ts` 仍为挂载期 `nodeMap` 全量构建，属 browser-tree 既有实现、不在本轮 diff/scope，不报。
- 跨 scope 注释核对：`useWorkspaceTreeDnd.ts:83` 注释「按相对路径在目录树中逐段定位节点（用于拖拽时按需解析，避免挂载时遍历全树建 Map）」与实现一致；全仓无旧 `buildNodeMap` 引用/失效注释。`docs/root-cause-to-close/2026-12/progress-2026-12-24-214751.md` 属文档工件，留 P5 统一同步，本轮不审。
