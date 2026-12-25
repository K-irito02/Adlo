## 范围

- scope：shortcuts-settings
- phase：r1
- rev：1
- 审查文件（10）：`adlo/frontend/src/app/commands/defaultCommands.ts`、`adlo/frontend/src/app/components/settings/KeybindSettings.tsx`、`adlo/frontend/src/app/components/settings/KeybindSettings.test.tsx`、`adlo/frontend/src/app/i18n/zh-CN/settings.ts`、`adlo/frontend/src/app/i18n/en-US/settings.ts`、`adlo/frontend/src/app/i18n/zh-CN/terminal.ts`、`adlo/frontend/src/app/i18n/en-US/terminal.ts`、`adlo/frontend/src/shared/keybinds.ts`、`adlo/frontend/src/shared/keybinds.test.ts`、`adlo/frontend/src/shared/terminalSplit.ts`
- 验证：对照 `docs/root-cause-to-close/2026-12/progress-2026-12-25-204900.md` 事项 1–9 逐项核对默认键（`alt+shift+up/down/left/right`，`scope: 'terminal'`，全局处理器按 `scope !== 'terminal'` 排除）、终端组 5 条（`terminal.search` + 四向分屏）与 `view.terminal` 留在 View、分组顺序 `general/terminal/navigation/view/zoom/file`、箭头字形格式化、i18n 中英对称（实跑 `pnpm --dir adlo/frontend run check:i18n`：2325/2325 keys 一致；`pnpm --dir adlo run check:glossary` OK）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

- 无。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
