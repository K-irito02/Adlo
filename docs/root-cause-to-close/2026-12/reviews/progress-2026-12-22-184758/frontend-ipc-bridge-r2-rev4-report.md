## 范围

- scope：frontend-ipc-bridge
- phase：r2
- rev：4
- 审查文件（18）：`adlo/frontend/dev/previewTerminalService.ts`（已删除）、`adlo/frontend/dev/tsconfig.json`、`adlo/frontend/src/httpBridge.ts`、`adlo/frontend/src/httpBridge/__tests__/stream-sse.test.ts`、`adlo/frontend/src/mock/mock-shared-pty.ts`、`adlo/frontend/src/mock/mock-shared.ts`、`adlo/frontend/src/mock/mock-terminal.ts`、`adlo/frontend/src/preview-bridge/preview-pty-bridge.test.ts`、`adlo/frontend/src/preview-bridge/preview-pty-bridge.ts`、`adlo/frontend/src/preview-bridge/preview-reachability.ts`、`adlo/frontend/src/shared/ipc/__tests__/pty-ws-frames.test.ts`、`adlo/frontend/src/shared/ipc/__tests__/pty-ws.test.ts`、`adlo/frontend/src/shared/ipc/__tests__/terminal-protocol.test.ts`、`adlo/frontend/src/shared/ipc/pty-ws.ts`、`adlo/frontend/src/shared/ipc/pty.ts`、`adlo/frontend/src/shared/ipc/terminal-protocol.ts`、`adlo/frontend/src/tauri-bridge/index.ts`、`adlo/frontend/src/test-setup.ts`。
- 本轮相对 rev3 实际变化的 scope 文件（3）：`mock/mock-shared-pty.ts`、`mock/mock-shared.ts`、`mock/mock-terminal.ts`（rev3/rev4 快照 diff SHA-256 对比确认）；其余 15 个文件与 rev3 逐字节相同，沿用上一轮已核验结论。
- 快照基线：只读 `.review-diffs/manifest-r2-rev4.md`、各 `*-r2-rev4.diff`（并与 rev3 diff 对照定位本轮增量）及当前工作区源码；未运行 `git diff/log/show`，未修改源码/配置/测试，未运行测试套件，未启动 dev server/浏览器，未占用端口（仅写本报告）。
- 契约核对：`mock-terminal.ts::mockPty` 仍与 `PtyBridge` 方法集合逐项对齐（`create/input/resize/kill/list/sendKey/sendMouse/sendFocus/scroll/search/setTheme/paste/setVisibility/subscribeFrames/subscribeEvents`）；`create` 仍返回 `{ ok: true, data: { sessionId } }`，`sendKey`/`paste` 的签名与返回类型兼容 `PtyBridge` 可选成员。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`activeMockPtySessions` 只写不读死代码；`sendKey` 调 `mockKeyToInput` 再 `void mockPty.input` 为无效路径）：已关闭。`mock-shared-pty.ts` 已删除 `activeMockPtySessions` 与 `mockKeyToInput`（及 `PtyOutputEvent` 仅余 `ptyOutputListeners` 使用），`mock-shared.ts:10-16` 的再导出已同步移除两者；`mock-terminal.ts:11-14` 的 `create` 不再写登记表（并去掉未用参数 `input`），`kill` 仅清理 `mockScrollOffset`，`sendKey: () => {}`（22 行）为无操作，`paste: async () => ({ ok: true, data: true })`（56 行）不再经 `mockPty.input` 转发。全 `adlo/` grep `activeMockPtySessions|mockKeyToInput` 零命中；`mockPty` 唯一生产消费方仍为 `mock-bridge.ts:25,132`；`ptyControlListeners`/`emitPtyControlEvent`/`buildMockEmptySearchEvent` 仍由 `scroll`/`search`/`subscribeEvents` 消费，`ptyOutputListeners`/`MAX_PTY_LISTENERS` 仍由 `mock-bridge.ts:14-15,101-109` 消费，保留合理。

## 新增发现

- 无。本轮改动仅删除死代码并为无效路径收空，未引入新的死代码或失效注释。

## 记录不修

- `mock-terminal.ts:8,17-19` 的 `mockScrollOffset` 仅在 `kill` 时清理，未 kill 的 mock 会话会残留条目（rev3 已记录）：mock-only 资源的可选后续整理，无生产影响。
- 文档/ADR/GLOSSARY/进度文件同步留给 P5。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
