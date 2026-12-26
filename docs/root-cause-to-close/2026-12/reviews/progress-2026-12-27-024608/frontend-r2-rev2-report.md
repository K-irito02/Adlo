## 范围

- scope：frontend
- phase：r2
- rev：2
- 说明：仅复审本 scope 在本轮变化的 6 个文件（`files.ts`、`openByMethod.test.ts`、`mock-workspace.ts`、`preview-workspace.ts`、`types-workspace-files.ts`、`workspaceTreeOrder.ts`），并只读核对既有实现与 Rust 对应契约；未修改源码/配置，未运行测试套件，未启动 dev server/浏览器（无使用端口）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`openByMethod.test.ts` 无效 mock 脚手架/死字段）——**已关闭**：`loadedDirsByWorkspace`、`workspaceTreeLoadedDirs` Proxy 及 `openFile` / `expandFileTreePathChain` / `browserActiveTabId` 均已删除（全文件 grep 零命中）；保留的 mock 字段（含 `ensureWorkspacePathLoaded`、`setFileTreePathExpanded`、`setFileTreeClickedNode`、`requestFileTreeReveal`）均被 `openByMethod.ts` 生产路径读取并有对应断言或展开循环调用。
- F2（`mock-workspace.ts` 动态 import `normalizeSearchWindow`）——**已关闭**：`mock-workspace.ts:23-26` 已将 `normalizeSearchWindow` 并入与 `paginateSearchHits` 同一静态 import，`searchFileNames` 在 :326 直接调用；全文件已无 `await import`。
- F3（`previewWorkspaceService/files.ts` 的 `listTreeChildren` 冗余 try/catch）——**已关闭**：`files.ts:231-233` 直接 `await fs.readdir(currentDir, { withFileTypes: true })` 并保留 `Dirent[]` 类型标注，二次 `new Error` 包装已移除；错误仍由 `previewWorkspaceService/index.ts` 既有非 Error 兜底处理。
- 跨 scope 关联项（Rust R2 rev1 F1 `workspaceTreeOrder.ts` 失效引用）——**已关闭**：注释现指向存在的 `list_tree_children`（`tree.rs:476`）与 `list_tree_complete`（`tree.rs:595`），两处比较器均为 `kind.cmp().then_with(|| name.cmp())`（`tree.rs:573`、`tree.rs:696`）；全仓已无 `list_tree_inner`。

## 新增发现

- 无。
- 本轮其余修复回归核对（无问题）：`preview-workspace.ts` 注释与实现逐句一致（`fromCache: false` + `capturedAt: Date.now()`，:189-196、:311-317）；`types-workspace-files.ts` 新增 `WorkspaceFileNameHit` / `WorkspaceFileNameSearchPage` / `WorkspaceTreeChildrenPayload` 与 Rust `WorkspaceFileNameHit` / `WorkspaceFileNameSearchPage` / `TreeChildrenPayload` 字段对齐，`capturedAt` 注释与 Rust `TreePayload` 注释一致；`workspaceTreeOrder.ts` 仅注释变更。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0
