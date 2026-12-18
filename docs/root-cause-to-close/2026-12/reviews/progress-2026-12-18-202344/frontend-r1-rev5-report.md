## 范围

- scope：frontend
- phase：r1
- rev：5
- 审查范围：`.review-diffs/manifest-r1-rev5.md` 归属 `frontend` 的 39 个快照文件；按快照哈希比对，仅 `adlo/frontend/src/app/components/terminal/__tests__/XtermTerminal.resizeGuard.test.tsx` 与 rev4 不同，其余 38 个 frontend 文件逐字节未变（backend 未变化）。已对照工作树源码 `XtermTerminal.tsx:143-196`、`terminalResizeController.ts`、`terminalTiming.ts` 与 `.review-diffs/tests-ack-r1-rev5.md` 核对；未修改源码、未运行测试套件、未启动 dev server、未使用 git diff/log/show。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- rev4 主表 F1（`文档隐藏转可见时恢复 WebGL 并延迟 refit` 用例在删除 `XtermTerminal.tsx:191` 的 `refitAfterRendererChange()` 后仍为绿，延迟 refit 无回归保护，注释/tests-ack 与断言不符）已关闭：rev5 用例第 518-525 行先在 `act(() => { flushFrame(); })` 中执行可见性恢复排队的帧并落地立即 `requestFit` 的测量，再于第 521 行 `proposeDimensions.mockClear()`，随后第 523 行 `vi.advanceTimersByTime(TERMINAL_RENDERER_REFIT_MS)` 触发 `refitAfterRendererChange` 的 80ms 定时器（第 149 行），第 524 行 `flushFrame()` 执行其排队的 `requestFit` rAF，第 526 行断言 `proposeDimensions` 被再次调用。
  - 删除性推演：删除 `XtermTerminal.tsx:191` 的 `refitAfterRendererChange()` 后，恢复可见仍由第 194 行立即 `requestFit()` 在第一次 `flushFrame()` 中调用一次 `proposeDimensions`（第 521 行随后清空计数）；`onVisibilityOrResize` 不再设置 80ms refit 定时器，80ms 推进仅小于 `TERMINAL_RESIZE_SETTLE_MS`（120ms，`terminalTiming.ts:10`）的 settle 定时器不会被触发，第 524 行无 rAF 可执行，第 526 行 `toHaveBeenCalled()` 变红。仅删除 `syncRendererForBuffer` 或 `enableWebgl` 时第 516 行 `enable` 断言变红。标题承诺的「恢复 WebGL」与「延迟 refit」均有会失败的断言对应（强制项 9）。
  - 第 517 行注释与 tests-ack 第 7 行描述已与实际流程一致：第一次 `flushFrame()` 归因于恢复可见的立即 fit（`refitAfterRendererChange` 的立即 rAF 与第 194 行 `requestFit` 被控制器合并为同一次测量），清空后验证的正是 80ms 延迟 refit。
- rev3/rev4 已确认关闭的历史项（notificationSlice 裁掉 `activePopupId`、appPerfMetrics 预览 perf 写失败一次告警、hostVisible 恢复 WebGL 与隐藏期间 buffer 切换不启用、backgroundVideoStage 与 useBrowserWebView 注释）本轮未触及对应文件，保持关闭。

## 新增发现

### 无
- 无新增需修复项；rev5 仅调整测试用例的断言次序、注释与 `TERMINAL_RENDERER_REFIT_MS` 导入，未发现回归或契约错误。

## 记录不修

- 文档类（`docs/performance/auto-perf-telemetry-handoff.md`、进度文件）留给 P5 同步。
- 观察（非本轮回归，沿用 rev3/rev4）：`appPerfMetrics.telemetry.test.ts:29-33` 的 `fetchMock.mock.calls.some(... 'write-perf-log')` 不能单独证明第二次排队写入真正发出，属可选增强。
- 观察（非本轮回归，沿用 rev3/rev4）：`notificationSlice.removeNotification` 删除当前 `activePopupId` 对应通知时未同步清空 `activePopupId`。
- 观察（非本轮回归，沿用 rev3/rev4）：`previewWorkspaceService/index.ts:654-670` 的 `appendPerfLog` 失败转 `IO_ERROR` 路由分支尚无直接单测。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
