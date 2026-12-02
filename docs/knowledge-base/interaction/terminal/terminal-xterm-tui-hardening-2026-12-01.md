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

## 修订（2026-12-02）：尺寸策略定稿与渲染器分工

resize 问题的根因已定位并修复（不再是「候选加固」）：原实现用 120ms 尾去抖把本地 fit 与 PTY 上报串行化，连续拖动期间不执行，停止后才补一帧。最终策略：

| 缓冲区 | 渲染器 | 尺寸提交 | 说明 |
| --- | --- | --- | --- |
| 普通 shell | DOM | rAF 合并 + 60ms 限频提交并同步 PTY，尾帧补一次 | 逐帧重排会让长行换行点每帧变化，叠加指针微小来回移动表现为左右抖动 |
| TUI（备用屏幕） | WebGL | 拖动期间冻结，停止 100ms 后一次提交 + 全量重绘 | 逐帧 resize 会清空画布产生黑屏，且 SIGWINCH 会触发整屏重绘 |

- 渲染器按 `terminal.buffer.onBufferChange` 切换：进入备用屏幕加载 WebglAddon，回到 shell dispose；`XtermTerminal` 挂载时也按当前缓冲区同步一次（池条目在标签切换期间存活）。两种渲染器字符宽度不同，切换后补一次 fit。
- TUI 提交前临时 `visibility: hidden`、下一帧恢复，消除 WebGL 画布 resize 的「瞬间假变大」。
- 最小化/失焦/面板隐藏时不测量；恢复可见由 ResizeObserver / `visibilitychange` / `focus` 重新收敛。

`[adl-terminal]` 日志键（尺寸相关）：`resize.measure`、`renderer.webgl-enabled` / `renderer.webgl-disabled` / `renderer.webgl-fallback` / `renderer.webgl-context-lost`。