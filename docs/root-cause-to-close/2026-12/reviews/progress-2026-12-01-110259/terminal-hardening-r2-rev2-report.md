## 范围

- scope：terminal-hardening
- phase：r2
- rev：2
- 审查目标：对 rev2 快照做独立二轮复核，覆盖正确性、回归、设计、副作用、安全、测试有效性、日志卫生与仓库规则；不复提已记录不修项（WebGL `onContextLoss` 在 rekey 后的 renderer 诊断标记残留，低风险，仅诊断）。
- 审查文件（仅 rev2 快照）：
  - `adlo_frontend_package.json-rev2.diff`
  - `adlo_frontend_src_app_components_terminal_XtermTerminal.tsx-rev2.diff`
  - `adlo_frontend_src_app_components_terminal___tests___XtermTerminal.resizeGuard.test.tsx-rev2.diff`
  - `adlo_frontend_src_app_features_about_thirdPartyNoticeNames.generated.ts-rev2.diff`
  - `adlo_frontend_src_app_features_about_thirdPartyNotices.generated.ts-rev2.diff`
  - `adlo_frontend_src_app_features_terminal___tests___terminalPtyRuntimeSingleton.test.ts-rev2.diff`
  - `adlo_frontend_src_app_features_terminal___tests___terminalXtermPool.test.ts-rev2.diff`
  - `adlo_frontend_src_app_features_terminal_terminalPtyRuntime.ts-rev2.diff`
  - `adlo_frontend_src_app_features_terminal_terminalXtermPool.ts-rev2.diff`
  - `adlo_frontend_src_test-setup.ts-rev2.diff`
  - `adlo_pnpm-lock.yaml-rev2.diff`
- 上下文参考：`manifest-rev2.md`、`terminal-hardening-r1-rev1-report.md`、`terminal-hardening-r1-rev2-report.md`、`review-brief.md`。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 [medium/正确性] `rekey()` 丢弃 `writeBuffers`/`writeFlushScheduled` 导致排队输出丢失：**已关闭**。`terminalXtermPool.ts-rev2.diff` 中 `rekey()` 在 entry 存在时先 `flushWriteBufferSync(fromSessionId)` 同步落地待写 chunk，再移动 pool entry 并写 `\x1bc`；entry 不存在分支也清理 `writeBuffers`/`writeFlushScheduled`。回归测试“rekey 前有待刷新的 writeBuffers 时先同步落地再写 RIS，避免丢输出”通过公共 `rekey()` 断言写入顺序 `['AB','\x1bc']`，删除 flush 会变红。
- F2 [medium/安全] `writeBuffers` 无容量上限：**已关闭**。`MAX_PENDING_WRITE_BYTES = 256 * 1024` 与 `enqueueWrite()` 超阈值同步 flush 策略已落地；已有 pool entry 的非测试写入统一走 `enqueueWrite()`；`release()`/rekey miss 清理 buffer/scheduled。cap 触发分支仍无端到端 public-path 单测（R1 rev2 已记录），但阈值与 flush 策略明确，非本轮回归。

## 新增发现

- 无需修复项。

## 记录不修

- [low/测试有效性] `terminalXtermPool.test.ts-rev2.diff` 的 “flushWriteBufferSync 同步清空 writeBuffers 并写入终端（F2 cap/flush helper）” 通过 `as unknown as` 直接调用私有方法并读取内部字段。该用例能在 helper 行为破坏时变红，但耦合内部实现；非本轮引入的行为/事实错误，不计入需修复项。后续若补 cap 端到端测试，可优先通过公共 `write()`/rAF 可控路径覆盖。
- [low/观察] `enqueueWrite()` 在空 buffer 收到单个超 `MAX_PENDING_WRITE_BYTES` chunk 时仍会入队等待 rAF（R1 rev2 已记录）；多 chunk 累积已受 cap 约束，本轮未见回归。
- [low/观察] WebGL `onContextLoss` 闭包捕获创建时 `sessionId`，rekey 后 renderer 诊断字段可能残留为 `webgl`（用户指定的已记录不修项）；不影响终端功能与数据路径。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
