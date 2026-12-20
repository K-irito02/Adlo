## 范围

- scope：terminal-ui
- phase：r1
- rev：2
- 范围依据：`.review-diffs/manifest-r1-rev2.md` 的 terminal-ui Scope ownership（29 个文件）。与 rev1 快照逐文件比对，rev2 仅 4 个 terminal-ui 文件发生变化：`terminal/TerminalPanel.tsx`、`workspace-terminal/useTerminalTabDnd.ts`、`workspace-terminal/terminalTabDnd.ts`、`workspace-terminal/__tests__/useTerminalTabDnd.test.tsx`；其余 25 个文件与 rev1 逐字节相同，沿用 rev1 审查结论。本轮按复审收敛口径重点核 rev1 F1/F2 关闭情况与这 4 个文件引入的回归。
- Spec 轴核对：F2 要求的独立目录 DOM 映射回归已由公共入口用例覆盖；rev2 的纯规则重构（`resolveMoveTarget`）与常量导入去别名保持原有 insert/into、sortOrder 重编与中心标签保留语义，未引入未要求行为。
- Standards 轴核对：已核对 `review-judgements.md`、注释/文案与实现一致性、测试标题与断言一致性、删除性推演；rev2 新增/改写注释（`useTerminalTabDnd.ts:75`）已与最终实现逐句核对；rev2 顺带清理了 rev1 记录的两处风格偏差（`TerminalPanel.tsx` import 别名与 `terminalTabDnd.ts` `let`/`else`）。
- 只读审查：未修改源码/配置，未运行测试套件；未启动 dev server / 浏览器，无端口占用。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，注释与实现不符）：已关闭。`useTerminalTabDnd.ts:75-78` 注释改为「只渲染面板标签；集合只用于校验命中的拖拽/目标标签仍是当前渲染的面板标签。」，对应实现已由 `Map<string, string>` 改为 `Set<string>`（`visibleTabIds`），全文件仅在 `:101`（目标标签命中校验）与 `:160`（拖拽源校验）两处 `.has(...)` 读取，不再保存无人读取的 workspaceId 值；且生产调用方 `useTerminalPanel.ts:115` 经 `panelTabSelectors.usePanelTerminalTabs()`（`selectors.ts:34` 过滤 `isPanelTab`）传入面板标签，注释与实现一致。
- F2（low，测试未覆盖独立目录 DOM 映射）：已关闭。`useTerminalTabDnd.test.tsx:264-288` 新增公共入口用例「拖入独立终端目录：DOM 映射为空 workspaceId 并归入独立目录」，渲染真实 `MultiWorkspaceTerminal`，从 `[data-workspace-id="__independent__"]` 的文件夹头命中并放下，先断言 `.adl-dnd-into` 指示器，再断言 store `workspaceId === ''`、标签出现在独立目录条目内且 `closest('[data-workspace-id]')` 为独立目录条目。删除性推演：把 `terminalWorkspaceIds.ts:6` 的映射改为直接返回 `domWorkspaceId` 后，拖入独立目录会写入 `'__independent__'`，`toBe('')` 断言变红；标题两项承诺（映射为空、归入独立目录）均有会失败的断言支撑。`tests-ack-r1-rev2.md` 亦登记该用例的删除性推演并标注已实跑。

## 新增发现

- 无。复审检查的 rev2 改动（`TerminalPanel.tsx:30,128,143,152,161,175` 常量去别名、`terminalTabDnd.ts:37-60` 纯规则抽取、`useTerminalTabDnd.ts:75-78` 注释与 Set 命名、`useTerminalTabDnd.test.tsx:53,264-288` 展开独立目录并新增用例）均未引入行为回归、注释漂移或失效断言。`terminalTabDnd.ts` 重构后 `resolveMoveTarget` 的 insert（目标缺失返回 null、按 before/after 取索引、继承目标 workspaceId）与 into（取目标工作区最后索引 +1、无则追加末尾）与 rev1 分支语义等价，`sameLayout` 无变化返回 null 不变；新增用例把 Harness 的 `__independent__` 展开后不影响既有 4 条用例的断言路径。

## 记录不修

- 纯风格（可选，不列主表）：`MultiWorkspaceTerminal.tsx:33` 仍有 `const INDEPENDENT_WORKSPACE_ID = TERMINAL_INDEPENDENT_WORKSPACE_ID;` 的本地短别名（该文件本轮未改动）；不影响行为与事实，属可读性清理。
- 文档/ADR 同步留 P5：本轮未发现需要同步代码的 ADR/术语漂移；manifest 已列 docs 不写 diff，进度与 UI 手册待 P5 统一更新。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
