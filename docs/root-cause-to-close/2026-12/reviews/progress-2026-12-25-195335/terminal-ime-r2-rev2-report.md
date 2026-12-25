## 范围

- scope：terminal-ime
- phase：r2
- rev：2
- 审查文件：
  - adlo/frontend/src/app/components/terminal/TerminalView.tsx
  - adlo/frontend/src/app/components/terminal/__tests__/TerminalView.test.tsx
  - adlo/frontend/src/app/features/terminal/renderer/terminalCanvas2dRenderer.ts
  - adlo/frontend/src/app/features/terminal/renderer/terminalRenderer.test.ts
  - adlo/frontend/src/app/features/terminal/renderer/terminalRendererTypes.ts
  - adlo/frontend/src/app/features/terminal/renderer/terminalWebglRenderer.ts
- 范围与方式：R2 rev2 定向复核（base `4191d4471cc545a20a7f152024e799b9db0fe710`），对照 `terminal-ime-r2-rev1-report.md` 的 F1/F2 逐条确认；静态读码 + 调用点 grep，未运行测试套件。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（重复行查找 / 不可达判空 / 无用 `row`）：已关闭。`resolveRenderRowCells(row, colors, preedit)` 改为接收调用方已取得的 `row`（`terminalRendererTypes.ts:127-157`），返回非空 `readonly TerminalCell[]`；Canvas2D 背景循环（`terminalCanvas2dRenderer.ts:102-107`）、Canvas2D 文本循环（`:181-188`）、WebGL 预打包（`terminalWebglRenderer.ts:172-178`）与 WebGL 主循环（`:519-525`）均只查找一次 `screen.rowsData[y]`，不再有重复查找、无用 `row` 绑定或不可达的 `if (!cells) continue` 判空。全仓 grep 确认 `resolveRenderRowCells` 仅这四个调用点，无残留旧签名调用。
- F2（不可达 `while` 补齐）：已关闭。`terminalRendererTypes.ts:149-156` 已删除 `while (shifted.length < cells.length)`；`slice(0, col)` + `columns` 个空白 + `[col, cells.length - columns)` 原格总长恒为 `cells.length`，变换语义不变。

## 新增发现

- 无。

## 记录不修

- `TerminalView.tsx:655/657` 仍在 `drawNow` 中两次读取 `preeditTextRef.current`（判断 `cursorOverride.preedit` 与取 `activePreeditText`），可合并为同一局部变量，属可选风格微调，不作为 finding。
- 进度文件 `docs/root-cause-to-close/2026-12/progress-2026-12-25-195335.md` 的 R2 状态/审查记录属文档同步项，留 P5 处理，不列入需修复项。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
