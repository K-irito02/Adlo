## 范围

- scope：changes-panel
- phase：r1
- rev：2
- 审查文件（4）：
  - `adlo/frontend/src/app/stores/slices/terminalSlice.ts`
  - `adlo/frontend/src/app/stores/persisted/registry.ts`
  - `adlo/frontend/src/app/stores/slices/__tests__/terminalSlice.test.ts`
  - `adlo/frontend/src/app/stores/persisted/__tests__/terminalComposite.test.ts`
- 只读上下文：`persisted/hydrate.ts`、`persisted/entry.ts`、`persisted/persist.ts`、`storageHelpers.ts`、`persisted/parsers.ts`、`slices/terminalSliceTypes.ts`、`CenterTerminalView.tsx`、`tests-ack-r1-rev2.md`、rev1 快照与 rev1 报告（仅比对增量）。
- 验证方式：静态审查 + 删除性推演（未跑测试套件；未启动任何进程/端口）。
- rev1→rev2 增量：仅 `terminalSlice.test.ts` 在 un-inject 用例的 `flushCrossSliceWrites()` 后新增 `adl:terminal.centerProfile` 落盘断言（3 行）；其余 3 个归属文件与 rev1 逐字节相同。
- Spec 结论：未偏离需求真源（进度文件事项 4）——中心选择器 profile/workspaceId 使用独立键 `adl:terminal.centerProfile` / `adl:terminal.centerWorkspaceId`，与右侧 `shellSelectorProfile` 解耦；registry 登记 fallback `'powershell'` / `''` 与 slice 初值及 `'' = 默认终端目录` 语义一致；WSL 复位仍覆盖中心 profile（un-inject / reset / remove 三条路径），无范围蔓延。
- Standards 结论：新增测试标题与断言一致；`clearWslProfileReferences` 注释（默认 / 工作区 / 右侧面板选择器 / 中心新建选择器）与实现一致；新增字段/setter/键均有生产消费点（`CenterTerminalView.tsx` 读写、registry 水合、persist 写盘），无冗余防御或死代码。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，`clearWslProfileReferences` 的 `persist('adl:terminal.centerProfile', 'powershell')` 落盘行缺少测试保护）：**已关闭**。
  - 证据：`terminalSlice.test.ts:446` 先 `setCenterTerminalProfile('wsl:Ubuntu 24.04')`（经 `persist` 调度写盘 `"wsl:Ubuntu 24.04"`），随后 un-inject 触发 `clearWslProfileReferences`；`terminalSlice.test.ts:461-463` 在 `flushCrossSliceWrites()`（`storageHelpers.ts:145-149` 同步落盘 pending 写入）后断言 `localStorage.getItem('adl:terminal.centerProfile') === JSON.stringify('powershell')`。
  - 删除性推演：仅删除 `terminalSlice.ts:98` 的 `persist('adl:terminal.centerProfile', 'powershell');` 后，center 键在本次 flush 中保留 `setCenterTerminalProfile` 调度的 `"wsl:Ubuntu 24.04"`，该断言变红；删除整个 `if (shouldReset(state.centerTerminalProfile))` 块则 `terminalSlice.test.ts:451` 的 store 断言变红。落盘行为与 store 复位均已被锁定。
  - 其余两条 WSL 复位用例（`terminalSlice.test.ts:546,553` / `570,576`）仍有 store 字段断言，且共享同一 `clearWslProfileReferences` 实现；无需重复断言同一落盘行。

## 新增发现

- 无（rev2 增量仅补齐 F1 的落盘断言，未引入回归；三个未变的归属文件复核对 Spec/Standards 仍无新增需修复项）。

## 记录不修

- `terminalSlice.test.ts:561` 既有用例标题 `removeInjectedWslProfile deletes the row and resets global/workspace/shell references` 未列出本次新增的中心选择器引用，但标题所列三类复位均有会失败的断言、无失实承诺；属可选措辞完善（非事实错误、不影响行为），不进入需修复项。
- `terminalSliceTypes.ts:50-51` 的「三处终端入口」枚举注释为既有代码，本轮未改动，沿用 rev1 记录不修；文档 / 进度同步留 P5。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
