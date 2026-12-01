# 终端 xterm.js TUI 显示异常候选加固与观测（2026-12-01）

> 状态：**候选加固 / 可观测性增强，未证实根因**。用户报告在 Adlo 0.1.1 dev Tauri 桌面终端运行 OpenCode TUI 时出现锯齿、resize 错位、隐藏/切回错位、偶发冻结；当时无法稳定复现，用户授权按候选方向做低风险防御性加固并补充日志。

## 用户报告症状（未复现证实）

1. TUI 绘制不平滑，边缘/描边有锯齿、凹凸。
2. 终端窗口大小变化后 TUI 错位/混乱/显示异常。
3. 终端标签/面板切换或隐藏后再显示，TUI 错位/样式乱/显示异常。
4. 偶发卡顿/冻结，鼠标点击和输入不起作用。
5. 对照：用户在 Windows 系统终端中使用同一 OpenCode TUI 无上述问题。

## 候选加固

| 方向 | 改动 | 代码 |
| --- | --- | --- |
| WebGL 优先渲染 | acquire 时尝试 `@xterm/addon-webgl`；`onContextLoss` 自动 dispose 并回退 canvas；记录 renderer 事件 | `adlo/frontend/src/app/features/terminal/terminalXtermPool.ts` |
| reattach/resize 刷新 | 可见恢复时 `fit -> proposeDimensions -> applySessionSize -> refresh`；resize fit 后 `refresh(0, rows-1)`；不可见不误 fit | `terminalXtermPool.ts`、`terminalPtyRuntime.ts`、`XtermTerminal.tsx` |
| PTY 输出合并写入 | pooled xterm 写入改为 rAF 合并 flush（test env 直写兼容）；rekey 前同步 flush 待写 buffer；writeBuffers 加 256KB cap | `terminalXtermPool.ts`、`terminalPtyRuntime.ts` |

## 观测日志

统一前缀 `[adl-terminal]`（`console.debug`，受 debugLogCollector 捕获，测试环境不输出）：

- `renderer.webgl-enabled` / `renderer.webgl-fallback` / `renderer.webgl-context-lost`
- `acquire.create` / `acquire.initial-fit` / `reattach.fit` / `reattach.skip-fit` / `reattach.fit-error`
- `resize.fit` / `resize.skip-fit` / `activate.fit-sync` / `activate.fit-error`
- `pty.resize`
- `output.chunk` / `output.flush` / `output.flush-cap` / `output.flush-sync-error` / `pending.drop-overflow`

## 验证

- 定向 vitest：`terminalXtermPool.test.ts`、`terminalPtyRuntimeSingleton.test.ts`、`XtermTerminal.resizeGuard.test.tsx`（33 tests passed）。
- `pnpm --dir frontend typecheck` 通过。
- `check:changed` 通过（含 vitest 597 files / 5713 passed）。
- GUI 复现验证待用户补充；若复现，请提供 `[adl-terminal]` 日志与截图/录屏。

## 已知低风险记录

- WebGL `onContextLoss` 捕获创建时 sessionId；rekey 后 renderer 诊断字段可能不更新，不影响终端功能。
- 单个超 256KB chunk 在空 writeBuffer 时仍入队等待 rAF；多 chunk 累积受 cap 约束。