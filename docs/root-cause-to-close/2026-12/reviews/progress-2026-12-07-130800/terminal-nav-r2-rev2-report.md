## 范围

- scope：terminal-nav
- phase：r2
- rev：2
- 文件：`manifest-rev2.md` §terminal-nav（7）全部 `*-rev2.diff` 快照 + 工作区源码。
- 实跑（单文件级）：`stores/slices/__tests__/terminalNavigatorPersist.test.ts` + `features/workspace-terminal/MultiWorkspaceTerminal.current.test.tsx` 共 9 条全绿（`node scripts/run-vitest.mjs run …`）。未起 dev server，无遗留进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R1 F1（选中持久化此前无用例）在 R1 已由新增 `terminalNavigatorPersist.test.ts` 关闭；本轮核对 rev2 未回退：用例仍从公共入口（`createStore` + `createTerminalSlice` 暴露的 `setTerminalNavigatorActiveWorkspace` / `setTerminalWorkspaceId`）进入，四条覆盖（写盘 / `read` 三态 / 水合 / 非法值 `dirtyKeys`）齐全，实跑 9 条通过。
- 实现一致性复核：`terminalSlice.ts:456-463` 只 `set` 选中字段 + `persist('adl:terminal.activeWorkspace', …)`，未碰 `terminalWorkspaceId`；`MultiWorkspaceTerminal.tsx:67-88` 只读并派生式回退（陈旧 id → `''`），不写回；`registry.ts:1104-1113` 键名/`scope`/`fallback`/`read` 与 `adl:files.activeWorkspace` 同形。

## 新增发现

- 无。rev2 快照与 rev1 逐字一致（`terminalNavigatorPersist.test.ts`、`terminalSlice.ts`、`MultiWorkspaceTerminal.tsx` 均无新增改动），不存在修复引入的回归。

## 记录不修

- `terminalSlice.ts:90`「与 `fileNavigatorActiveWorkspaceId` 同构」措辞略宽（文件侧陈旧时回退后端当前工作区、终端回退空），非排他断言，沿用 R1。
- `MultiWorkspaceTerminal.tsx:79-87` 陈旧 id 回退分支在当前渲染结构下不可观测，属防御性收敛，沿用 R1。
- `WorkspaceTerminalEntry` 的 `onSelectWorkspace` 内联箭头导致 `React.memo` 失效，纯性能、与同文件既有写法一致，沿用 R1。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
