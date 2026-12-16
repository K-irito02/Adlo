## 范围

- scope：workspace-menus
- phase：r1
- rev：2
- 文件（本 scope 归属 4 个；本轮 rev2 仅测试文件变更，其余 3 个与 rev1 逐字节相同，按 manifest 一并复核）：
  - `adlo/frontend/src/app/features/workspace-changes-tree/WorkspaceChangesMenu.tsx`（无变化）
  - `adlo/frontend/src/app/features/workspace-changes-tree/__tests__/WorkspaceChangesMenu.test.tsx`（无变化）
  - `adlo/frontend/src/app/features/workspace-terminal/WorkspaceTerminalEntry.tsx`（无变化）
  - `adlo/frontend/src/app/features/workspace-terminal/__tests__/WorkspaceTerminalEntry.menu.test.tsx`（新增子菜单用例）
- 方式：只读本轮 rev2 快照 diff 与工作区源码（含 `useTerminalMenu.ts`、`treeEntryMenus.ts`）；删除性推演核对新增用例有效性。未运行 git diff/log/show，未启动 dev server / 浏览器 / CDP，未占用端口。
- 实跑测试（唯一单测补充取证）：`pnpm --dir frontend run test:one -- src/app/features/workspace-terminal/__tests__/WorkspaceTerminalEntry.menu.test.tsx` → `Test Files 1 passed (1) / Tests 2 passed (2)`（2026-12-16 12:55）。未跑全量测试或门禁。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（medium，子菜单钳制无回归用例）：**已关闭**。
  - 新用例 `WorkspaceTerminalEntry.menu.test.tsx:92-165`（`moves the default-profile submenu inside the viewport when opened near the bottom/right edge`）从公共入口渲染 `WorkspaceTerminalEntry`，`contextMenu` 打开主菜单后对 `.adl-multitree-entry__menu-item--with-sub` 触发项 `fireEvent.mouseEnter`，实际进入 `showSubMenu` 分支（`:120-130`，mock 触发项 rect `top=760/right=1180` → `subMenuPosition={top:760,left:1186}`），并查询 `.adl-multitree-entry__menu--sub` 断言 `top=272px / left=952px`（视口 1200×800、菜单 240×520，符合 8px 边际钳制：`800-520-8=272`、`1200-240-8=952`）。
  - 删除性推演：把 `WorkspaceTerminalEntry.tsx:300` 的 `ref={subMenuClamp.menuRef}` 删除，或把 `:304-308` 的 `subMenuClamp.adjusted` 分支恢复为直接使用 `subMenuPosition`，子菜单 style 落回 `760px/1186px`，`:163-164` 两条断言变红；仅删除 top 或 left 钳制也各自变红。用例标题承诺「bottom/right edge … inside the viewport」，两条断言均命中，无失效文案。
  - `tests-ack-r1-rev2.md:17` 的删除性说明与上述推演一致。
  - 主菜单用例（`:37-90`）与 `WorkspaceChangesMenu` 实现/用例本轮无改动，未见回归；实现文件本轮未变，不涉及新引入的注释/文案/设计问题。

## 新增发现

- 无。

## 记录不修

- 新增子菜单用例与主菜单用例重复了相同的 render props 与 rect mock 设置（`:38-55` / `:93-123`）；纯可选测试重构（提取局部 helper），不影响行为或回归保护，不阻塞。
- 沿用 rev1 记录：`WorkspaceChangesMenu.test.tsx:58` 标题写「upward」，实际同时断言左移（`:82-83`）；可选改为「upward and leftward」，不升级。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
