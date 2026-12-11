## 范围

- scope：terminal-grid（phase r2 / rev4）；契约 `.agents/skills/root-cause-to-close/references/review-brief.md`。
- 读 `manifest-r2-rev4.md` 与 9 个 owner 文件的 `*-r2-rev4.diff`，对工作区源码逐条复核。按派发说明，rev4 相对 rev3 的实际增量只有 `XtermTerminal.resizeGuard.test.tsx:141` 的一行注释（`flushPendingWrites` → `flushWriteBufferSync`），因此本轮以「上轮 F1 是否关闭 + 是否仍有已删除符号的引用」为定向目标；其余 8 个文件按 R2 清理面只做残留引用扫描，不重复重审 rev3 已关闭的面。
- 方法：读 rev4 快照 diff + 当前源码行（`read`），用 `grep` 在 `adlo/frontend/src` 与工作区根扫已删除符号。未跑 `git diff/log/show`、未跑测试、未起进程、未占端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（low，测试注释引用已删除的 `flushPendingWrites`）→ 已关闭。** 现 `XtermTerminal.resizeGuard.test.tsx:141` 为「不用 spy 包装 `flushWriteBufferSync`：那会让本用例无法验证真实的写入顺序。」标识符存在且语义正确：`flushWriteBufferSync` 是池的私有同步落地方法（`terminalXtermPool.ts:158`，被 `:190` 容量溢出、`:262` applyGrid 入口、`:396` rekey 前落地调用）；本用例确实没有 spy 任何方法，而是直接给真实池单例的 `writeBuffers` 播种旧帧（`:143`），再断言真实 `terminal.write` 的调用顺序（`:150-154`），与「不 spy、验证真实写入顺序」一致。`rev3` F1 的两条可选修复（删除该行 / 改写引用）中，本轮采用了改写引用，同样消除了悬空标识符。
- rev3「记录不修」各项（`pty-ws` 的 `knownSessions`/`list()`、重挂期 `onGridApplied` 漏报边缘、TUI settle 不再无条件 refresh、`bufferTypeOf`/`grid.applied` 日志、rekey/release 的 `pendingGrid` 清理、`requestFit` 非零调用包装、`applyGrid` 强断言注释）：rev4 未触及这些面，无新证据推翻，维持不修。

## 新增发现

- 无。

## 记录不修

- **已删除符号的文档残留（P5 处理，不进主表）**：`docs/architecture/features/terminal.md:39` 仍写池入口「先 `flushPendingWrites`」；`docs/root-cause-to-close/2026-12/progress-2026-12-11-160625.md:46` 仍描述「先 `flushPendingWrites`……回调里再 flush 一次」（现存实现为 `flushWriteBufferSync` + 一次空写入排队，`commitGrid` 内不再 flush）。两处均属 `docs/**`，按契约由主代理 P5 统一同步。
- 代码内的残留引用扫描结果为零：`adlo/frontend/src` 全量 grep `flushPendingWrites` / `SHELL_COMMIT_INTERVAL_MS` / `shellCommitIntervalMs` / `settleRefreshMs` 均无命中；`TerminalResizeTarget` 已无 `report` / `refresh` 实现方或消费方（`terminalPtyRuntime.ts` 等处的 `report:` 命中是页面元信息 client，同名不同物）；`XtermTerminal.tsx` 与 `terminalPtyRuntime.ts` 的入口都已改为 `applyGrid` / `requestFit`。
- 控制器头注释的 `SHELL_RESIZE_COMMIT_INTERVAL_MS`（60ms）与 `TERMINAL_RESIZE_SETTLE_MS`（100ms）与常量定义（`terminalResizeController.ts:54-55`）一致；`XtermTerminal.tsx:29` 注释中的「100ms」与 `TERMINAL_RESIZE_SETTLE_MS` 一致。
- 文档与进度文件（`docs/**`、`GLOSSARY.md`、进度文件）按契约留 P5 同步，不在本轮判定。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
