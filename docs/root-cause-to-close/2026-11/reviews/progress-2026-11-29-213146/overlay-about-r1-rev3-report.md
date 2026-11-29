# overlay-about — R1 rev3 定向复审报告

## 范围

- 工作树：`e:\AI-DIGITAL-LIFE\SourceWorkspace-worktrees\slot-2`
- 本轮 rev：rev3（base `09ebec6f`），只看 `.review-diffs/*-rev3.diff`
- 归属文件（owner）：
  - `adlo/frontend/src/shared/overlayManager.ts`：本轮仅改写 `isVisibleOverlay` 文档注释（选择器清单与 rev1 相同，18 项）
  - `adlo/frontend/src/shared/__tests__/overlayManager.test.ts`：rev3 未改动（diff 与 rev1 相同）
- 只读上下文：`AboutTextDialog.tsx`、`TitleBarNotifications.tsx`、`HamburgerMenu.tsx`、`BrowserMenuDropdown.tsx`、`TerminalMenuDropdown.tsx`、`ChangesTopToolbar.tsx`、`FileContextMenu.tsx`、`Toast.tsx`、`ConflictModal.tsx`、`HintCard.tsx`、`titlebar.css`、`file-operations.css`
- 未运行测试/门禁、未运行 git 命令、未启动任何服务（无占用端口）。

## 上轮问题关闭情况

- rev2 F1（注释用不可证的「Portal 到 body」描述整份清单）→ **已关闭**。
  - 现注释（`overlayManager.ts:48-50`）为：「当前选择器命中遮罩/弹层的最外层容器（挂载方式不同：部分 Portal 到 body，部分内联），已核对范围内不存在祖先 `opacity:0` 的模式；新增选择器时须复核该假设。」
  - 核对：Portal 到 body 的部分已逐个确认（`.adl-about-dialog-overlay` / `.adl-confirm-overlay` / `.adl-prompt-modal` / `.adl-clipboard-viewer` / `.adl-toast` / `.hint-card` / `.adl-conflict-modal-overlay` / `.adl-multitree-entry__menu` / `.adl-search-engine-popover` / `.adl-download-menu` 等使用 `createPortal(..., document.body)`）；内联的部分也属实（`.adl-menu__dropdown`、`.adl-hamburger__dropdown`/`__submenu`、`.adl-notif-dropdown` 渲染在 `position:relative` 的定位容器内，无 `createPortal`）。「部分…部分…」为列举式描述，不再对全清单作绝对断言。
  - 「已核对范围内不存在祖先 `opacity:0` 的模式」带明确核对范围限定，且已复核范围内成立（`.adl-titlebar:7-23`、`.adl-menu:56-60`、`.adl-hamburger:286-290`、`.adl-file-context__menu:1-3` 均只有 position/display/z-index，`.adl-notif-wrapper` 仅内联 position/display），不再是不可证的普遍结论。

## 新增发现

无。

## 记录不修

- **行为回归**：无。rev3 的 diff 只改注释文本；选择器清单仍为 18 项，`isVisibleOverlay` 函数体、`WEBVIEW_OVERLAY_SELECTOR` 与测试均未变，运行时行为与 rev2 完全一致。
- **新增绝对断言核查**：`check:comment-claims` 关键字集合（必然 / 总是 / 永远 / 从不 / 唯一 / 一定 / 不可达 / 所有…都 / 全部…都 / 都会 / 一律 等）在本轮新增注释中均未出现；「部分…部分…」「已核对范围内」均为可复核表述。
- rev1/rev2「记录不修」各项（`.adl-fr-overlay` / `.adl-fr-report-overlay` 同类遗漏、subscribe 未 unsub 的测试卫生、计数断言脆性）本轮无变化，仍按原结论保留。

## 结论

- 需修复项：0
- 本轮零问题：上轮唯一 low（注释「Portal 到 body」绝对断言）已按可复核措辞关闭，未引入行为或契约回归。
