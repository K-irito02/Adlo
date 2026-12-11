## 范围

- scope：terminal-grid；phase：r1；rev：4；契约为 `.agents/skills/root-cause-to-close/references/review-brief.md`。
- 本轮只看 rev4 快照（`manifest-r1-rev4.md` + 9 个 owner 文件的 `*-r1-rev4.diff`）与工作区源码；未看增量、未复用旧 rev diff、未跑 `git diff`。
- 9 个 owner 文件中 rev4 实际改动仅 1 个：`terminalResizeController.ts`（diff 4.6KB→4.8KB）；其余 8 个（`XtermTerminal.tsx`、`XtermTerminal.resizeGuard.test.tsx`、`terminalResizeController.test.ts`、`terminalXtermPool.ts`、`terminalXtermPool.test.ts`、`terminalPtyRuntime.ts`、`pty-ws.ts`、`pty-ws.test.ts`）rev4 diff 与 rev3 逐字节同尺寸，按本轮范围视为未改动。
- 改动内容：仅 `lastGrid` 字段注释一行（`terminalResizeController.ts:81`）。与 rev3 diff 逐 hunk 对照，其余 hunk（文件头、`TerminalResizeTarget`/`Options` 契约、`deferred` 注释、`settle` 回调、`commit`）文本完全一致，未夹带行为改动。
- 方法：`commit()`/`pump()` 的读取点与注释逐句对照；`applyGrid` 排队路径复核；断言词人工核对（`claims-r1-rev4.md` 未收录该行，需要自证）。**未运行测试、未起进程、未占端口。**

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1 已关闭**（`lastGrid` 注释与实际语义相反）。
  - 现注释：「最近一次提交请求的网格尺寸（提交是排队的，可能尚未在 xterm 生效；仅用于去重）」（`terminalResizeController.ts:81`）。
  - 「最近一次提交请求」与唯一写入点一致：`commit():234` 在 `target.apply` 之前赋值，且 `lastGrid` 在其他任何位置都不写（全仓 `lastGrid` 仅 4 处：声明 `:82`、唯一写 `:234`、两个读 `:149`/`:160`）。
  - 「提交是排队的」与实现一致：`apply` → `terminalXtermPool.applyGrid`（`terminalXtermPool.ts:255-285`）先 `flushPendingWrites` 再用 `entry.terminal.write('', () => commitGrid(...))` 把 resize 排到 xterm 解析队列末尾，真正的 `terminal.resize` 在 `commitGrid:309`；若目标条目已消失则 `commitGrid:292-293` 直接返回，尺寸确实可能永不落地，注释的「可能尚未在 xterm 生效」是安全（偏弱）表述，不构成反向承诺。
  - 「仅用于去重」可枚举自证：两个读取点都是 `sameViewport(this.lastGrid, dims)` 的相等判断（TUI 分支 `:149` 额外要求 `deferred === null`，shell 分支 `:160`），没有任何位置把 `lastGrid` 当作 `terminal.cols/rows` 或上报值使用；字段为 `private`，无跨文件读点。
  - 与新加的 `commit` 内注释（`:237-238`「xterm 的输出解析是异步的，这里不能假定 resize 已同步生效」）不再矛盾，两者描述同一事实。

## 新增发现

- 无。仅一行注释变更，未引入行为、契约或测试可观察差异；新措辞无绝对断言（「可能尚未」是保留态，「仅用于去重」有上述 4 处调用点自证），与 `pump()` 的两处去重读取语义一致。

## 记录不修

- rev3 的「记录不修」各项（`resizeGuard.test.tsx:139` 的 flush 措辞、`tests-ack-r1-rev2.md` 旧标题、`flushPendingWrites` 保留公开、`settleRefreshMs` 命名、重挂期 PTY 上报时机、TUI settle 不再无条件 refresh）本轮均未触及，无需重新判定，沿用 rev3 结论。
- 注释只写「可能尚未在 xterm 生效」，未点明「条目消失时永不生效」。属可选细化，不影响去重语义（对最后一次提交去重是刻意行为，避免同一目标重复排队），不要求改写。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
