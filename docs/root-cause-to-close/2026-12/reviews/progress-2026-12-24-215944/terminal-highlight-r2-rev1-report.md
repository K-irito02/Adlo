## 范围

- scope：terminal-highlight
- phase：r2
- rev：1
- 审查文件（7 个，owner 归属 terminal-highlight）：
  - `adlo/frontend/src/app/components/terminal/TerminalPaneGrid.tsx`
  - `adlo/frontend/src/app/components/terminal/__tests__/TerminalPaneGrid.test.tsx`
  - `adlo/frontend/src/app/features/terminal/__tests__/TerminalPanel.test.tsx`
  - `adlo/frontend/src/app/stores/persisted/__tests__/terminalComposite.test.ts`
  - `adlo/frontend/src/app/stores/persisted/registry.ts`
  - `adlo/frontend/src/app/stores/slices/__tests__/terminalSlice.test.ts`
  - `adlo/frontend/src/app/stores/slices/terminalSlice.ts`
- 对照需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-24-215944.md` 事项 3（活动窗口高亮默认关；三处默认值同步；保留手动开启与持久化；显式持久化 true 仍恢复开启）。
- 只读静态审查 + 删除性推演；未运行测试套件（回退证据引用 `tests-ack-r2-rev1.md` 的 review:red-proof 记录）。
- 文档 `docs/operations/ui-manual/rightpanel/tools/terminal.md` 与进度文档属 P5，不列为 finding。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（R1 rev3 已零问题，结论未变）。

## 新增发现

- 无。

### 专项核对记录（非 finding）

- 死代码/多余导出：`registry.ts` 去掉 `isCenterTabState` 的 `export`、`TerminalPaneGrid.tsx` 去掉 `TerminalPaneGridProps` 的 `export` 后，全仓检索两符号仅本文件内部使用（`registry.ts:230/1355`、`TerminalPaneGrid.tsx:27/97`），无外部消费者或测试导入，无残留导出。
- 默认值三处一致且注释逐句相符：`terminalSlice.ts:154` 初始值 `false` 对应 `:93` 注释「默认关」；`registry.ts:1157` fallback `false`；`TerminalPaneGrid.tsx:91` prop 默认 `false` 对应 `:39` 注释「默认为关」。相邻 `showBorders` 注释（`TerminalPaneGrid.tsx:36`）、CSS 门控说明（`terminal-panel.css:191-192`）、i18n 文案 `活动窗口高亮` 均无旧默认开残留。
- 接线可达性：`showActiveHighlight` 由 `TerminalPanel.tsx:415` 与 `CenterTerminalView.tsx:298` 从 store 透传，生产入口存在；`setTerminalShowActiveHighlight` 经 `useTerminalMenus.ts:101-103` 菜单 `checked`/`action` 消费，`terminalSlice.ts:443-445` 经 `persistField` 写盘，无悬空 handler/state/effect。
- 测试有效性/重复性：
  - `TerminalPaneGrid.test.tsx:287-305` 合并后的用例覆盖三段：省略 prop 走默认 `false` 无高亮框（回退默认值为 `true` 会红，`tests-ack-r2-rev1.md` 已记录实跑 RED）、显式 `true` 时活动窗格 `is-active` 且有框、非活动窗格无框；标题承诺逐项有断言，无冗余守卫。
  - `TerminalPanel.test.tsx:248-265` 标题「默认关 / 菜单开关切换 store / 增删覆盖层高亮框」三段均有断言（store 默认 `false`、菜单 `aria-checked=false` 且无框、点击后 store `true` 且框出现、再点后 store/aria/框回退）；`beforeEach` 不触碰该字段，首次断言直接锁定 store 初始值（改回 `true` 会红）。
  - `terminalComposite.test.ts:65-82` 三个分支互不重叠：脏值（`1`）落 fallback `false`、缺键 fallback `false`、显式持久化 `true` 经 `readFlag` 水合为 `true`；`beforeEach` 已 `localStorage.clear()` + `resetHydrationForTest()`，两次 `hydrateAll()` 重新读盘，无空断言。
  - `terminalSlice.test.ts:250-267` 初始 `false` → 切换 `true` 落盘 `"true"` → 切换 `false` 落盘 `"false"`，标题三段与断言一致；顺带去掉该用例内旧的 `as unknown as TerminalSlice` 强制转换，未弱化覆盖范围。
- 异步/容器生命周期/分层/双端/颜色判断项：本 scope 仅改默认布尔值、注释与测试，无新增 `await`、按 key 分桶容器、IPC、系统能力调用或 `--accent` 颜色；无越权跨目录改动。

## 记录不修

- 可选：`TerminalPaneGrid.tsx` 的两个生产调用方（`TerminalPanel.tsx:415`、`CenterTerminalView.tsx:298`）均显式透传 `showActiveHighlight`，组件默认参数 `= false` 在运行时仅在测试省略该 prop 时生效；但需求真源明确要求三处默认值同步，保留该默认值与注释，不构成冗余守卫或死代码。
- 可选：`TerminalPaneGrid.test.tsx:248` 的 `FreeGridHarness` 仍显式传 `showActiveHighlight`（其测试目标是 free 模式拖拽几何置顶，与本开关无关）；该行不在本轮 diff 内，保留不修。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0。
