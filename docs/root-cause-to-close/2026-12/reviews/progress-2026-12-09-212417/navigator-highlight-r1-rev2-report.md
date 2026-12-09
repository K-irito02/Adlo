## 范围

- scope：navigator-highlight
- phase：r1
- rev：2
- 依据：`.review-diffs/manifest-r1-rev2.md`（只看 `*-r1-rev2.diff`）、上一轮报告 `navigator-highlight-r1-rev1-report.md`、需求真源 `docs/root-cause-to-close/2026-12/progress-2026-12-09-212417.md` 事项 6。
- owner 文件（源码只读核对）：
  - `adlo/frontend/src/app/regions/right-panel/navigatorHighlight.ts`
  - `adlo/frontend/src/app/regions/right-panel/navigatorHighlight.test.ts`
  - `adlo/frontend/src/app/regions/right-panel/FileNavigatorShell.tsx`
  - `adlo/frontend/src/app/regions/right-panel/panels/ChangesTreePanel.tsx`
- 只读上下文：`stores/slices/editorSlice.ts`、`stores/persisted/registry.ts`、`stores/persisted/hydrate.ts`、`panels/ChangesPanel/useChangesFilters.ts`。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`navigatorHighlight.ts` 三态注释 `null` 来源不全、参数名不存在）→ **已关闭**。
  - `null` 来源补齐为「键从未写过，或上次显式清除后落盘为 `null`（重启后同值）」，并写明「按设计允许回退到后端当前激活工作区」（`navigatorHighlight.ts:6-7`），与实现路径逐句相符：清除时 `set` 写 `undefined`、`persist(..., null)`（`editorSlice.ts:295-298`、`:336-338`），水合缺键写 registry fallback `null`（`registry.ts:731-744` + `hydrate.ts:67-71`），已存 `null` 原样应用（`hydrate.ts:83-89`）。
  - 参数名已改为 `navigatorActiveWorkspaceId` / `activeWorkspaceId`，不再出现 `resolvedActiveWorkspaceId`；「两个导航选中工作区字段」与 `editorSlice.ts:109-111` 的 `fileNavigatorActiveWorkspaceId` / `changesNavigatorActiveWorkspaceId` 一致。
  - 测试标题同步为「登记表水合值（null）：从未写过或上次清除后重启……」。
  - 参数重命名无遗漏调用点：全仓 `resolveNavigatorHighlightWorkspaceId` 仅 `FileNavigatorShell.tsx:31/208`、`ChangesTreePanel.tsx:19/161`、测试 6 处，实参均为位置传参，无命名依赖。
- F2（`FileNavigatorShell` 检索绑定注释仍称「跟随高亮」）→ **已关闭**。
  - `:213-215` 改为「缺省/陈旧时取面板的选中工作区（`activeWorkspaceId`）。检索目标与标题高亮相互独立——点空白只关闭高亮，不改变检索绑定」；`:435` 改为「缺省跟随选中工作区」；`:620-622` 改为「绑定当前选中工作区 / 陈旧则回退选中工作区」。与实现一致：绑定 effect `:627-637` 只读 `activeWorkspaceId`，从不读 `navigatorHighlightWorkspaceId`。
  - 本轮全目录检索 `跟随高亮|绑定当前高亮|回退高亮|跟随文件面板高亮`，owner 文件内仅剩 `navigatorHighlight.ts:10` 的「显式清除时不再回退高亮」（正确描述新行为）。

## 新增发现

- 无。本次修复未引入回归或契约错误，核对项：
  - 解析器三态与 store 写入/水合路径一致（`undefined` 会话态、`null` 水合值、`string` 已派生回退），返回值类型 `string | undefined` 与树 prop 契约相符。
  - `ChangesTreePanel` 新增的 `useAppStore((s) => s.changesNavigatorActiveWorkspaceId)` 为原始值选择器，无需 `useShallow`；`activeWorkspaceId` prop 在其声明前已由 props 解构（`:97`）。
  - 两面板 `activeWorkspaceId` 派生式回退逻辑（`FileNavigatorShell.tsx:200-205`、`useChangesFilters.ts:87-92`）未被改动，`null` 分支回退到 derived 的行为与注释一致。
  - 接线锁断言与源码逐字一致（`:816` / `:219`），删除性推演仍成立：回退树 prop 或删除 `undefined` 分支，对应用例变红。

## 记录不修

- `filesSearchMode.test.ts:386-387`（标题/注释「follows the highlighted workspace」「绑定当前高亮」）与 `SearchSettingsDialog.tsx:190-191`（「回退高亮」）仍以「高亮」描述检索绑定：两者不在本轮 diff / owner scope，属预存措辞；实现本身仍以 `activeWorkspaceId` 为准，留待 P5 或后续统一同步。
- `navigatorHighlight.test.ts` 接线锁仍为字符串包含式断言（交换实参或新增无用调用不会变红），此为仓库既有 source-wiring 形态，rev1 已记录。
- `ChangesTreePanel` 独立订阅 `changesNavigatorActiveWorkspaceId`，与父 hook `useChangesFilters` 的同一字段读取重复；可改为把原始值作为 prop 下传，属可选简化，不改变行为。
- `:215` 括号内引用事项 3「默认绑定"高亮竖线 + 常驻灰色背景"的工作区」为历史需求引用，紧邻前句已明确「点空白只关闭高亮、不改变检索绑定」；按引用保留，不升级为需修复。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
