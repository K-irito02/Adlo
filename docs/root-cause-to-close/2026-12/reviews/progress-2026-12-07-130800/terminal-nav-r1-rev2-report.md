## 范围

- scope：terminal-nav
- phase：r1
- rev：2
- 文件：`adlo/frontend/src/app/features/workspace-terminal/**`、`adlo/frontend/src/app/stores/slices/terminalSlice.ts`、`adlo/frontend/src/app/stores/persisted/registry.ts`、`adlo/frontend/src/app/stores/slices/__tests__/terminalNavigatorPersist.test.ts`（本轮只看 rev2 快照 + 工作区源码）。
- 未运行测试套件；测试有效性用删除性推演。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 已关闭：新增 `stores/slices/__tests__/terminalNavigatorPersist.test.ts`，从公共入口进入——用 `createStore` + `createTerminalSlice` 组装出只暴露 `setTerminalNavigatorActiveWorkspace` / `setTerminalWorkspaceId` 的 store（`:12-22`），调用的是 slice 公开 action，不直接触达私有函数或内部字段。四项覆盖齐备：
  - 写盘：`setTerminalNavigatorActiveWorkspace('ws-9')` → `flushCrossSliceWrites()` → `JSON.parse(localStorage['adl:terminal.activeWorkspace']) === 'ws-9'`（`:42-48`）；
  - 读取三态：`registry[KEY].read(null) === null` / `read('ws-9') === 'ws-9'` / `read(42) === undefined` / `read({}) === undefined`（`:59-65`）；
  - 水合回灌：落盘 `'ws-t'` → `hydrateAll().patch.terminalNavigatorActiveWorkspaceId === 'ws-t'` 且不计脏（`:67-74`）；
  - 非法值回退：落盘 `42` → patch 为 `null` 且 `dirtyKeys` 命中（`:76-83`）。
  - 不污染 `terminalWorkspaceId`：`:50-57` 断言写完选中后 `adl:terminal.workspaceId` 仍为 `null`。
- 删除性推演：
  - 删掉 `terminalSlice.ts:462` 的 `persist('adl:terminal.activeWorkspace', workspaceId)` → 第 1 条用例（`:42-48`）必然变红（`getItem` 为 `null`，`JSON.parse` 得 `null` ≠ `'ws-9'`）；
  - 把 `registry.ts:1112` 的 `read` 从 `(raw) => (raw === null ? null : readString(raw))` 改回 `readString` → 第 3 条用例的 `read(null) === null` 变红（`readString(null)` 返回 `undefined`）；
  - 删掉注册条目的 `field` 或把 fallback 改成 `''` → 第 4/5 条水合用例变红（patch 不是 `'ws-t'` / 非法值不是 `null`）；
  - 把 `setTerminalNavigatorActiveWorkspace` 改成同时写 `terminalWorkspaceId` → 第 2 条用例变红。
  结论：写入、读取、水合、非法回退与字段隔离都各有独立变红点，构成有效回归保护。
- 复核实现一致性：`terminalSlice.ts:456-463` 只 `set` 选中字段 + `persist` 该键，未触碰 `terminalWorkspaceId`；`registry.ts:1104-1113` 键名符合 `KEY_PATTERN`、`scope: 'global'`、`fallback: null`、`read` 先判 `null`，与 `adl:files.activeWorkspace` 同形；`MultiWorkspaceTerminal.tsx:75-87` 仍只读不写回（陈旧 id 派生式回退为空）。

## 新增发现

- 无。

## 记录不修

- `terminalSlice.ts:90` 仍把该字段与 `fileNavigatorActiveWorkspaceId` 描述为「语义同构」：写入 / 持久化 / 不写回一致，但文件面板陈旧时回退到「后端当前工作区」（`FileNavigatorShell` 逻辑）、终端回退为空，措辞略宽但不含绝对断言，沿用 rev1 保留决定。
- `MultiWorkspaceTerminal.tsx:79-87` 的陈旧 id 回退分支在当前渲染结构下不可观测（`is-current` 只在 id 命中时置位），属防御性收敛、非可测回归点，仍按 rev1 保留。
- `WorkspaceTerminalEntry` 的 `onSelectWorkspace` 由父组件内联箭头传入，`React.memo` 实际失效（同文件 `onCreateTab` 等既有写法一致），纯性能，保留。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
