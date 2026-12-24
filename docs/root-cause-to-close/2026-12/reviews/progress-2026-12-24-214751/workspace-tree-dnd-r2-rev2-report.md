## 范围

- scope：workspace-tree-dnd
- phase：r2
- rev：2
- 归属文件：`adlo/frontend/src/app/features/workspace-file-tree/useWorkspaceTreeDnd.ts`、`adlo/frontend/src/app/features/workspace-file-tree/__tests__/workspaceTreeDnd.test.ts`
- 只读上下文：`manifest-r2-rev2.md`、`workspace-tree-dnd-r2-rev1-report.md`、两份归属文件的 `*-r2-rev2.diff`、`tests-ack-r2-rev2.md`、`treeDndRules.ts`、`kernel/types-workspace-files.ts`（`WorkspaceTreeNode`）、`frontend/tsconfig.json`
- 只读静态审查：未改源码，未运行测试套件，未启动 dev server / 浏览器，无后台进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`findNodeInfoByPath` 冗余守卫/不可达 `if (!current)`）：**已关闭**。`useWorkspaceTreeDnd.ts:88-91` 只保留 `segments.length === 0` 一个空路径守卫，已删除冗余的 `if (!path)`；`:94-102` 循环只遍历 `segments.slice` 意义上的目录段（`index < segments.length - 1`），每次迭代 `find` 命中后判 `!current || current.kind !== 'directory'` 即返回，`parentPath` 仅由已命中的目录段累积；`:103-106` 叶子通过 `find` 查找并判 `!leaf`，该分支可达（缺失叶子/穿文件时返回），不再存在循环后不可达收窄分支。TS 收窄干净（`tsconfig` 未开 `noUncheckedIndexedAccess`，`segments[index]` 为 `string`）。行为核对：空路径 `[]`→`undefined`（`:92` 用例锁定）；根级文件 `README.md` 循环跳过、`parentPath=''`；嵌套 `src/app.ts` 命中目录 `src` 后 `parentPath='src'` 并返回叶子 `leaf.path/name/kind`；目录自身 `src` 返回 `kind:'directory'`、`parentPath=''`；穿文件 `README.md/child.ts` 在循环段因 `kind!=='directory'` 返回 `undefined`；缺失 `missing.ts` 在叶子 `find` 未命中返回 `undefined`——与旧 `buildNodeMap` 的 `path/name/kind/parentPath` 形状一致，未引入回归。
- F2（decoy 追加在目标后，提前返回遍历未锁）：**已关闭**。`workspaceTreeDnd.test.ts:74` 改为 `const treeWithDecoy = [unreadable, ...tree]`，decoy 位于树首；成功用例（`:77-88`）与缺失/穿文件用例（`:92-94`）共用 `treeWithDecoy`。删除性推演：当前实现按段 `.find` 只读 `name` 不读 `children`，通过；若实现改为深度优先/广度优先进入无关子树（包括命中即返回的提前返回遍历，因首个节点即 `heavy`），访问 `heavy.children` getter 即抛错，两个用例均变红。

## 新增发现

- 无。复查 rev2 相对 rev1 的修复改动（`useWorkspaceTreeDnd.ts:84-113` 与测试 `treeWithDecoy`/用例范围）未引入行为回归、契约错误或新死代码；`buildNodeMap`/`nodeMap`/`nodeMapRef` 与 `useMemo` 导入删除后全仓无残留引用；`resolveNodeInfo` 缓存按 `workspaces`/`treeData` 引用变化整表丢弃、未命中不缓存、`NodeInfo` 仅含轻量节点描述，生命周期与 rev1 记录一致，无新增问题。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0

## 记录不修

- 可选整理（延续 rev1，不阻塞）：`NodePathInfo` 与 `NodeInfo` 字段重复，可改为 `interface NodeInfo extends NodePathInfo`；`useWorkspaceTreeDnd.ts:101`、`:126`、`:129` 处 `node.children as WorkspaceTreeNode[]` 对已声明为 `WorkspaceTreeNode[]` 的 `children` 是冗余断言（既有写法，非本次改动引入）；纯风格。
- 缓存生命周期核对：`nodeInfoCacheRef` 以 `workspaces`/`treeData` 引用变化整体丢弃旧 `Map`，未命中不缓存，卸载随 hook 实例释放，无泄漏，保留现状即可。
- 文档：`docs/root-cause-to-close/2026-12/progress-2026-12-24-214751.md` 属文档工件，按约定留 P5 统一同步，本轮不审。
