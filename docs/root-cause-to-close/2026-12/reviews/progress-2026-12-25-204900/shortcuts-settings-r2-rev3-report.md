## 范围

- scope：shortcuts-settings
- phase：r2
- rev：3
- 审查文件（10）：`adlo/frontend/src/app/commands/defaultCommands.ts`、`adlo/frontend/src/app/components/settings/KeybindSettings.tsx`、`adlo/frontend/src/app/components/settings/KeybindSettings.test.tsx`、`adlo/frontend/src/app/i18n/zh-CN/settings.ts`、`adlo/frontend/src/app/i18n/en-US/settings.ts`、`adlo/frontend/src/app/i18n/zh-CN/terminal.ts`、`adlo/frontend/src/app/i18n/en-US/terminal.ts`、`adlo/frontend/src/shared/keybinds.ts`、`adlo/frontend/src/shared/keybinds.test.ts`、`adlo/frontend/src/shared/terminalSplit.ts`
- 变更核对：仅 `defaultCommands.ts-r2-rev3.diff` 相对 rev2 有变化（其余 9 个 scope 文件 SHA256 与 rev2 diff 一致）；变化为删除 `displayShortcut` JSDoc 中过时的消费方清单。
- 验证：读取 `.review-diffs/manifest-r2-rev3.md`、全部 10 个 `*-r2-rev3.diff` 与工作区源码；只读核对（未改任何源码/配置，未跑测试，未启动 dev server/端口）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`defaultCommands.ts` `displayShortcut` JSDoc 枚举消费方清单已漂移）：**已关闭**。JSDoc 现为「菜单/tooltip 展示用快捷键文本（单点）：`none` 或无绑定时返回 undefined（调用方隐藏），否则用户覆盖 ?? 命令默认 → 本地化显示。」，不再枚举消费者；实现（`raw === 'none'` 返回 undefined，其余 `formatKeybind(raw ?? defaultKeybindOf(id) ?? 'none') || undefined`）与注释逐句一致；`titleBarMenus.ts` / `ToolSwitcher.tsx` / `FilesPanel.tsx` / `TerminalAddPaneButton.tsx` 四个生产消费方均正常调用。

## 新增发现

- 无。复核本轮 rev3 变化与完整 scope diff：`TERMINAL_SPLIT_TITLE_KEYS` 注释「设置列表 / 工具栏提示共用」与 `defaultCommands.ts:108`（设置列表）、`TerminalAddPaneButton.tsx:213,288`（提示/菜单）一致；`scope` 注释（`TerminalView.tsx:39,252` 仅 `terminal.search`、`useTerminalSplitShortcuts.ts` 四向、`CenterTerminalView.tsx:189` / `TerminalPanel.tsx:88` 挂载）准确；`keybinds.ts:231` 方向键注释与 `normalizeKey` 映射（`ArrowUp/Down/Left/Right` → `up/down/left/right`）及 `formatKeybind` 箭头分支一致；新增 i18n 键（`terminalSplitUp/Down/Left/Right`、`terminalSplitDirUp/Down/Left/Right`、`terminalSplitTooSmall`、`terminalSplitMenuLabel`、`settingsShortcutsGroupTerminal`）双语齐备且均有生产读取点（`defaultCommands.ts`、`TerminalAddPaneButton.tsx`、`useTerminalPanel.ts:172`、`useTerminalView.ts:92`、`KeybindSettings.tsx:30`）；`keybinds.test.ts` / `KeybindSettings.test.tsx` 新用例标题与断言一致，删除对应实现会变红。

## 记录不修

- 沿用 rev2 记录项：`keybinds.test.ts:224-232` 默认键保留组合断言与后续「groups the five terminal-only commands…」用例部分重复（可选测试清理）；`terminalLayoutCardSwap` 仅残留于测试 mock；`TerminalPanel.test.tsx` / `CenterTerminalView.test.tsx` mock 的 `terminalLayoutCardAnnotateHint` 为跨 scope 旧文案且无断言；`terminalSplit.ts:45`「最常用的『右』」为主观措辞。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
