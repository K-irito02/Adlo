# 双轴审查循环（Phase 4）

> 在通用 `code-review` 双轴审查之上的**本地硬性要求**：审查 → 修复全部可执行项 → 复审，循环直到两轴都不再报可执行缺陷。与 Phase 2 报告规范并行：报告规范管 `.html` 长什么样（见 `scan-and-html.md`），本文件管审查怎样开始、怎样算结束。

## 1. 适用范围与审查范围

- 用户明确要求「双轴审查」「审查到没有问题」「继续审查并修复」时。
- 一轮架构加深（**2 个以上候选，或 10 个以上提交**）落地后的收口审查。
- 只修单个小缺陷时不必启动完整双轴；一旦启动，按本文件退出条件收尾。

### 固定审查范围

1. 指定固定点：默认取分支分叉点（本仓常用 `origin/slot-1`），用户给 SHA / tag 时以用户为准。先 `git rev-parse` 确认非空；diff 为空直接失败，不要带进子代理。
2. 记录可复核的范围：`git diff --shortstat <base>...HEAD`、`git log --oneline <base>..HEAD`。
3. 首轮看**完整分支 diff**；后续复审轮只看上一轮修复提交以来的 delta（`git diff <last-review-sha>...HEAD` + 受影响候选），并在提示词写明「本轮只看这些文件」；最终确认时再回看一次全量（固定点仍取分支分叉点）。
4. 给每个候选一份「候选 → 落地提交 → 关键文件」映射（来自进度文件 / 轮次 README）。**不要**让子代理在几十个提交里自行重建范围；上一轮已经因此漏判过候选。

## 2. 两轴并行、各自独立

两轴必须用**两个全新上下文的子代理并行**执行，互不污染；主代理只汇总，**不合并、不重排**两轴结论。

### 单 scope 整轮审查（一次覆盖全部候选）

单会话一轮、全部候选共用一个固定点时，允许只设一个汇总 scope（如 `{"deepening-round": ["adlo/**", ".husky/**"]}`）。两轴子代理仍各写独立 findings 文件（不入库，如 `.review-diffs/standards-r1-revN-findings.md` 与 `spec-r1-revN-findings.md`）；主代理只把两轴结果合并进同一份 `<scope>-r1-revN-report.md`，每条 finding 保留 `轴：Standards` / `轴：Spec` 标注，`上轮问题关闭情况` 按两轴分列。`check-review-gate` 仍只认这一份 scope 报告；根级钩子/配置变更记得把 `.husky/**` 等加入 scope。

### Standards 轴

- 输入：仓库已经文档化的规范（根 `AGENTS.md`、`adlo/AGENTS.md`、`.agents/rules/**`（含 `dev-rules`、`review-judgements`、`mandatory-testing`、`quality-gates`、`phase-boundary`、`hint-color-usage`、`rust-patterns`、`shell-encoding`）、`CONTRIBUTING.md`、`docs/development/project-engineering-constraints.md`、`docs/design-system/`、`GLOSSARY.md` 等）+ 固定的气味基线（Mysterious Name / Duplicated Code / Feature Envy / Data Clumps / Primitive Obsession / Repeated Switches / Shotgun Surgery / Divergent Change / Speculative Generality / Message Chains / Middle Man / Refused Bequest）。细则基线见 `../root-cause-to-close/references/review-brief.md` §2–§5。
- 必须覆盖：**仓库规约、判断项、气味基线、副作用与安全、预存问题、优化机会、死代码、冗余守卫、多余的防御**。正当错误处理、系统边界校验、生产 `warn`/`error` 日志不算“多余防御”；工具已强制的不重复报。
- 只报**工具拦不住**的问题；已被 lint / typecheck / 测试覆盖的机械问题不算发现。
- 区分「硬性规范违反」与「判断项」；**判断项必须标 `optional`**。

### Spec 轴

- 输入：本轮规格真源（`docs/architecture/reviews/<date>-<slug>/architecture-review.html` 的候选卡 + 同目录 `plan.md` + Matt 流程的 spec / issue / 工单 + 进度文件 + 相关 ADR）。
- 本轮 `README.md` 的状态表只是**待验证声明**，不能当证据。
- 只报：规格缺失 / 部分落地、实现错误、用户可感知的行为缺口、性能 / 资源目标与权衡未兑现或未如实标为假设；不要求规格未写的重构，不报范围蔓延以外的纯风格问题。

## 3. 子代理提示词契约

每次派发至少包含：

1. 固定点、`git diff` 命令、提交数、文件数、增删行数。
2. 候选 → 提交 → 文件映射。
3. 两轴各自的规范来源清单；Spec 轴给出规格路径。
4. 输出约束：**只报值得再提交的可执行缺陷**；可选 / 审美 / 纯风格项标 `optional`，不计入缺陷。
5. 明确收口语：无缺陷时分别回答固定短语 `no actionable defects`（Standards）与 `all <N> candidates meet their cards`（Spec，数量随轮次改）。
6. 每条发现必须给 `file:line`、具体失败方式、一行修法；不许只给「可以更好」。
7. 告知已通过的门禁，避免子代理重复跑全量；只允许为确认具体怀疑而定向复跑。

## 4. 修复与验证

1. **全部可执行缺陷都要修**；判断项若保留，必须在轮次 `README.md` 写明理由，不能沉默跳过。
2. 修复要带**会变红的锁**：删掉修复行或用例必须变红；「空转测试」（fixture 里根本没有目标字符串、断言的实现不在目标文件）不算锁。
3. 不许用削弱门禁的方式过审：放宽检查、全局豁免、删除断言都属于未修复。
4. 每轮修复跑 `pnpm --dir adlo/frontend run check:round`（= `check:review`，静态项 + Rust fmt/clippy，不跑 vitest）加**定向** `pnpm --dir adlo/frontend run test:one -- <file…>`；完整 `check:changed`（含受影响 vitest）只在两轴已零问题、准备最终确认时跑一次。未提交的小改动用 `pnpm --dir adlo/frontend run check:slice`。不要把全量门禁跑成每轮固定动作。
5. 修复与文档分开提交；提交信息按 `type(scope): summary`。

## 5. 复审与退出条件

1. 修复后**重新派发两轴子代理**，而不是自己宣布通过。
2. 复审轮要显式复核上一轮每条发现是否真的关闭，以及修复是否引入回归（尤其是生命周期、清理、调度、错误路径）。
3. 复审只派发 `last-review-sha...HEAD` 的 delta + 受影响候选；两轴都准备收口时再做一次全量确认（固定点仍取分支分叉点）。
4. **退出条件：Standards 返回 `no actionable defects` 且 Spec 返回全部候选达标（`all <N> candidates meet their cards`）**。两条件同时满足才收口。
5. 只有 `optional` 项时也收口，但在轮次 `README.md` 记录「optional，未修」及理由。
6. 轮次收口时更新轮次 `README.md` 的候选状态、审查轮次与处置；最后确认工作树干净、改动是否已推送。

## 6. 与报告规范、收尾的关系

- 审查循环的结论写进轮次 `README.md`；`architecture-review.html` 是当轮快照，不因复审回改历史结论。
- 发现文档漂移 / 需同步术语 ADR 时写入 P5 待办台账（进度文件），不进代码需修复项；审查相关的代码修复与文档同步分开提交。
- 最后把轮次 README 的状态与审查处置、最终验证（含性能 / 资源复测）证据记入进度文件，再进入 Phase 5（`root-cause-to-close` P5）与 Phase 6（P6 清理 + 总结；轮次目录是入库归档产物，不删除）。
