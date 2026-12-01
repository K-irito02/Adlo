## 范围

- scope：terminal-hardening
- phase：r1
- rev：1
- 审查文件（仅快照）：
  - `adlo_frontend_package.json-rev1.diff`
  - `adlo_frontend_src_app_components_terminal_XtermTerminal.tsx-rev1.diff`
  - `adlo_frontend_src_app_components_terminal___tests___XtermTerminal.resizeGuard.test.tsx-rev1.diff`
  - `adlo_frontend_src_app_features_about_thirdPartyNoticeNames.generated.ts-rev1.diff`
  - `adlo_frontend_src_app_features_about_thirdPartyNotices.generated.ts-rev1.diff`
  - `adlo_frontend_src_app_features_terminal___tests___terminalPtyRuntimeSingleton.test.ts-rev1.diff`
  - `adlo_frontend_src_app_features_terminal___tests___terminalXtermPool.test.ts-rev1.diff`
  - `adlo_frontend_src_app_features_terminal_terminalPtyRuntime.ts-rev1.diff`
  - `adlo_frontend_src_app_features_terminal_terminalXtermPool.ts-rev1.diff`
  - `adlo_frontend_src_test-setup.ts-rev1.diff`
  - `adlo_pnpm-lock.yaml-rev1.diff`

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

### F1 [severity: medium] [category: 正确性]
- 位置：`adlo/frontend/src/app/features/terminal/terminalXtermPool.ts:217-246`
- 描述：`rekey()` 在引入 rAF 写缓冲后，仍直接丢弃 `writeBuffers`/`writeFlushScheduled`，未把待刷新的终端输出转移或落地到被复用的 xterm 实例。若会话重命名（kill → 重新激活复用窗格）发生在输出入队与 rAF flush 之间，这段已接收但尚未写入 xterm 的输出会被静默丢失。
- 证据：快照 `adlo_frontend_src_app_features_terminal_terminalXtermPool.ts-rev1.diff` 显示 `write()` 在非测试环境把 pooled 写入放入 `writeBuffers` 并用 `requestAnimationFrame` 异步 flush；但 `rekey()` 在 entry 存在分支仅执行 `this.writeBuffers.delete(fromSessionId); this.writeFlushScheduled.delete(fromSessionId);` 后移动 pool entry，并直接 `entry.terminal.write('\x1bc')`。已调度的 rAF 回调仍会按旧 `sessionId` 查找 buffer/entry，因 buffer 已删、entry 已改名而 no-op，导致数据丢失。该路径由 `terminalPtyRuntime.ts` 的 `terminalXtermPool.rekey(replacedSessionId, sessionId)` 调用。
- 建议修复：在 `rekey()` 移动 entry 前，同步取出并清理 `fromSessionId` 的 `writeBuffers`/`writeFlushScheduled`；若有待写入 chunk，直接 `entry.terminal.write(chunks.join(''))`（或等价同步落地）再写 `\x1bc`，确保旧会话已排队输出不丢失且 stale rAF 仅 no-op。补一条覆盖“rekey 前有缓冲输出”场景的回归测试。

### F2 [severity: medium] [category: 安全]
- 位置：`adlo/frontend/src/app/features/terminal/terminalXtermPool.ts:55-121`
- 描述：新增的 `writeBuffers` 按 session 累积字符串块直到下一次 rAF flush，但没有容量上限；而旧的 `pendingOutput` 路径仍有 512KB 上限保护。高输出速率或 rAF 被节流/暂停（隐藏标签、后台窗口）时，缓冲可无界增长，造成内存压力。
- 证据：快照显示 `enqueueWrite()` 无条件 `chunks.push(data); this.writeBuffers.set(sessionId, chunks);`，仅在 rAF 回调中 `join` 并写入 xterm；没有类似 `MAX_PENDING_OUTPUT_CHARS` 的阈值或降级策略。对比同文件 `write()` 在无 pool entry 时仍保留 `if (buffered.length > MAX_PENDING_OUTPUT_CHARS) { this.pendingOutput.delete(sessionId); ... return; }`。
- 建议修复：为 `writeBuffers` 增加字节/字符上限（可复用或单独定义常量），超过阈值时采取明确策略（例如同步 flush 当前 buffer、或按现有 pending overflow 策略丢弃并打 debug 日志）；同时考虑页面隐藏/rAF 长时间不触发时的兜底 flush。为大输出/溢出路径补测试。

## 记录不修

- `adlo/frontend/src/app/features/about/thirdPartyNoticeNames.generated.ts`、`adlo/frontend/src/app/features/about/thirdPartyNotices.generated.ts`、`adlo/pnpm-lock.yaml` 为新增 `@xterm/addon-webgl` 后的生成/锁文件更新；快照中 hash、totals 与依赖声明一致，未见正确性问题。
- WebGL `onContextLoss` 回调捕获创建时的 `sessionId`，`rekey()` 后 renderer 标志可能不再更新；当前仅影响诊断字段 `renderer`，不影响终端功能，记录为低风险观察项。

## 结论

- 需修复项：2（medium 2）
- critical/high/medium/low：0 / 0 / 2 / 0
