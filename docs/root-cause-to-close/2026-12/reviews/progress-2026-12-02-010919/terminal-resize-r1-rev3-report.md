## 范围

- scope：terminal-resize
- phase：r1
- rev：3
- 快照：`.review-diffs/*-rev3.diff` 6 个文件（控制器 / 组件 / 池 / 两个测试 + PTY 单例测试），仅审 rev3，未复用 rev1/rev2 增量。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- T-F1 已关闭。`terminalResizeController.ts:207-209` 在 settle 回调里先判 `canFit` 保底保留，再以 `!this.target.isTui()` 丢弃 `deferred` 并返回；`XtermTerminal.tsx:109-115` 的 `isTui()` 读取当前 `buffer.active.type`。新增用例 `terminalResizeController.test.ts:229-247` 构造「TUI 冻结目标 → 缓冲区切回 shell → settle 到点」；删除该分支后 settle 会提交旧目标 `{90,24}`，`applyCalls`/`reports` 为空的首组断言即变红，删除性推演成立。
  - isTui 读取时序（本轮重点）：正常 TUI 提交时 `buffer.active.type` 为 `alternate`，settle 读到 `true` 走 commit；只有真实离开备用屏幕才读到 `false`。离屏（`canFit=false`）时 `deferred` 被保留、恢复可见后 requestFit 重进 settle；在屏离开 TUI 时 `XtermTerminal.tsx:200-205` 的 `onBufferChange` → `refitAfterRendererChange` 会触发 shell 分支按当前渲染器重新测量，目标不会永久丢失。未发现正常 TUI 提交被误丢的路径。
- T-F2 已关闭。`terminalXtermPool.ts:319` 注释已改为「离开备用屏幕时恢复 DOM 渲染器（shell 限频重排需要）。」，不再声称 shell 逐帧 resize；全文件复核无残留「逐帧 shell」表述。
- T-F3 已关闭。`terminalResizeController.test.ts:249-263` 先 TUI requestFit+flush 落下 `deferred`，再 requestFit 挂起一帧、`dispose()` 后 `flushFrame()`+`advance(500)`，断言无 apply/report；若 dispose 不清理 `deferred`/settle（且 `disposed` 守卫缺失），settle 会提交 `{80,24}` 使断言变红，用例已真正构造标题承诺的挂起帧。

## 新增发现

- 无。

## 记录不修

- context-loss 处理器按旧 sessionId 查池（pre-existing，rev3 未改；离开 TUI 时 `disableWebgl` 会清 `webglAddon`），沿用上轮保留理由。
- `enableWebgl` 在 `loadAddon` 之后才写 `entry.webglAddon`，加载期同步 context loss 的推测性边界（rev3 未触及），沿用上轮保留理由。
- 静止窗口 rAF 被节流时「离开 TUI 又立即回到 TUI」可能让 settle 先提交一次旧冻结尺寸，下一帧 refit 会重新收敛（推测边界、无持久错误），不构成本轮修复项。
- dispose 用例把全局 `cancelAnimationFrame` stub 为 no-op，挂起帧实际由 `disposed` 守卫短路；断言「无 apply/report」与标题承诺一致，属测试实现细节。
- 复核顺带确认：`PooledXterm` 删除 `renderer` 字段后全仓无残留读取点；xterm 6 的 `RenderService.handleResize` 内部会 `_fullRefresh()`，shell 分支不再显式 `refresh` 不构成重绘回归。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
