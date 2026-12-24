## 范围

- scope：terminal-highlight
- phase：r1
- rev：3
- 审查文件（7 个，owner 归属 terminal-highlight）：
  - `adlo/frontend/src/app/components/terminal/TerminalPaneGrid.tsx`
  - `adlo/frontend/src/app/components/terminal/__tests__/TerminalPaneGrid.test.tsx`
  - `adlo/frontend/src/app/features/terminal/__tests__/TerminalPanel.test.tsx`
  - `adlo/frontend/src/app/stores/persisted/__tests__/terminalComposite.test.ts`
  - `adlo/frontend/src/app/stores/persisted/registry.ts`
  - `adlo/frontend/src/app/stores/slices/__tests__/terminalSlice.test.ts`
  - `adlo/frontend/src/app/stores/slices/terminalSlice.ts`
- 对照需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-24-215944.md` 事项 3（活动窗口高亮默认关，保留手动开启与持久化；显式持久化 true 仍恢复开启）。
- 只读静态审查 + 回退推演；未运行测试套件（回退证据引用 `tests-ack-r1-rev3.md` 中的 review:red-proof 记录）。
- 文档 `docs/operations/ui-manual/...` 与进度文档属 P5，不列为 finding。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（rev2，low，`terminalComposite.test.ts` 缺少「显式持久化 true 仍水合为开启」覆盖）：已关闭。`terminalComposite.test.ts:75-82` 新增用例 `falls back active highlight off when missing while replaying an explicit persisted true`：`beforeEach` 清空 localStorage 并 `resetHydrationForTest()` 后，先调 `hydrateAll().patch` 断言 `terminalShowActiveHighlight === false`（缺键走 fallback=false），再 `resetHydrationForTest()` + `localStorage.setItem('adl:terminal.showActiveHighlight', JSON.stringify(true))` + 再次 `hydrateAll().patch` 断言 `=== true`（显式持久化 true 经 `readFlag` 水合恢复）。标题「missing → off」与「explicit persisted true → 恢复 true」两段承诺均有对应断言。回退推演：把 `registry.ts:1157` fallback 改回 `true` → 第一条断言变红（`tests-ack-r1-rev3.md` 已记录 `review:red-proof` 实跑 PASS，exit=1，missing 分支失败）；把 `registry.ts:1159` 的 `read: readFlag` 改成恒返回 `false` → 第二条断言变红。两条分支都被锁定，且 `resetHydrationForTest()` 正确清掉 `hydrate.ts` 的模块级 `cached`，第二次 `hydrateAll()` 会重新读取 localStorage。

## 新增发现

- 无。

### 专项核对记录（非 finding）

- 三处默认值一致：`terminalSlice.ts:154` 初始值 `false`、`registry.ts:1157` fallback `false`、`TerminalPaneGrid.tsx:91` prop 默认值 `false`；`TerminalPanel.tsx:415` 与 `CenterTerminalView.tsx:298` 均直接透传 store 值，无第四处硬编码默认。
- 注释与 i18n 一致：`terminalSlice.ts:93` 与 `TerminalPaneGrid.tsx:39` 注释均写明默认关；`TerminalPaneGrid.tsx:36` 边界线默认开注释未受影响；`terminal-panel.css:191-192` 无遗留默认值断言；i18n 文案 `活动窗口高亮` 无默认态描述漂移。
- 手动开关链路：`useTerminalMenus.ts:98-104` 菜单项 `checked` 取 store 值、`action` 调 `setTerminalShowActiveHighlight(!...)`，`terminalSlice.ts:443-445` 经 `persistField` 写盘；`TerminalPanel.test.tsx:248-265` 断言默认 store=false、菜单 `aria-checked=false`、初始无 `.adl-terminal-active-frame`，点击后 store=true 且高亮框出现，再点击后 store=false、`aria-checked=false`、高亮框消失，标题「默认关 / 切换 store / 增删覆盖层高亮框」逐项有对应断言。
- `TerminalPaneGrid.test.tsx:56-57` 改为 `showActiveHighlight={overrides.showActiveHighlight}`：未传时实参为 `undefined`，走组件默认参数 `false`，因此 `:288-289` 的默认关断言真实覆盖组件默认值；显式 `true` 分支（`:291-304`）验证高亮框出现且非活动窗格无框。回退默认值为 `true` 会使默认关断言变红（`review:red-proof` 已记录）。
- `terminalSlice.test.ts:250-267`：默认 false → 切换 true 并落盘 `"true"` → 切换 false 并落盘 `"false"`，标题三段与断言一致；回退初始值会红。
- rev3 快照内 `registry.ts` 去掉 `isCenterTabState` 的 `export`、`TerminalPaneGrid.tsx` 去掉 `TerminalPaneGridProps` 的 `export`，全仓检索二者仅本文件内部使用，无外部消费者/测试导入，无死导出破坏。
- 跨文件/越权修改检查：`docs/**` 两处文档改动按简报归 P5，不列入主表。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0。
