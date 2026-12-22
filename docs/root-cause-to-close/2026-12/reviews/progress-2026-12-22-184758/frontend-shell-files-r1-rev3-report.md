## 范围

- scope：frontend-shell-files
- phase：r1
- rev：3
- 审查文件（25 个）：`adlo/frontend/src/app/features/about/{AboutSettings.test.tsx,thirdPartyNotices.ts}`、`adlo/frontend/src/app/features/center/{CenterTerminalView.tsx,useTerminalView.ts,__tests__/CenterTerminalView.test.tsx}`、`adlo/frontend/src/app/hooks/useAppActions.ts`、`adlo/frontend/src/app/i18n/{en-US,zh-CN}/{about,terminal}.ts`、`adlo/frontend/src/app/regions/right-panel/hooks/{useFilesPanelProps.ts,useFilesPanelProps.wiring.test.ts}`、`adlo/frontend/src/app/stores/{StoreState.ts,actions/editorActions.ts,actions/__tests__/editorSaveActions.test.ts,persisted/registry.ts,persisted/__tests__/terminalComposite.test.ts,slices/terminalSlice.ts,slices/terminalSliceTypes.ts,slices/__tests__/terminalSlice.test.ts}`、`adlo/frontend/src/app/utils/{appPerfMetrics.ts,__tests__/appPerfMetrics.test.ts}`、`adlo/frontend/src/styles/regions/rightpanel/terminal-panel.css`、`adlo/frontend/src/styles/terminal-panel-layout.test.ts`、`adlo/scripts/check-comment-claims.mjs`。
- 本轮与 rev2 逐字节比对，仅 3 个文件有变化：`CenterTerminalView.tsx`、`appPerfMetrics.ts`、`appPerfMetrics.test.ts`；其余 22 个文件（含 tree follow 的 `editorActions.ts`/`useFilesPanelProps.ts` 与回归测试、滚动条 CSS 与 `terminal-panel-layout.test.ts`、四份 i18n 文件）快照与 rev2 完全一致，无回归。
- 只读依据：`.review-diffs/*-r1-rev3.diff` 快照、`manifest-r1-rev3.md`、`claims-r1-rev3.md`、`tests-ack-r1-rev3.md`、上轮报告与当前工作区源码；需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-22-184758.md`；规约：`AGENTS.md`、`adlo/AGENTS.md`、`review-brief.md`、`.agents/rules/` 相关规范。
- 未运行测试套件/dev server，未占用端口，未写源码树；测试有效性采用删除性推演。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上轮 F1（`appPerfMetrics.ts:431` help 文案仍称 `terminalRate` 含 focus/IME 速率）：**已关闭**。`appPerfMetrics.ts:431-432` 改为 `terminalRate.* includes frame/byte/flush rates + input/resize/renderer-resize/composing-skip deltas` 与 `terminals.* includes cumulative frame/byte/flush/input/focus/IME/resize/renderer/diagnostic counters`。核对 `TerminalRateSample`（32-46 行）与 `snapshotPerf` 构造（244-270 行）：速率字段为 `frame/byte/flush`（含 framesPerSec/bytesPerSec/flushesPerSec），增量为 `inputKeyDelta/inputTextCharsDelta/inputPasteDelta`（input）、`resizeDelta`、`rendererResizeDelta`、`composingSkipDelta`，与第一句逐项吻合；`TerminalPerfTotals`（`terminalPerfCounters.ts:73-98`）含 frame/byte/flush、input、`focusGainCount/focusLostCount`、composition*（IME）、`resizeRequestCount/rendererResizeCount/rendererFallbackCount`、`protocolErrorCount/wsErrorCount/wsReconnectCount/errorFrameCount`（diagnostic）累计计数，与第二句逐项吻合。无绝对断言措辞。
- 上轮 F2（`CenterTerminalView.tsx:35`「内容区渲染单个实时 `TerminalView`」与多窗格实现不符）：**已关闭**。第 35 行改为「内容区按窗格渲染实时 `TerminalView` 网格。」；实际 `CenterTerminalSession` 经 `TerminalPaneGrid` 对 `tab.panes` 逐窗格渲染 `TerminalPaneView`（303-323 行），每个 `TerminalPaneView` 渲染一个 `TerminalView`（`TerminalPaneView.tsx:47-53`），表述与实现一致。同文件 152/198 行的「更多操作」旧菜单名已在 rev2 同步，本轮快照未回归。
- 其余 rev2 已关闭项（tree follow 执行/回放可见性与 25k 阈值、CSS 守卫与滚动条 hover/drag、第三方便笺/错误文案、hook 接线与 pty-ws 诊断测试）：对应快照与 rev2 逐字节一致，仍关闭。
- 本轮附带核对 `appPerfMetrics.test.ts` 删除 `terminals.pool.size` 断言：`terminalPerfCounters.ts:392-407` 的 `snapshotTerminalPerf()` 已只返回 `totals/sessions`，`TerminalPerfTotals` 无 pool 字段，全前端检索 `terminals.pool` / `pool.size` 零残留，删除断言是随字段移除的清债而非削弱有效覆盖；同用例第 55-80 行新增 `inputKeyDelta/inputTextCharsDelta/resizeDelta/rendererResizeDelta/composingSkipDelta` 断言，删掉 `snapshotPerf` 中对应增量计算即变红，与 rev3 `tests-ack` 的 pty-ws 诊断用例形成互补（删掉 `installGlobalPerfApi` 的 `setPtyWsDiagnosticsHook` 注册则 152-182 行四项计数恒 0 变红）。

## 新增发现

- 无。

## 记录不修

- `terminalComposite.test.ts:65,77` 用例标题仍未提及本轮新增的 `terminalAccessibilityLayer` 断言；断言有效，属可选措辞整理（沿用 rev1/rev2 记录）。
- `review-snapshot.mjs` 的 claims 确认清单仍列出 vendored `libghostty-vt` 头文件的英文绝对化注释（已由主代理 ack），`check-comment-claims.mjs` 的 `isVendoredResourcePath` 只豁免日常门禁；两者口径统一属工具链优化。
- `docs/**`、`GLOSSARY.md`、ADR/CONTEXT 与治理文档的事实漂移留给 P5 统一同步（含进度文件已登记的 perf 文档已删除字段说明）。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
