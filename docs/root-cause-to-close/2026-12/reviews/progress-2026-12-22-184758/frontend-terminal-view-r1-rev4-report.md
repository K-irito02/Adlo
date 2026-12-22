## 范围

- scope：frontend-terminal-view
- phase：r1
- rev：4
- 审查文件：manifest `frontend-terminal-view (36)` 中本轮有变化的 5 个文件（`TerminalView.tsx`、`__tests__/TerminalView.test.tsx`、`terminalTiming.ts`、`terminalPerfCounters.ts`、`useTerminalShellManagement.ts`）；其余同 scope 文件与 rev3 逐字节相同，沿用 rev3 已审结论。只读 `.review-diffs/*-r1-rev4.diff` 快照与当前工作区源码，未运行测试套件、未启动 dev server（无占用端口、无后台进程）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`handleScrollbarPointerDown` 在读取 `view` 后才清理旧 pending，确认 offset 覆盖新交互起点）：已关闭。`TerminalView.tsx:1367-1378` 先在 `:1368` 调用 `clearScrollbarRelease()`（其内 `publishScrollbarView(scrollbarRef.current)` 同步更新 `scrollbarViewRef.current`），之后 `:1369` 才读取 `view`/`confirmed` 建立 `startOffset`，轨道点击的 `publishScrollbarView({ ...view, offset: startOffset })` 不再被旧确认 offset 覆盖；`drag.startOffset`、`drag.previewOffset` 与渲染拇指一致。新增用例 `keeps a new scrollbar interaction start when a previous release preview is still pending`（`TerminalView.test.tsx:1523-1572`）在 pending 预览 40% 期间点击轨道 clientY=25（startOffset 10 → 拇指 10%）并断言 `thumb.style.top === '10%'`；按 `tests-ack-r1-rev4.md:30` 推演，把 `clearScrollbarRelease()` 移回读取 `view` 与点击 publish 之后会使拇指停在确认 offset 12%，断言变红，回归保护有效。`terminalPerfCounters`/`TerminalView` 其余滚动条路径（wheel、pointerdown 外部点击恢复确认 offset）用例保持通过语义，无回归。
- F2（`terminalTiming.ts` 残留零引用 `TERMINAL_RENDERER_REFIT_MS` 与过时的 `scheduleTerminalFrame` 注释）：已关闭。工作区全 `adlo` 搜索已无 `TERMINAL_RENDERER_REFIT_MS`；`terminalTiming.ts:18` 注释已改为「窗格拖拽、resize 网格提交、PTY 容器就绪轮询共用」，与当前调用点一致（`useTerminalPaneLayout.ts:325,400,492`、`terminalResizeController.ts:40`、`terminalPtyRuntime.ts:343`）；头注释历史说明与现状无冲突。
- F3（`useTerminalShellManagement.ts:11` 菜单清单漂移与 `terminalPerfCounters.ts:24` maxFlushMs 耗时描述漂移）：已关闭。`useTerminalShellManagement.ts:11` 已改为「更多操作菜单（菜单项定义见 useTerminalMenus；目标由 useTerminalMenus 直读 store 派生，不经本层透传）」，不再复述会漂移的菜单清单；`terminalPerfCounters.ts:24-25` 已改为「单次渲染绘制耗时（ms）」，与 `TerminalView.tsx:524-558` 只包住 `renderer.render` 的计时一致。

## 新增发现

- 无。本轮 5 个变化文件均为上述 3 项的定向修复与配套用例/注释，未引入新的行为回归、死代码或注释/实现漂移；`tests-ack-r1-rev4.md` 新增用例的删除性推演成立。

## 记录不修

- `adlo/frontend/src/app/features/terminal/terminalTransport.ts:28-75, 95-98, 124-126`：`legacyKeySequence` 与 `paste`/`input` 回退仅在 bridge 缺 `sendKey`/`paste` 时可达，当前四端 bridge 均已实现这些方法，属可选清理（沿用前轮记录，理由见进度文件）。
- `adlo/frontend/src/app/components/terminal/__tests__/TerminalView.test.tsx:1588-1595` 附近：主题用例 mock 的 `--selection` 变量已不再被 `readTerminalRenderTheme`（读 `--editor-selection`）使用，该字段未被断言，属可选测试清理（沿用前轮记录）。
- 文档 / ADR / GLOSSARY / 进度文件与 `docs/performance/terminal-libghostty-vt-perf.md`、`auto-perf-telemetry-handoff.md` 中已移除字段说明由 P5 统一同步，不在 R1 主表。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0
