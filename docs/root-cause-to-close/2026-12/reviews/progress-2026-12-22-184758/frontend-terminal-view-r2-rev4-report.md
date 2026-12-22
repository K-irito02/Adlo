## 范围

- scope：frontend-terminal-view
- phase：r2
- rev：4
- 审查文件：manifest `frontend-terminal-view (36)` 全部 36 项；只读 `.review-diffs/*-r2-rev4.diff` 与当前源码。本轮核对上一轮两条注释类 low（F1/F2）的修复，并检查修复是否引入回归或契约错误。未运行测试套件、未启动 dev server（无占用端口、无后台进程）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（low，文档，`terminalResizeController.ts` dispose JSDoc 残留「定时器」）：已关闭**。当前 `adlo/frontend/src/app/features/terminal/terminalResizeController.ts:76` 为 `/** 取消挂起的帧并失效（卸载或实例释放时调用）。 */`，与主代理 4d 说明一致。`dispose`（`:77-87`）实际仅取消 rAF `frameHandle`、清 `pending` 并置 `disposed`，`TerminalResizeTiming`（`:27-30`）只有 `requestFrame` / `cancelFrame`，类内无定时器；全 scope 检索 `setTimer` / `clearTimer` / `settleTimer` / `deferredIsTui` / `TERMINAL_RESIZE_SETTLE_MS` 零命中，注释与实现逐句相符。测试 `terminalResizeController.test.ts:107-117` 仍覆盖 dispose 取消挂起帧与失效后不再调度。
- **F2（low，文档，`TerminalPanel.test.tsx:15-16` 文件头「只验证自定义布局卡片」与用例范围不符）：已关闭**。当前 `adlo/frontend/src/app/features/terminal/__tests__/TerminalPanel.test.tsx:15-16` 为「本文件验证右面板终端操作接线：增加终端禁用态、自定义布局卡片、更多操作菜单；PTY 生命周期、布局 Hook 与工作区树均与该接线无关，予以隔离。」，与主代理 4d 说明一致。对照文件内三个 `describe`（`:140` 增加终端禁用态、`:155` 自定义布局卡片接线、`:226` 更多操作 → 边界线）与 mock 隔离对象（`useTerminalPtyLifecycle` / `useTerminalPaneLayout` / `workspace-terminal`），文案与实际覆盖面逐项相符，无残留「只验证」措辞。

## 新增发现

- 无。本轮两条修复仅改注释措辞，未触及逻辑；当前源码与 rev4 快照 diff 无新增死代码、失效注释或契约错误。

## 记录不修

- 文档 / ADR / GLOSSARY / 进度文件与 `docs/performance/*` 的事实漂移由 P5 统一同步，不在 R2 主表。
- 其余上一轮记录项（跨 scope 或纯风格）沿用既有结论，本轮无新增。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0
