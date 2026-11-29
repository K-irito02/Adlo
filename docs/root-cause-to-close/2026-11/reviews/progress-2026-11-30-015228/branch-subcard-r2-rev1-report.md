## 范围

- scope：branch-subcard
- phase：r2（清理轮：死代码 / 冗余守卫 / 根因修后多余防御 / 诊断日志）
- rev：1
- owner 文件：
  - `adlo/frontend/src/app/regions/right-panel/panels/BranchSubCard.tsx`
  - `adlo/frontend/src/app/regions/right-panel/panels/__tests__/BranchSubCard.nativeTooltip.test.tsx`
- 需求真源：进度文件事项 2（切换分支弹窗所有 Tooltip 改原生 `title`，用户已确认解决）。
- 证据：只读 `manifest-rev1.md` 及两个 `*-rev1.diff`；未看增量 / 旧快照，未跑 `git diff/log/show`；未跑测试套件、未改源码 / 配置、未启动 server / 浏览器。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R1 rev1 结论「需修复项：0」（报告 `branch-subcard-r1-rev1-report.md`），无 finding 可关闭。
- R2 仍完整派发一次，未自判跳过。

## 新增发现

- 无。

## 清理项核对（R2 专项）

- **死代码**：`TooltipSimple` import 已删（diff hunk 第 9 行）；当前源码 grep `TooltipSimple|tooltip-trigger` 零命中，仅余 `divergeHint`（:217,389-410）与 `nativeTooltip`（:459），无遗留 import / 包裹 / `content=` / `placement=` 属性。测试文件无未使用 mock（`formatT` / `errorToasts` / `ensureBranchWorktree` / `fetchGitBranches` 均由组件消费），无死代码。
- **冗余守卫 / 多余包裹**：5 处 `TooltipSimple` 包裹拆为内层 span 直接挂 `title`，span 本身承载 `className` / `role="img"` / `aria-label` 与图标子节点，未新增额外包裹层；`ahead` / `behind` / `diverged`(`divergeStatus==='x'`)、`hasStash || (current && dirty)`、`worktreePath`、`local` 等条件均沿用原状，未新增冗余分支。`title` 落在子 span、父 button 仍有 `title={branch.name}`，二者各司其职（图标悬停 vs 行悬停），无冲突。
- **根因修后多余防御**：`String(branch.stashCount ?? 1)` 与 `divergeHint(branch)` 双次调用在修复前即以 `content` + `aria-label` 双份存在，属既有形态，本次未新增防御；`nativeTooltip` 走 `CopyButton` 已有分支，无新兜底逻辑。
- **诊断日志**：两个 diff 无 `console.*` / `[DBG-]` / warn / error 日志，无可删 / 可降级项。
- **注释一致性**：测试注释「弹窗经 createPortal 挂到 document.body，不能从 render 的 container 查询」经源码核对准确（`BranchSubCard.tsx:2` import、`287` `createPortal(`、`582` `document.body`），无注释漂移。
- **a11y 属性**：`role="img"` / `aria-label` 按派发约束不审；`title` 与 `aria-label` 同值分别服务原生 tooltip 与可访问名，非重复。
- **强制项**：无绝对断言新增注释、无异步写回 / 缓存 / 一次性守卫、无 IPC / serde 字段、无 Rust 改动、无兼容层；标题文案走 i18n key，共享 React 代码双端同源。

## 记录不修（不进主表）

- `adl-icon-pending-commit` 的 `aria-label` 与 `title` 为两段完全相同的三元表达式（stash 计数替换 / pending 文案）。该双份在修复前即存在（`content` + `aria-label`），本次未新增；可提取为局部 const，属可选优化 / 风格，不列为 R2 需修复。
- rev1 原始 diff 中 `title` 块相对 `aria-label` 多缩进 2 空格，仅格式问题；当前工作区源码（:427-434）已对齐，无功能影响，属风格，不进主表。
- 进度文件事项 2 状态仍为「待处理」（文档事实），属 P5 同步范围，非 R2 需修复项。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
