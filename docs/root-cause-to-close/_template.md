# 进度 — YYYY-MM-DD HH:mm:ss

> 用法：复制本文件到 `docs/root-cause-to-close/YYYY-MM/progress-YYYY-MM-DD-HHmmss.md`（`architecture-deepening` 用 `docs/architecture/deepening/_template.md` 与独立目录，不共用本模板）。
> 数字只从命令输出复制；手算 / 记忆都不算来源。每轮结论原地替换旧文案，只保留一份当前状态。
> 状态值：`待处理 → 进行中 → 待用户确认 → 已完成`；`已完成` 只在用户确认已解决后标记。
> 每轮 grilling 的已定决策写进对应事项的「决策」行（含理由）。
> 索引表 `README.md` 由 `pnpm --dir adlo run docs:index` 生成，不要手改；本文件的摘要从下面这行取。

> 摘要：<一句话，写进月份索引表；合并冲突时重跑 docs:index 即可恢复>

- P3→P4 用户批准：<是（YYYY-MM-DD）| 不需要（用户已明确授权直接收尾）>

## [ ] 事项 1：<简述>

- 状态：待处理 | 类型：解决 / 优化 / 修正 / 需求 / 重大改动 | 流程：<本技能 P0–P6 | Matt 流程 → 本技能 P3–P6>
- 决策（grilling 已定）：
- 规格 / 工单（Matt 流程）：
- 根因：
- 修复 / 实现：
- 测试接缝（抓什么 / 漏什么 / 期望值真源）：
- 验证：
  - 触发方式：A（自动化）/ B（用户当手）
  - 命令：
  - 输出汇总行（原样粘贴，勿改写）：
  - 时间：
- 失败迭代：0

## [ ] 事项 2：<简述>

- 状态：待处理 | 类型：解决 / 优化 / 修正 / 需求 / 重大改动 | 流程：<本技能 P0–P6 | Matt 流程 → 本技能 P3–P6>
- 决策（grilling 已定）：
- 规格 / 工单（Matt 流程）：
- 根因：
- 修复 / 实现：
- 测试接缝（抓什么 / 漏什么 / 期望值真源）：
- 验证：
  - 触发方式：A（自动化）/ B（用户当手）
  - 命令：
  - 输出汇总行（原样粘贴，勿改写）：
  - 时间：
- 失败迭代：0

## P4 审查

> 各事项不重复粘贴 R1/R2 报告；所有 scope 的轮次、需修复项与记录不修统一记录在本节，P6 归档到 `reviews/<progress-stem>/`。
> scopes 起步：按目录级 glob 从 rev1 起归属，按当前改动目录圈 scope（不要逐文件枚举）；快照报未归属时按脚本 suggested snippet 补进现有 scope 再重跑。
> P4/P5 顺序：`check-review-gate --phase exit` 成功前不要启动 P5 文档同步或改任何文档/README；每 2 个 review rev 或阶段切换先运行 `review:handoff --write` 落盘 handoff。

- 当前门禁状态：`<none | running | succeeded | failed>`；等待命令：`<wait:logged 命令 | —>`
- rev 快照：`.review-diffs/manifest-<phase>-rev<N>.md`（files / commits / base；R1 / R2 各自一套 rev）
- R1：`<scope>` rev<N>（需修复 N）→ 修复 → 复审 rev<N+1> …；全部 scope 零问题
- R2：`<scope>` rev<N>（需修复 N）→ 修复 → 复审 rev<N+1> …；全部 scope 零问题
- `check-review-gate --phase exit`：OK / 阻塞原因（成功后先记进度，再启动 P5）
- 最终门禁：`check:fast` / `check:repo` / `test:scripts` ＋ Rust fmt/clippy/lib（必要时 `e2e:rune`）

## P5 文档同步（10 类表态）

| 类别 | 表态 | 落点 |
| --- | --- | --- |
| 规则 | 需要 / 无需 | |
| 技能 | 需要 / 无需 | |
| 治理 | 需要 / 无需 | |
| 领域模型 | 需要 / 无需 | |
| 根文档 | 需要 / 无需 | |
| 架构 / 开发 / 分析 | 需要 / 无需 | |
| 设计 / 运维 | 需要 / 无需 | |
| 沉淀 | 需要 / 无需 | |
| 工程基线 | 需要 / 无需 | |
| 本技能归档 | 需要 / 无需 | |

## P5 待办台账（P4 发现、留待 P5）

| 来源 | 文件:行 | 修法 | 状态   |
| ---- | ------- | ---- | ------ |
| F1   |         |      | 待处理 |

## P6 清理与提交

> P6 归档前先把上方事项标题改为 `[x]`、状态改为 `已完成` 并填完剩余字段，否则 `check-review-gate --phase p6` 会因未填占位阻断。

- 审查报告归档：`node adlo/scripts/archive-review-reports.mjs --progress <progress.md>`；`check-review-gate --phase p6` OK
- 快照 / 临时日志 / 探针产物：已清理项与保留项
- 提交：`<subject>`（本地未推送；最终 hash 只在会话总结中报告）
