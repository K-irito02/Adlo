## 范围

- scope：terminal-hardening
- phase：r1
- rev：2
- 复核目标：验证 rev1 F1/F2 关闭情况，并检查修复引入的回归（非全量复审）。
- 审查文件（仅 rev2 快照）：
  - `adlo_frontend_src_app_features_terminal_terminalXtermPool.ts-rev2.diff`
  - `adlo_frontend_src_app_features_terminal___tests___terminalXtermPool.test.ts-rev2.diff`
- 上下文参考：`terminal-hardening-r1-rev1-report.md`、`manifest-rev2.md`。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 [medium/正确性] `rekey()` 丢弃 `writeBuffers`/`writeFlushScheduled` 导致排队输出丢失：**已关闭**。
  - 证据：`terminalXtermPool.ts-rev2.diff` 中 `rekey()` 在找到 entry 后先调用 `this.flushWriteBufferSync(fromSessionId);`，再执行 `pool.delete`/改名/`pool.set`/`entry.terminal.write('\x1bc')`；`flushWriteBufferSync()` 同步取出并清理 `writeBuffers`/`writeFlushScheduled`，将 pending chunks `join('')` 后直接 `entry.terminal.write(joined)`。未命中 entry 的分支也补充清理 `writeBuffers`/`writeFlushScheduled`，避免残留。
  - 回归测试：`terminalXtermPool.test.ts-rev2.diff` 新增 “rekey 前有待刷新的 writeBuffers 时先同步落地再写 RIS，避免丢输出”，构造 old key 的 `writeBuffers=['A','B']` 与 `writeFlushScheduled`，断言写入顺序为 `['AB', '\x1bc']`、旧 key buffer/flush 标记清理、entry.sessionId 改为 new key。删除性推演：若移除 rekey 前的同步 flush，写入将只剩 `['\x1bc']`，该用例变红。
- F2 [medium/安全] `writeBuffers` 无容量上限：**已关闭**。
  - 证据：`terminalXtermPool.ts-rev2.diff` 新增 `private static MAX_PENDING_WRITE_BYTES = 256 * 1024;`。`enqueueWrite()` 在非测试环境累计 `bufferedBytes`，当 `bufferedBytes > 0 && bufferedBytes + data.length > MAX_PENDING_WRITE_BYTES` 时先调用 `flushWriteBufferSync(sessionId)`（显式策略：超阈值同步 flush 已缓冲内容），再将当前 `data` 入队并按需调度单次 rAF flush。`write()` 对已有 pool entry 的非测试路径改为走 `enqueueWrite()`；`release()`/rekey miss 也清理 `writeBuffers`/`writeFlushScheduled`。
  - 测试：新增 “flushWriteBufferSync 同步清空 writeBuffers 并写入终端（F2 cap/flush helper）”，验证 helper 同步写入、返回字节数并清理 buffer/scheduled。该测试覆盖 helper 行为；cap 触发分支本身未见端到端单测，但代码中阈值与 flush 策略明确存在。

## 新增发现

- 无。

## 记录不修

- `enqueueWrite()` 的 cap 判断为 `bufferedBytes > 0 && bufferedBytes + data.length > MAX_PENDING_WRITE_BYTES`，单个超过 256KB 的 chunk 在空 buffer 情况下不会被预先拆分/丢弃，而是入队等待下一次 rAF flush；这限制了多 chunk 累积增长，符合 F2 的主要风险收敛目标，且非本次修复引入的回归。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
