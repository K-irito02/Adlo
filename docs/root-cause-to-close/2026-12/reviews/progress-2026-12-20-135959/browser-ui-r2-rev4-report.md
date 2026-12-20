## 范围

- scope：browser-ui
- phase：r2
- rev：4
- 审查重点：复核 r2 rev3 F1 关闭情况（`useBrowserMenus.ts` 删除与 `useBrowserPanelEffects` 重复的外部点击 effect 及 `useEffect` 导入）；确认 `useBrowserPanelEffects` 的工具栏菜单外部点击关闭行为仍完整；确认 R2 rev1/rev2/rev3 与 R1 rev1/rev2 已关闭项无回退；确认无新增问题/回归。
- 只读约束：未修改源码/配置，未运行 `git diff/log/show`，未运行测试，未启动 dev server/浏览器（未占用端口）；仅写入本报告。
- 本轮相对 rev3 的 browser-ui 变化仅 1 个文件：`useBrowserMenus.ts`（对其余 browser-ui 27 个文件逐文件做 SHA-256 比对，与 rev3 快照逐字节相同，无需重复审）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（r2 rev3 low，`useBrowserMenus.ts` 外部点击 effect 与 `useBrowserPanelEffects` 重复）：**已关闭**。
  - `useBrowserMenus.ts:1-23` 现仅 `import { useRef, useState } from 'react'`，保留 `browserMenuOpen`/`setBrowserMenuOpen`/`browserMenuRef` 状态与 ref 管理，已无 `useEffect` 导入、无 `document.addEventListener('mousedown', ...)` 监听器；接口 `UseBrowserMenusReturn` 收缩为这 3 个字段，无多余导出或注释。
  - `useBrowserPanelEffects.ts:78-102` 的外部点击关闭 effect 完整保留：`browserMenuOpen || addressExpanded` 任一为真时注册 `document` mousedown，`!browserMenuRef.current?.contains(target)` 时 `setBrowserMenuOpen(false)`，`!addressSearchRef.current?.contains(target)` 时 `setAddressExpanded(false)`，卸载时移除监听；依赖数组含 `addressExpanded`、`browserMenuOpen`、`browserMenuRef`、`addressSearchRef`、两个 setter。
  - 接线完整：`BrowserPanel.tsx:363` 无参调用 `useBrowserMenus()`；`BrowserPanel.tsx:468-480` 无条件调用 `useBrowserPanelEffects({ ..., browserMenuOpen, setBrowserMenuOpen, browserMenuRef, ... })`；`BrowserPanel.tsx:601-602,633-634` 将 `browserMenuOpen`/`browserMenuRef` 注入面板状态上下文，`BrowserToolbar.tsx:39-40,252-257` 用其控制 `BrowserMenuDropdown` 的 `menuOpen`/`menuRef` 并以 `setBrowserMenuOpen((v) => !v)` 开关，外部点击关闭行为与 rev3 等价且仅由单一路径处理。
  - 无残留引用：`useBrowserMenus` 全仓仅 `BrowserPanel.tsx:363` 调用与 `index.ts:3` 导出；`BrowserMenuItem` 类型仍由 `BrowserMenuDropdown.tsx:14`、`BrowserPanelStateContext.ts:6`、`useBrowserPanelMenuItems.ts:4`、`__tests__/useBrowserPanelMenuItems.test.tsx:7` 引用。`useBrowserPanelEffects.ts` 在本轮不属于基线变更（未在 manifest 文件清单内），仅为既有文件，不产生新 finding。
- R2 rev1 F1/F2 无回退：`CenterBrowserView.tsx:171-183` 浮层注释仍指向 `centerOverlay.ts` 的 `CenterOverlayFlags`（含 `deleteAllBookmarksConfirmOpen`/`createDirDialogOpen`）；`useBrowserTabs.ts` 仍只返回 `BrowserPanel` 实际使用字段，`index.ts` 无 `computeNavigatorCount`/`findTabByUrl`。
- R2 rev2 F1 无回退：`BrowserContextMenu.tsx`/`useBrowserContextMenu.ts` 仍为删除状态（快照中为 deleted diff），`browserPanelHelpers.ts`、`BrowserShell.tsx`、`BrowserContentArea.tsx`、`BrowserPanel.tsx` 无右键菜单残留接线或导出。
- R2 rev3 F1 无回退：见上条 F1 关闭说明；`useBrowserMenus.ts` 改动未触及 R1/R2 已修复的 `BrowserToolbar`/`BrowserPanel`/`CenterBrowserView`/`useBrowserTabs`/`BrowserNavigator.test.tsx`/`CenterBrowserView.test.tsx` 文件（与 rev3 逐字节相同）。
- R1 rev1 F1/F2 无回退：`BrowserNavigator.test.tsx` 的旧 `browserDeleteAllBookmarks` mock 与 tree/list 无侧栏删除按钮断言、`CenterBrowserView.test.tsx` 的中心菜单→确认框→清空与 `hostProbe.overlayActive` 断言均位于未变更文件中。

## 新增发现

- 无。

## 记录不修

- 沿用 rev3 记录不修项（本轮仅删除冗余 effect，未触及相关文件）：`BrowserPanel.tsx:365-366` `hasOverlayActive` 注释对 `pendingRemoveWorkspace` 未列入但由 `overlayManager` DOM 重叠检测覆盖；`CenterBrowserView.test.tsx` 三个书签 store action mock 未在 afterEach 还原；`useBrowserPanelMenuItems.test.tsx` 未断言 `delete-all-bookmarks` 紧邻 `sep-6`；`BrowserPanel` 右侧面板菜单→确认框→清空缺组件级集成测试；`BrowserPanelActionsContext.ts:21-22` 历史注释；`clearAllBrowserBookmarks.ts` 三次顺序落盘。
- 文档/ADR/术语同步留 P5。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
