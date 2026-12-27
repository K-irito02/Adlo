# 双轴审查循环（Phase 4）

> 在通用 `code-review` 双轴审查之上的**本地硬性要求**：审查 → 修复全部可执行项 → 复审，循环直到两轴都不再报可执行缺陷。与 Phase 2 报告规范并行：报告规范管 `.html` 长什么样（见 `scan-and-html.md`），本文件管审查怎样开始、怎样算结束。进度文件在 `docs/architecture/deepening/YYYY-MM/progress-YYYY-MM-DD-HHmmss.md`（模板 `docs/architecture/deepening/_template.md`），轮次报告在 `docs/architecture/reviews/<date>-<slug>/`；两者与本文件一起构成 Phase 4 的完整契约。

## 1. 适用范围与审查范围

- 用户明确要求「双轴审查」「审查到没有问题」「继续审查并修复」时。
- 一轮架构加深（**2 个以上候选，或 10 个以上提交**）落地后的收口审查。
- 只修单个小缺陷时不必启动完整双轴；一旦启动，按本文件退出条件收尾。

### 轮次定义与顺序

- **R1（正确性 / 规格双轴）：** 对照候选卡、`plan.md`、决策记录与仓库规约，审正确性、规格落地与代码质量问题。
- **R2（清理 / 冗余防御双轴）：** R1 零问题后进入，审清理项：死代码、冗余守卫、根因修复后多余的防御、失效注释等；仍同时输出 Standards 与 Spec 两轴结论。
- 两轮都不可跳过；每轮在各自范围内循环到两轴零问题。报告命名：R1 为 `<scope>-r1-rev<N>-report.md`，R2 为 `<scope>-r2-rev<N>-report.md`。

### 固定审查范围

1. 指定固定点：默认取分支分叉点（本仓常用 `origin/slot-1`），用户给 SHA / tag 时以用户为准。先 `git rev-parse` 确认非空；diff 为空直接失败，不要带进子代理。
2. 记录可复核的范围：`git diff --shortstat <base>...HEAD`、`git log --oneline <base>..HEAD`。
3. 首轮看**完整分支 diff**；后续复审轮只看上一轮修复提交以来的 delta（`git diff <last-review-sha>...HEAD` + 受影响候选），并在提示词写明「本轮只看这些文件」；最终确认时再回看一次全量（固定点仍取分支分叉点）。
4. 给每个候选一份「候选 → 落地提交 → 关键文件」映射（来自进度文件 / 轮次 README）。**不要**让子代理在几十个提交里自行重建范围；上一轮已经因此漏判过候选。

## 2. 两轴并行、各自独立

两轴必须用**两个全新上下文的子代理并行**执行，互不污染；主代理只汇总，**不合并、不重排**两轴结论。

### 单 scope 整轮审查（一次覆盖全部候选）

单会话一轮、全部候选共用一个固定点时，允许只设一个汇总 scope（如 `{"deepening-round": ["adlo/**", ".husky/**"]}`）。两轴子代理仍各写独立 findings 文件（不入库，如 `.review-diffs/standards-<phase>-revN-findings.md` 与 `.review-diffs/spec-<phase>-revN-findings.md`，`phase` 为 `r1` / `r2`）；派发前用 `pnpm --dir adlo run review:report -- create-findings <path> --axis <Standards|Spec> --phase <r1|r2> --rev N` 生成 findings 骨架（`## 上轮问题关闭情况` / `## 新增发现` / `## 记录不修` / `## 结论`，结论行 `- 需修复项：N`）。两轴返回后用 `pnpm --dir adlo run review:report -- merge <report> --scope <scope> --phase <r1|r2> --rev N --standards <standards-findings> --spec <spec-findings> [--count <N>]` 合并成唯一 `<scope>-<phase>-revN-report.md`（保留 `### Standards` / `### Spec` 分节与每条 `轴：` 标注；默认计数为两轴之和，跨轴重复项由主代理确认后用 `--count` 指定）；合并后运行 `pnpm --dir adlo run review:report -- check <报告路径>` 校验章节与结论行。`check-review-gate` 仍只认这份 scope 报告；根级钩子/配置变更记得把 `.husky/**` 等加入 scope。

### Standards 轴

