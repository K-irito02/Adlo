# overlay-about — R2 rev4 定向复核报告

## 范围

- 工作树：`e:\AI-DIGITAL-LIFE\SourceWorkspace-worktrees\slot-2`
- 快照：rev4（base `09ebec6f`）
- 归属文件（owner）：`adlo/frontend/src/shared/overlayManager.ts`、`adlo/frontend/src/shared/__tests__/overlayManager.test.ts`
- 本轮唯一核对点：上一轮 R2 的 2 条 low（statusbar 选择器无生产者、`getSelector()` 仅测试使用）是否应按「预存、超出本次范围」关闭。
- 未运行测试/门禁、未运行 git 命令、未启动任何服务（无占用端口）。

## 上轮问题关闭情况

- R1 已零问题（rev3 报告结论为零）。
- R2 rev3 的 2 条 low（F1 statusbar 选择器、F2 `getSelector`）→ 本轮确认**按「记录不修（预存、超出本次范围）」关闭**，理由成立：
  - rev4 与 base 的 diff 中，`overlayManager.ts` 只有两处 `+` 行：新增 `.adl-about-dialog-overlay`（:8）与改写 `isVisibleOverlay` 注释（:48-50）。`.adl-statusbar__menu` / `.adl-statusbar__model-menu` 在 diff 里是**上下文行**（无 `+`/`-`），即本次改动前已存在。
  - `getSelector()` 方法整体不在 rev4 diff 中（`overlayManager.ts` diff 仅覆盖 :5-6 与 :44-52 两个 hunk），同样是基线上已有的方法；测试文件 diff 也只新增 about 相关断言与 17→18 计数，未触碰 `getSelector` 用例。
  - 两者均不改变本次新增选择器的行为或事实：statusbar 条目匹配不到元素只会恒不命中，不影响 `.adl-about-dialog-overlay` 的遮挡判定；`getSelector()` 无生产调用方，也不影响运行时。
  - 删除它们属无关清理，且会连带改动清单计数（18→16）与测试断言，超出「只修本次变更引入的问题」的范围；符合 review-brief「更早的 pre-existing low 放记录不修」的收敛约定。

## 新增发现

无（按要求未新开其它 finding）。

## 记录不修

- **`.adl-statusbar__menu` / `.adl-statusbar__model-menu` 无生产者（预存）**：`overlayManager.ts:16-17` 为基线已有条目；当前 `src/app` 无任何组件产出这两个类（全 `src` 仅命中本清单、测试、`CreateWorkspaceModal.tsx:60` 的不同类名 `.adl-statusbar__menu-section`，以及 CSS）。本轮不删，另开清理事项处理（同源死 CSS 一并清理）。
- **`getSelector()` 仅测试使用（预存）**：`overlayManager.ts:127` 为基线已有方法，唯一调用点是对应测试；其断言为恒真自证。本轮不删，另开清理事项处理。
- 不修理由（按 review-brief §7 记录）：均为本次 diff 之外的预存代码；不改变行为或事实；删除会牵连清单计数与测试断言，属无关改造。若后续清理事项处理，建议同批删除两处 statusbar 条目（计数 18→16）与 `getSelector()` 及其用例。

## 结论

- 需修复项：0
- 本轮零问题：R2 rev3 两条 low 的「预存、超出本次范围」判断成立，已按记录不修关闭；rev4 未新增 finding。
