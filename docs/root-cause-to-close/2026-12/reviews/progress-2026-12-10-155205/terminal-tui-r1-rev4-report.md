## 范围

- scope：terminal-tui
- phase：r1
- rev：4
- 审查文件（仅本轮 rev4 快照）：
  - `adlo/frontend/src/app/components/terminal/XtermTerminal.tsx`
  - `adlo/frontend/src/app/components/terminal/__tests__/XtermTerminal.resizeGuard.test.tsx`
  - `adlo/frontend/src/app/features/terminal/terminalXtermPool.ts`
  - `adlo/frontend/src/app/features/terminal/__tests__/terminalXtermPool.test.ts`
- 只读上下文：实际源码 `XtermTerminal.tsx:100-179`、快照 `terminal-tui-r1-rev3-report.md`。
- rev3→rev4 实际改动：仅 `XtermTerminal.tsx:128-132` 注释句（rev3 快照 1443 B → rev4 1491 B）。其余三文件快照字节数与内容逐行一致（resizeGuard 1587 B、terminalXtermPool.ts 769 B、terminalXtermPool.test.ts 2080 B），代码与测试零改动，故无需删除性推演重算。未运行测试/门禁（本轮无代码变更；rev2 已实跑两测试文件 21 用例全绿），未运行 `git diff/log/show`，未启动 dev server / 浏览器，无遗留端口与进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（low，注释同句自相矛盾：「留到下一次整屏重绘」vs「只有重启 TUI 恢复」）→ 已关闭。**
  - 现文（`XtermTerminal.tsx:130-132`）：「opencode TUI 实测平时按差分重绘、只在 SIGWINCH 时整屏重绘，因此这些残留会一直留到下一次整屏重绘（例如再改一次尺寸）才被覆盖，期间表现为重影 / 错行；重启 TUI 同样能恢复。」
  - 「只有重启 TUI 恢复」已删除，改为「重启 TUI 同样能恢复」——重启退为并列恢复路径之一，不再与前半句的「下一次整屏重绘」互相否定，矛盾消除。
  - 新增的「（例如再改一次尺寸）」把「下一次整屏重绘」落到可观测触发条件（再次 resize → 再次 SIGWINCH → 整屏重绘），与同子系统既有注释一致：`terminalResizeController.ts:10-11`「TUI 收到 SIGWINCH 会清整屏重绘」、`terminalXtermPool.ts:308`「收到 SIGWINCH 会自行清屏重绘」。
  - 语义自洽性核对：残留不会自动消失，只能被后续重绘覆盖；「再改一次尺寸」与「重启 TUI」两条路径最终都经由整屏重绘，故「例如…才被覆盖」与「同样能恢复」可同时成立，不再出现互斥断言。

## 新增发现

- 无。

## 记录不修

- [否定核验] 「确认没有新的绝对措辞」逐词核对本轮新增/改写注释行：无「必然 / 总是 / 永远 / 不会 / 不可达 / 唯一 / 所有…都 / 全部…都 / 都会 / 一律 / 只有」。保留的「只在 SIGWINCH 时整屏重绘」为 rev2 已存在句，已在 rev3 F2 关闭时经证据核定（限定主语「opencode TUI 实测」），非本轮引入。「一直留到下一次整屏重绘…才被覆盖」是被自身给出的清除条件封闭的时长描述（何时被覆盖），非「不可恢复/唯一路径」类断言，且与机制句一致，不另立 finding。
- [测试/覆盖边界] resizeGuard 顺序用例 `vi.spyOn(...).mockReturnValue(0)` 屏蔽真实落地，只验证调用与顺序；真实落地由 `terminalXtermPool.test.ts` 的 flush 用例覆盖（rev2 记录，本轮未变）。
- [测试/辨识度] resizeGuard 用例中组件 prop 与 `entry.sessionId` 同为 `'pty-test'`，无法区分实现取哪一个（rev2 记录，本轮未变）。
- [设计/风格] `flushPendingWrites` 为 `flushWriteBufferSync` 的纯转发（Middle Man），rev1 记录，本轮未扩大。
- [预存/正确性] `setFontSize` 的 `fit()` 与 `acquire` 重挂分支的 `fit()` 仍不在改网格前 flush（rev1 记录，本轮未触及）。
- [文档/P5] 进度文件与 `docs/**` 仍保留「永不覆盖」等旧措辞，按契约留给 P5。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
