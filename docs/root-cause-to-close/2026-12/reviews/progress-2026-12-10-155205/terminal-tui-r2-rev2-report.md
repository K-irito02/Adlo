## 范围

- scope：terminal-tui
- phase：r2
- rev：2
- 归属文件（按 r2-rev1 manifest 的 Scope ownership，4 个）：
  - `adlo/frontend/src/app/components/terminal/XtermTerminal.tsx`
  - `adlo/frontend/src/app/components/terminal/__tests__/XtermTerminal.resizeGuard.test.tsx`
  - `adlo/frontend/src/app/features/terminal/__tests__/terminalXtermPool.test.ts`
  - `adlo/frontend/src/app/features/terminal/terminalXtermPool.ts`
- 快照现状（过程观察，不计 finding）：`.review-diffs/` 下没有 `manifest-r2-rev2.md`（最新为 `manifest-r2-rev1.md`；r2-rev1 的四个 per-file diff 仍在）。本报告因此以**当前工作区源码**为主证据（权威），并用 r2-rev1 的 per-file diff 界定本轮改动面 = F1（`terminalXtermPool.ts` 删两段不可达分支）与 F2（同文件 JSDoc 改单位）。
- 只读上下文：`terminalResizeController.ts`、`terminalFitGuard.ts`、`terminal-tui-r1-rev4-report.md`、`terminal-tui-r2-rev1-report.md`。
- 审查面：rev≥2 收敛——只判上一轮主表两条 low 是否关闭，以及本轮修复是否引入回归 / 契约错误；顺带核死代码与注释一致性。
- 未运行测试与门禁（两条均为可由源码可达性直接判定的清理项）；未执行 `git diff/log/show`；未启动 dev server / 浏览器，无遗留进程与端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（low，`enqueueWrite` 开头「`!existing` 回退」与「TEST 直写」两段不可达）→ 已关闭。**
  - 现文 `terminalXtermPool.ts:165-213`：`enqueueWrite` 首行即 `const chunks = this.writeBuffers.get(sessionId) ?? [];`，两段分支已删除，函数只负责「按上限 flush + 入缓冲 + 调度 rAF」。
  - 入口门控仍在 `write()`（`:224-233`）：`const existing = this.get(sessionId)` → `if (existing) { if (isTermTestEnv) { existing.terminal.write(data); return; } this.enqueueWrite(...); return; }`，与删除前的前置条件逐条对应；`enqueueWrite` 唯一调用点仍是 `:231`（grep 全仓仅 `:165` 定义 + `:231` 调用）。
  - 无残留局部变量：`enqueueWrite` 内 `chunks`、`bufferedBytes`、`nextChunks`、`flushed` 均被使用，随分支删除的 `existing` 已不存在。
  - `isTermTestEnv` 未变成死代码：仍有 3 处消费——`:13`（`termDebug` 早退）、`:227`（`write()` 的 TEST 直写）、`:334`（`tryLoadWebglAddon` 早退）。
  - 删除性推演：被删两分支在 r2-rev1 时已不可达（`write()` 同步门控，两次 `get` 之间无 await/交错写入；`isTermTestEnv` 为模块级常量），删除不改变任何行为，故“无测试变红”是预期而非覆盖缺失。删除后也没有留下声称兜底的注释（原建议的“调用前置条件”注释属可选，未加不影响正确性）。
- **F2（low，`flushPendingWrites` 的 JSDoc 写「字节数」，实际返回 `joined.length`）→ 已关闭。**
  - 现文 `terminalXtermPool.ts:215-221`：「返回落地长度（UTF-16 码元数，与 `terminal.write` 入参 `length` 同口径，不是字节数）」。
  - 与实现逐字对应：`flushWriteBufferSync`（`:140-163`）在 `:153` 把 `joined` 原样传给 `entry.terminal.write(joined)`，`:162` 返回 `joined.length`；故“与传给 `terminal.write` 的字符串 `length` 同口径”成立。
  - 失败/空操作路径（`:143-150`、`:160`）返回 0，与“落地长度”语义一致（未落地即长度 0）。
  - 用例同步吻合：`terminalXtermPool.test.ts:144` 断言 `toBe('old-frame-aold-frame-b'.length)`、`:150` 断言空操作 `toBe(0)`，改措辞未造成标题/断言漂移。

## 新增发现

- 无。本轮改动只删不可达分支 + 修正单位措辞，未触及调用顺序、缓冲生命周期、renderer 切换与 rAF 调度；`XtermTerminal.tsx:133` 的 flush 调用、`resize()` 前后顺序与 `terminal-tui-r2-rev1` 报告描述一致。

## 记录不修

- [术语/预存] `terminalXtermPool.ts:252`/`:254`（rekey 注释）仍用「已排队的字节」「旧字节不会落进新会话」，严格说是 UTF-16 字符串块而非字节。该处承诺的是**写入顺序**（RIS 排在写队列末尾），单位用词不承载数值语义，且为改前既有、不在本轮 diff 行；不改，避免为措辞扩大改动面。
- [命名/预存] `MAX_PENDING_WRITE_BYTES`（`:63`）与 `bufferedBytes`（`:167`）实际按 `String.length`（UTF-16 码元）比较，与 F2 同源口径问题；属改前既有，改名会牵动既有用例，留给后续统一（r2-rev1 已记录）。
- [设计/风格] `flushPendingWrites` 仍是对私有 `flushWriteBufferSync` 的纯转发（Middle Man），仅 1 个生产调用方（`XtermTerminal.tsx:133`）；R1 rev1/rev3 与 r2-rev1 已记录，本轮未扩大。
- [优化] rAF 回调（`:188-212`）与 `flushWriteBufferSync`（`:140-163`）仍重复 join/delete/write 形状，可选抽公共 helper（R1 rev1 记录）。
- [测试/覆盖边界] `XtermTerminal.resizeGuard.test.tsx:114` 用 `mockReturnValue(0)` 屏蔽真实落地，只验证调用与顺序；真实落地由 `terminalXtermPool.test.ts:127-154` 覆盖（R1/r2-rev1 已记录）。
- [测试/辨识度] `XtermTerminal.resizeGuard.test.tsx:123` 断言的 `'pty-test'` 同为组件 prop 与 `entry.sessionId`，无法区分实现取哪一个（R1 rev4 记录）。
- [导出面/预存] `readTerminalFontSize` / `readTerminalFontFamily` / `readTerminalTheme` 仅模块内使用，`export` 可收紧（改前既有，R2 rev1 记录）。
- [文档/P5] `docs/**` 与进度文件的措辞按契约留给 P5，不计入本报告。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