- 输入：仓库已经文档化的规范（根 `AGENTS.md`、`adlo/AGENTS.md`、`.agents/rules/**`（含 `dev-rules`、`review-judgements`、`mandatory-testing`、`quality-gates`、`phase-boundary`、`hint-color-usage`、`rust-patterns`、`shell-encoding`）、`CONTRIBUTING.md`、`docs/development/project-engineering-constraints.md`、`docs/design-system/`、`GLOSSARY.md` 等）+ 固定的气味基线（Mysterious Name / Duplicated Code / Feature Envy / Data Clumps / Primitive Obsession / Repeated Switches / Shotgun Surgery / Divergent Change / Speculative Generality / Message Chains / Middle Man / Refused Bequest）。细则基线共享 `../root-cause-to-close/references/review-brief.md` §2–§5。
- 必须覆盖：**仓库规约、判断项、气味基线、副作用与安全、预存问题、优化机会、死代码、冗余守卫、多余的防御**。正当错误处理、系统边界校验、生产 `warn`/`error` 日志不算“多余防御”；工具已强制的不重复报。
- 只报**工具拦不住**的问题；已被 lint / typecheck / 测试覆盖的机械问题不算发现。
- 区分「硬性规范违反」与「判断项」；**判断项必须标 `optional`**。

### Spec 轴

- 输入：本轮规格真源（`docs/architecture/reviews/<date>-<slug>/architecture-review.html` 的候选卡 + 同目录 `plan.md` + Matt 流程的 spec / issue / 工单 + `docs/architecture/deepening/YYYY-MM/progress-*.md` + 相关 ADR）。
- 本轮 `README.md` 的状态表只是**待验证声明**，不能当证据。
- 只报：规格缺失 / 部分落地、实现错误、用户可感知的行为缺口、性能 / 资源目标与权衡未兑现或未如实标为假设；不要求规格未写的重构，不报范围蔓延以外的纯风格问题。

## 3. 子代理提示词契约

每次派发至少包含：

0. 固定点、diff 统计、scope ownership 与「候选 → 提交 → 文件」映射可直接用 `pnpm --dir adlo run review:prompt -- --phase <r1|r2> --rev <N> [--manifest <manifest-r...md>] [--progress <progress.md>]` 生成上下文片段（只读；仍需把本轮 prompt 的规范来源、findings 输出路径与收口短语一并给出）。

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
4. **单轮退出条件：Standards 返回 `no actionable defects` 且 Spec 返回全部候选达标（`all <N> candidates meet their cards`）**。R1 达成后才启动 R2；R2 达成后才退出 Phase 4。
5. 只有 `optional` 项时也收口，但在轮次 `README.md` 记录「optional，未修」及理由。
6. 轮次收口时更新轮次 `README.md` 的候选状态、审查轮次与处置；最后确认工作树干净、改动是否已推送。

## 6. 轮次门控、归档与收尾

### 门控命令

- R1 开始前：进度文件必须有 `- P3→P4 用户批准：是（YYYY-MM-DD）`（明确授权直接收尾写 `不需要（…）`）；跑 `node adlo/scripts/check-review-gate.mjs --phase r1 --progress <progress.md>`，失败不得派发 R1。
- R1 零问题后启动 R2：派发前跑 `node adlo/scripts/check-review-gate.mjs --phase r2 --progress <progress.md>`。
- 退出 Phase 4 前：跑 `node adlo/scripts/check-review-gate.mjs --phase exit --progress <progress.md>`（R1、R2 最新报告均须「需修复项：0」且 R2 至少一份报告）。
- 生成快照时同样受门控：R1 rev1 需通过 `check-review-gate --phase r1`（`review-snapshot.mjs` 会按同一进度文件校验批准标记）。

### 归档与 P6

- 轮次目录 `docs/architecture/reviews/<date>-<slug>/`（`architecture-review.html`、`README.md`、`plan.md`）是入库归档产物，不删除；HTML 快照不回改历史结论。
- Phase 4 **执行了双轴审查**时，P6 必须归档最新 R1 / R2 报告：
  1. `node adlo/scripts/archive-review-reports.mjs --progress <docs/architecture/deepening/current/<round>/progress-*.md> --cleanup`：把 `.review-diffs` 最新报告复制到 `docs/architecture/reviews/<progress-stem>-deepening/reviews/<progress-stem>/`，清单为同轮目录下的 `scope-manifest.json`；校验格式与归档完整性后清理 `.review-diffs`。
  2. `node adlo/scripts/check-review-gate.mjs --phase p6 --progress <progress.md>`：必须返回 OK；归档目录由进度文件所在目录推导，不写死 `root-cause-to-close`。
- **不得**以「`.review-diffs` 里没有报告」为由跳过已执行审查的归档；只有本轮确实未执行双轴审查（例如仅单点小改且未启动 Phase 4）时，才在进度文件写「未执行双轴审查 + 原因」，且不伪造报告。
- 发现文档漂移 / 需同步术语 ADR 时写入 Phase 5 待办台账（进度文件），不进代码需修复项；审查相关的代码修复与文档同步分开提交。
- 最后把轮次 README 的状态与审查处置、最终验证（含性能 / 资源复测）证据记入进度文件，再进入 Phase 5 与 Phase 6（`SKILL.md` §5–§6；本技能自包含，不依赖 `root-cause-to-close` 的 P5/P6）。
