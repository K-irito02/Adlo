## 范围

- scope：changes-panel
- phase：r2
- rev：1
- 审查文件（4）：
  - `adlo/frontend/src/app/stores/slices/terminalSlice.ts`
  - `adlo/frontend/src/app/stores/persisted/registry.ts`
  - `adlo/frontend/src/app/stores/slices/__tests__/terminalSlice.test.ts`
  - `adlo/frontend/src/app/stores/persisted/__tests__/terminalComposite.test.ts`
- 只读上下文：`adlo/frontend/src/app/features/center/CenterTerminalView.tsx`、`adlo/frontend/src/app/stores/persisted/terminalComposite.ts`、`persisted/hydrate.ts`、`persisted/pruneWiring.ts`、`slices/terminalSliceTypes.ts`、`features/terminal/useTerminalMenus.ts`、`features/workspace-terminal/useTerminalMenu.ts`、R1 rev1 / rev2 报告（对照）、`tests-ack-r2-rev1.md`、进度文件 `docs/root-cause-to-close/2026-12/progress-2026-12-26-081456.md`（事项 4）。
- 验证方式：静态审查 + 删除性推演（未跑测试套件/门禁；未启动任何进程或端口）。
- R2 清理核对：
  - 死代码 / 只写不读字段 / 无用导出：本轮新增的 `centerTerminalProfile`、`centerTerminalWorkspaceId` 与两个 setter 均有生产消费点（`CenterTerminalView.tsx:57-60` 读写、setter 绑定到 `handleProfileChange` / `handleChange` / `handleCreate` 复位与工作区下拉 `onChange`）；registry 两个新键由 `hydrateAll` 的通用登记表循环水合，无仅写不读字段；无新增或遗留的无用导出、`console.*` / 诊断日志、TODO/FIXME。
  - 冗余守卫：`clearWslProfileReferences` 的 `centerTerminalProfile` 分支是 WSL 引用复位的必要一环（un-inject / reset / remove 共用），非重复防御；`setCenterTerminalProfile` / `setCenterTerminalWorkspaceId` 与同段 `setShellSelectorProfile` 等 setter 同构，无多余分支。
  - 持久化键 / 水合清理链：`adl:terminal.centerProfile`（`readTerminalProfile`，fallback `'powershell'`）与 `adl:terminal.centerWorkspaceId`（`readString`，fallback `''`）为 `scope: 'global'`，与 `terminalWorkspaceId` / `shellSelectorProfile` 同约定；`centerTerminalWorkspaceId` 的陈旧工作区 id 由消费端 `effectiveWorkspaceId` 派生回退、不写回，与需求决策一致，无需 prune；水合链无旧键兼容层 / 迁移分支（未发布阶段约束）。
  - 注释与实现：`terminalSlice.ts:77`（默认 / 工作区 / 右侧面板选择器 / 中心新建选择器）、`:190-195`（独立于 `shellSelectorProfile`、`'' = 默认终端目录`）与实现及 i18n `terminalIndependent`（`默认终端目录` / `Default Terminal Directory`）一致；`registry.ts` 两键的类型/fallback 与 slice 初值一致。
  - 测试标题与断言：`terminalSlice.test.ts:293-307` 与 `terminalComposite.test.ts:193-208` 的标题承诺（独立键写盘、合法水合 + 非法/损坏回退、与 `shellSelectorProfile` 解耦）均被会失败的断言覆盖；R1 rev1 F1 补的落盘断言仍在 `terminalSlice.test.ts:461-463`。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R1 rev1 F1（low，`clearWslProfileReferences` 新增落盘行 `persist('adl:terminal.centerProfile', 'powershell')` 缺少测试保护）：**已关闭**。`terminalSlice.test.ts:446` 先写入 `wsl:Ubuntu 24.04`，`:461-463` 在 `flushCrossSliceWrites()` 后断言 `adl:terminal.centerProfile === JSON.stringify('powershell')`；删除 `terminalSlice.ts:98` 的 `persist` 行后该断言变红。R1 rev2 已确认关闭。
- R1 rev2：零问题；本轮复核四个归属文件，未见回归或遗留需修复项。

## 新增发现

- 无。R2 清理项（死代码、只写不读字段、无用导出、冗余守卫、诊断日志、字段/回调可达性、测试标题与断言一致、注释与实现一致、持久化键与水合清理链、无未发布阶段兼容层）逐项核对后未发现需修复项。

## 记录不修

- `terminalSlice.test.ts:561` 既有用例标题 `removeInjectedWslProfile deletes the row and resets global/workspace/shell references` 未列出本轮新增的中心选择器引用：标题所列三类复位均有会失败的断言，无失实承诺，仅措辞可补充（R1 rev2 已记录为可选措辞完善）。
- `terminalSlice.ts:196,208` 与 `terminalSliceTypes.ts:50,95` 既有「三处入口」枚举计数注释：本轮未改动，且与当前三处消费点（`useTerminalMenu` / `useTerminalMenus` / `CenterTerminalView`）一致；按枚举清单不复述的偏好属可选风格项，本轮不改。
- `registry.ts:1122-1128` 的 `adl:terminal.centerWorkspaceId` 条目未像 `adl:workspace.activeWorkspace` 等同区条目那样在登记表处重复「陈旧 id 由消费端派生回退、不 prune」说明：行为已在 `terminalSlice.ts:193-195` 与 `CenterTerminalView.tsx:117-122` 写明，仅登记表注释可选补充。
- `terminalSlice.ts` 与测试中直接书写 `adl:terminal.centerProfile` / `adl:terminal.centerWorkspaceId` 字面量：与同文件既有 `adl:terminal.*` setter / 测试写法一致，可选集中化，不作需修复项。
- 进度文件及 ADR / GLOSSARY / 文档同步类事实与措辞留 P5 统一处理。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
