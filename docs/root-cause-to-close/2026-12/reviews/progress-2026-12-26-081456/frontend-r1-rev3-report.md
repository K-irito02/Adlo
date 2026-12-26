## 范围

- scope：frontend
- phase：r1
- rev：3
- 审查文件：`adlo/frontend/src/app/components/terminal/{TerminalView.tsx,__tests__/TerminalView.test.tsx}`、`adlo/frontend/src/app/features/center/{CenterTerminalView.tsx,__tests__/CenterTerminalView.test.tsx}`、`adlo/frontend/src/app/features/terminal/renderer/{terminalCanvas2dRenderer.ts,terminalRenderer.test.ts,terminalRendererTypes.ts,terminalWebglRenderer.ts}`。
- 依据：`.review-diffs/manifest-r1-rev3.md`、`.review-diffs/frontend-r1-rev2-report.md`、进度文件 `docs/root-cause-to-close/2026-12/progress-2026-12-26-081456.md`、`review-brief.md`；只读 rev3 快照与工作区源码，未运行测试套件或 `check:changed`，测试有效性采用删除性推演（未启动任何服务/进程）。
- 增量基线核对：rev3 相对 rev2 仅改动 `TerminalView.tsx`（焦点 effect 增加 cleanup + 注释）、`TerminalView.test.tsx`（复用同一 transport 的跨会话切换与卸载断言）、`terminalRendererTypes.ts`（移除 `PreeditColumnShift.columns`）；其余 5 个 frontend 文件与本轮快照逐字节未变（另有 4 个 `changes-panel` 归属文件按其 rev2 零问题报告沿用）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（卸载/切换 transport/session 时旧 transport 未收到 `Focus(false)`）：已关闭。`TerminalView.tsx:1344-1356` 的 `useEffect` 现捕获当次 `effectiveTransport`，cleanup 在 `sentFocusRef.current` 为真时置假并向捕获的旧 transport 发送 `sendFocus(false)`；React 在依赖变化时先执行旧 cleanup 再执行新 effect，新 effect 重置 `sentFocusRef` 后经 `syncTerminalFocus` 向新 transport 补发当前值，卸载时仅由 cleanup 发送 `false`；若输入框 blur 先触发，`handleInputBlur` 已把 `sentFocusRef` 置假，cleanup 不再重复发送，无重复 `Focus(false)`。cleanup 使用当次闭包捕获的 `effectiveTransport` 而非渲染期已指向新值的 `transportRef.current`，切换时不会误发给新 transport。测试 `reports terminal focus only while active, visible, input-focused and window-focused`（`TerminalView.test.tsx:597-613`）断言跨会话切换最后两次为 `[[false],[true]]` 且 `unmount()` 后最后调用为 `false`；删除 cleanup 后跨会话切换会得到 `[[true],[true]]`、卸载后最后调用仍为 `true`，两处断言均变红（删除性推演成立）。
- F2（`PreeditColumnShift.columns` 只写不读字段）：已关闭。`terminalRendererTypes.ts:127-132` 接口仅保留 `col`/`targets`，`:176` 返回 `{ col, targets }`，`:192/:235` 与两个渲染器分别只消费 `shift.col`/`shift.targets`；`PreeditColumnShift` 无其他引用，残留的 `columns` 均为局部变量或 `preedit.columns` 输入字段。相邻注释 `:134-138` 所述「从 `preedit.col` 起右移 `preedit.columns` 列」指向输入字段，与实现一致。

## 新增发现

- 无。rev3 增量的 cleanup 顺序（旧 `false` → 新当前值）、闭包依赖（`[effectiveTransport, sessionId, syncTerminalFocus]`，`syncTerminalFocus` 稳定且经 ref 读取最新状态）与注释/断言标题核对无新问题；测试标题中的「input-focused」维度由既有 blur 用例 `TerminalView.test.tsx:2286-2308` 的 `sendFocus(false)` 断言覆盖，不构成失效文案。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0/0/0/0。
