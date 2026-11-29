## 范围

- scope：branch-subcard
- phase：r1
- rev：1
- owner 文件：
  - `adlo/frontend/src/app/regions/right-panel/panels/BranchSubCard.tsx`
  - `adlo/frontend/src/app/regions/right-panel/panels/__tests__/BranchSubCard.nativeTooltip.test.tsx`
- 需求真源：进度文件事项 2（切换分支弹窗所有 Tooltip 改为原生 title，用户已确认解决）。
- 证据：只读 `manifest-rev1.md` 及两个 `*-rev1.diff`；未看增量/旧快照，未跑 git diff/log/show。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（rev1 首轮）。

## 新增发现

- 无。

## 判定依据（删除性推演，不跑测试）

- 5 处 `TooltipSimple` 包裹全部拆为内层 `<span>` 的 `title`，值与原 `content` / `aria-label` 一致；`role="img"` + `aria-label` 保留，a11y 未退化。`TooltipSimple` import 已删除，全文件零残留（grep 确认）。
- `CopyButton` 加 `nativeTooltip`：`CopyButton.tsx:124,130-136` 确认该分支直接返回带 `title={content}` 的 `.adl-copy-btn`，不再走 `TooltipSimple`，`aria-label` 仍在。
- 测试有效性：
  - `expect(body.querySelectorAll('.tooltip-trigger')).toHaveLength(0)` 直接保护「无自定义 Tooltip」：任一 `TooltipSimple` 残留即变红（`Tooltip.tsx:183` 确认 `.tooltip-trigger` 由 `TooltipTrigger` 产生；`HintCardTrigger` 与 `SearchInput` 均不产生该类，断言稳定）。红态证据见进度文件原样输出 `got 5`。
  - 四个 `title` 断言分别锁定 ahead（'本地超前 ↑2'，来自 `divergeHint` + tMap/ahead=2）、stash（'自动暂存 ×3'）、worktree（'已检出 worktree'）、复制（'复制分支名'）；回退任一处 `title` 即变红。
  - 弹窗经 `createPortal` 挂 `document.body`，测试从 `document.body` 查询，路径正确。
- 强制项核对：标题文案全部走 i18n key（`t.*`），无硬编码；无绝对断言注释；无异步写回 / 缓存 / 一次性守卫；无 IPC / serde 字段；无 Rust 改动；无兼容层；共享 React 代码，双端同源；设计系统允许自定义 Tooltip 与原生 `title` 二选一，本变更与用户决策一致。

## 记录不修（不进主表）

- 测试只直接断言 ahead 分叉变体与 hasStash 变体的 `title`；behind / diverged / 非 stash（dirty）变体未逐条断言，但三者与已断言变体代码形状相同，且被 `.tooltip-trigger` 数量 0 与对应 span 的 `title` 覆盖路径间接保护，无需追加用例。
- 进度文件事项 2 状态仍为「待处理」（文档事实），属 P5 同步范围，非 R1 需修复项。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
