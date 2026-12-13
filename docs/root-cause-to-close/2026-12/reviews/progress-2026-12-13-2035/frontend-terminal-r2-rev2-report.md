## 范围

- scope：frontend-terminal
- phase：r2
- rev：2（清单：`manifest-r2-rev2.md`）
- owner 文件（6）：`terminalXtermPool.ts`、`terminalPerfCounters.ts`、`main.tsx`、`__tests__/terminalXtermPool.test.ts`、`__tests__/terminalPerfCounters.test.ts`、`__tests__/terminalPtyRuntimeSingleton.test.ts`
- 本轮实际变化：`## Scope changes` 只标记 frontend-terminal，且该 scope 内仅 `terminalXtermPool.ts` 的 rev2 快照与 rev1 不同（12724 → 12963 字节）。逐行比对两份快照后，差异仅两处：删除 `takeBudgeted` 的 `parts.length === 0 → return null`（rev1 F1），删除 `tryLoadWebglAddon` 的 `isTermTestEnv` 短路（rev1 F2）。其余 5 个 owner 文件与 rev1 逐字节相同，沿用 rev1 的复核结论。
- 只读上下文：`src/test-setup.ts`（`@xterm/addon-webgl` 全局 mock、rAF polyfill）、`src/app/components/terminal/XtermTerminal.tsx`（`enableWebgl` 唯一生产调用点）、`__tests__/XtermTerminal.resizeGuard.test.tsx`（`enableWebgl` 的 spy 用法）、`__tests__/terminalXtermPool.test.ts`（本地 xterm / webgl mock 与 `loadAddon` 空实现）。
- 约束遵守：只读源码、只写本报告；未运行测试套件、未启动 dev server、未占用端口、未跑 `git diff/log/show`；用例有效性用删除性推演判断。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（`takeBudgeted` 的不可达空 parts 分支）— 已关闭。** `takeBudgeted`（`terminalXtermPool.ts:261-301`）循环后只剩「chunks 清空则删缓冲 / 否则按 `taken` 递减字节数」的记账，`return { data: parts.join(''), remaining }`（`:300`）不再有空分支。逐一核对用户点名的两条路径：
  - **返回类型**：仍为 `{ data: string; remaining: number } | null`（`:264`），`null` 现在只来自入口判空（`:266-269`），类型与实现一致，没有留下「声明可 null 却永不为 null」或反向的契约错误。
  - **null 路径可达性（删掉分支后不是死类型）**：`flushWriteBufferSync`（`:226-227`）会 `writeFlushScheduled.delete` 但无法取消已排程的 `requestAnimationFrame`；`rekey` 先同步落地（`:553`）再复用实例，`release`（`:776` 附近）直接删缓冲——这些动作之后那条已在途的 rAF 回调仍会进入 `flushScheduledBatch`，此时 `writeBuffers` 无条目，`takeBudgeted` 返回 `null`。既有用例 `terminalXtermPool.test.ts:109` 的 rekey-带缓冲场景正好覆盖这条时序（同步落地后残留定时器）。
  - **`flushScheduledBatch` 对 `null` 的处理**（`:321-324`）：`if (!batch) return;` 在解引用 `batch.data` 之前，且入口已 `writeFlushScheduled.delete`，不会留下「已标记调度但无数据」的悬挂状态；`takeBudgeted` 的空路径已清掉该会话的 `writeBufferBytes`（`:267`），不残留字节计数。
  - 删除后无新的空 `parts` 情形：唯一调用点传常量预算 `PARSE_BUDGET_HIDDEN`(8 KiB)/`PARSE_BUDGET_VISIBLE`(256 KiB)（`:319-320`），且入口保证 `chunks.length > 0`、`taken = 0 < budget`，首轮必进循环体并 `parts.push(...)`（空串 chunk 也走 `:275` 分支被 push）。
- **F2（`tryLoadWebglAddon` 的 `isTermTestEnv` 短路）— 已关闭。** `:625-649` 现直接 `new WebglAddon()` → `onContextLoss` → `loadAddon`，失败统一由既有 `catch` 收成 `renderer.webgl-fallback`。核对删除后的覆盖：
  - 常量未变成死符号：`isTermTestEnv` 仍被 `termDebug`（`:54`）与 `write` 的 TEST 分支（`:508`）使用，不会触发 unused 告警。
  - 测试侧行为不变：全仓调用 `enableWebgl` 的只有 `XtermTerminal.tsx:137` 与 `XtermTerminal.resizeGuard.test.tsx:320/330/356`——前者由 `acquire` mock 隔离（`:109`），后三处要么只 spy 不断言执行（`:320` 断言「shell 不调用」），要么整体 `mockImplementation`，没有任何用例进入真实 `tryLoadWebglAddon`；两个终端用例文件还各自本地 mock 了 `@xterm/addon-webgl`（`terminalXtermPool.test.ts:48-53`、`terminalPtyRuntimeSingleton.test.ts:10`），即使将来有用例进入，mock 类也满足被调用的 `onContextLoss`/`dispose`，`Terminal.loadAddon` 在池用例里是空实现（`terminalXtermPool.test.ts:26`）。
  - 生产侧无行为变化：`import.meta.env.TEST` 在构建里恒 falsy，删掉的只是测试期提前返回；WebGL 装载仍受同一条 `try/catch` 与「仅 alternate buffer 才调用」的入口约束。
  - 无遗留失效注释：全文件对 WebGL/测试环境的注释（`:82`、`:591-595`、`:509-510`）均未承诺「测试环境不装载 WebGL」。

## 新增发现

- 无。

## 记录不修

- `takeBudgeted` 删除空分支后隐含「`budget > 0`」这一前置条件（`:272` 的 `taken < budget` 不成立时会返回 `{ data: '', remaining: >0 }`，`flushScheduledBatch:348` 会逐帧重排一次空写）。当前两个预算都是 ≥ 8 KiB 的文件内常量、`takeBudgeted` 为私有且只有一个调用点，无任何可达路径；属可选硬化（在入口断言或钳 `budget` 到 ≥ 1），不影响本轮结论。
- 两处修复都是删除不可达/测试期专属代码，按简报「删除性推演」无法也不应由回归用例保护：断言「空 parts 返回 null」需要传入 ≤0 预算才可能变红，断言「测试期不装载 WebGL」需要真实调用 `enableWebgl` 才可能变红，二者都属对已删除死路径的锁死，故本轮不要求补用例。
- `setFontSize` 的 `if (entry.terminal.options)`（rev1 记录不修第 5 条）本轮文件虽被再次触碰，但该行不在 rev2 改动内，仍按 rev1 理由留待后续连同测试一起处理。
- 文档（ADR 0052、architecture/performance/progress）的事实与措辞按简报留给 P5，不进本表。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
