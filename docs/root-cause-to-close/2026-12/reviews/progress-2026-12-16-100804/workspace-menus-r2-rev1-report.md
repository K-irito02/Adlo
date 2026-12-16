## 范围

- scope：workspace-menus
- phase：r2
- rev：1
- 文件（本 scope 归属 4 个）：
  - `adlo/frontend/src/app/features/workspace-changes-tree/WorkspaceChangesMenu.tsx`
  - `adlo/frontend/src/app/features/workspace-changes-tree/__tests__/WorkspaceChangesMenu.test.tsx`
  - `adlo/frontend/src/app/features/workspace-terminal/WorkspaceTerminalEntry.tsx`
  - `adlo/frontend/src/app/features/workspace-terminal/__tests__/WorkspaceTerminalEntry.menu.test.tsx`
- 方式：只读本轮 r2-rev1 快照 diff（与 r1-rev2 同名快照 SHA-256 逐字节一致，说明 R1 rev2 之后该 scope 无新改动）与工作区源码（含共享 `useClampedMenuPosition`、`useTerminalMenu`、`WorkspaceChangesActions`）；核对死代码 / 冗余守卫 / 多余防御 / 重复或无调用方导出 / 诊断日志 / 旧流程注释 / 测试空转。未运行 git diff/log/show；未启动 dev server / 浏览器 / CDP，未占用端口。未实跑测试（代码自 R1 rev2 零问题快照起未变，R1 rev2 已实跑 `WorkspaceTerminalEntry.menu.test.tsx` 并记录 `2 passed`；本轮用删除性推演复核）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。（R1 rev1 的 F1 子菜单回归用例已在 R1 rev2 关闭；R1 rev2 零问题。）

## 新增发现

- 无。

## 记录不修

- 可选优化（重复/多余 memo）：`WorkspaceChangesMenu.tsx:55-59`、`WorkspaceTerminalEntry.tsx:123-133` 的 `useMemo` + `eslint-disable react-hooks/exhaustive-deps` 与同仓既有 `BrowserTreeEntryMenu.tsx:66-77` 等重复；且两处入参（`WorkspaceChangesActions` / `useTerminalMenu` 的 `useState` 对象）本身引用稳定，可简化为直接传坐标状态或提取共享 `useMenuClampTarget`。当前行为正确（同坐标对象复用不会导致错误钳制），属纯可选优化，不升级。
- 可选测试卫生：两个测试文件的 `afterEach` 仅在 `getOwnPropertyDescriptor(window, 'innerHeight'/'innerWidth')` 存在时才回滚属性（`WorkspaceChangesMenu.test.tsx:42-55`、`WorkspaceTerminalEntry.menu.test.tsx:27-40`）；若原属性来自原型，测试自定义的 1200×800 会留在 window 上。当前两文件分别只有 1 / 2 条用例且都设同一组值，不影响断言与其它文件，不阻塞。
- 可选文案：`WorkspaceChangesMenu.test.tsx:58` 标题只写「upward」，实际同时断言左移（`:82-83`）；未承诺多于断言，可选项级改为「upward and leftward」。
- 可选测试重构：`WorkspaceTerminalEntry.menu.test.tsx` 主/子菜单两条用例重复相同的 render props 与 rect mock 设置；纯可选提取局部 helper，不影响回归保护。
- 跨文件既有注释（非本轮 manifest、无 owner）：`adlo/frontend/src/app/features/tree/treeEntryMenus.ts:30` 的调用方枚举仍只列 `entryMenuSlot 与 tabContextMenuSlot`，本轮新增消费方后已不完整；非虚假断言，且该文件无本轮 diff / 无 owner，留待下次触碰时改为指向定义处，不阻塞。
- 文档 / 进度记录：本轮注释与测试未见旧流程术语残留；新增注释「与文件面板等共用口径」「与文件/变更面板同口径」与共享 hook 实现相符。进度文件事项 3 的验证记录缺失属 `docs/**`，留 P5 同步。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
