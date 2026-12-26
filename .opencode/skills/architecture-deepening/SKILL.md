---
name: architecture-deepening
description: 当用户要寻找并修复代码库的「加深机会」（架构摩擦、浅模块、接缝/适配器、性能与电脑资源消耗）时使用：按 codebase-design 审视并产出 HTML 可视化报告（含性能/资源权衡）→ 走 Matt Pocock 流程（grill-with-docs → to-spec/to-tickets → implement/tdd/code-review）解决选中项 → 循环执行双轴审查（Spec + Standards：仓库规约、判断项、气味基线、副作用与安全、预存问题、优化机会、死代码、冗余守卫、多余防御）至零问题 → 自包含 Phase 5/6 文档同步、清理与归档总结（进度独立存 `docs/architecture/deepening/`）。触发词：加深机会、架构审视、架构优化、性能优化、资源占用、双轴审查。
agent_created: true
---

# Architecture Deepening（加深机会发现 → 修复 → 双轴审查 → 收尾）

> **一句话：** 从**台账**取候选（冷区轮转 + 冷却）→ 1–3 项走 Matt 流程修复（≥2 项才出暗主题 HTML 报告）→ 双轴审查到两轴收口 → 自包含 Phase 5/6 收尾并回写台账（进度独立存 `docs/architecture/deepening/`）。
>
> **真相优先级：** 当前代码 / 命令输出 / 实测 > 进度文件 > 本技能 > 记忆。
>
> **文档基准：** 所有 `docs/...` 以仓库根（`adlo/` 的父目录）为基准；命令基准：`git` 与 `node adlo/scripts/...` 在仓库根执行；`pnpm --dir adlo/frontend run ...` / `pnpm --dir adlo run ...` 在仓库根执行（在 `adlo/` 下可省略 `--dir adlo` 前缀）。

## 0. 入口与通用协议

- 尚未完成本会话工作树自检时，先按 `parallel-branch-development` 输出 `[ENV]` 并确认工作树 / 分支；一分支 = 一工作树 = 一会话。
- **台账（候选唯一来源）：** `docs/architecture/deepening/BACKLOG.md` —— 域覆盖表 + 机会台账（`B-<n>`）。Phase 1 先读它再定范围；Phase 5 强制回写状态。**不要**跳过台账现场发明候选。
- **进度文件（唯一真实来源）：** 复制 `docs/architecture/deepening/_template.md` 到 `docs/architecture/deepening/YYYY-MM/progress-YYYY-MM-DD-HHmmss.md`（不共用 `docs/root-cause-to-close/`）；每个选中机会记为一个事项（决策、规格/工单、接缝、性能/资源证据、审查报告、P5 结论）。每阶段完成立即落盘，压缩前确认；状态 `待处理 → 进行中 → 待用户确认 → 已完成`，`已完成` 仅在用户确认后标。
- **提问 / 报告协议：** 按 `root-cause-to-close` §2.2——正文先完整输出分析 / 报告 / 对照表，再按 grilling 轮次（设计树 / frontier / 编号问题 + `➡️` 推荐答案）提问；禁止纯卡片轮次。事实自己查，只把决策交用户；脱敏按 §2.3。
- **不适用：** 普通 Bug 根因排查用 `root-cause-to-close`；琐碎改动不走本技能。

### 参考文件（按需加载）

| 文件 | 内容 | 何时读 |
| --- | --- | --- |
| `references/scan-and-html.md` | 加深机会 + 性能/资源扫描清单、权衡表、候选字段、HTML 报告规范 | Phase 1–2 |
| `references/dual-axis-review.md` | 双轴定义、全部审查维度、派发/报告契约与循环门控 | Phase 4 派发前 |
| `../root-cause-to-close/references/matt-flow.md` | Matt Pocock 流程路由（`ask-matt` 浓缩） | Phase 3 |
| `../root-cause-to-close/references/review-brief.md` | 共享基线：仓库规约、气味基线、专项检查、判断项、报告契约 | Phase 4 |
| `docs/architecture/deepening/BACKLOG.md` | 加深机会台账：域覆盖表 + `B-<n>` 机会（状态 / 锚点 / 强度） | Phase 1 / 5 |
| `docs/architecture/deepening/_template.md`、`docs/architecture/reviews/<date>-<slug>/` | 本技能独立进度模板与轮次报告 | 全程 |
| `references/phase5-6-closeout.md` | 自包含 Phase 5 十类文档同步 / Phase 6 清理、归档与总结 | Phase 5–6 |
| `../codebase-design/SKILL.md`、`DEEPENING.md`、`DESIGN-IT-TWICE.md` | 深模块词汇、依赖类别、接缝纪律、接口双设计 | Phase 1 / 3 |

### 流程总览

1. **Phase 1 扫描** — 读台账 → 定 scope（台账 open 项 / 最冷 2 域，**不从 git 热点起手**）→ 按 `codebase-design` 审视架构 + 性能 / 资源，产出有证据的候选（含台账 ID）。
2. **Phase 2 HTML 报告** — **≥2 项且用户要对比**时才生成暗主题 HTML 到 `docs/architecture/reviews/<date>-<slug>/`（含轮次 README / `plan.md`）并自检、打开；1 项直接进 Phase 3。正文总表 + 推荐，grilling 选择候选。
3. **Phase 3 Matt 流程修复** — 选中机会走 `ask-matt` 主流程（`grill-with-docs` → `implement` 或 `to-spec` / `to-tickets` / `implement-spec`；大改 / 迷雾 `wayfinder`）；实施驱动 `tdd`、`code-review` 收尾；验证后取得进入审查批准。
4. **Phase 4 双轴审查循环** — Spec + Standards 每轮两个全新上下文并行子代理，覆盖仓库规约、判断项、气味基线、副作用与安全、预存问题、优化机会、死代码、冗余守卫、多余防御；按本地固定点 / delta / 收口短语循环到两轴同时达标。
5. **Phase 5 文档同步** — 自包含 10 类逐项表态、领域模型、三目录同步、`docs:index`（见 §5）。
6. **Phase 6 清理 + 归档总结** — 清理、审查报告归档、提交、模板总结（含性能 / 资源证据，见 §6）。

每步满足 Exit criteria 再进下一步；触发 Red Flags 停回对应阶段。

## 1. Phase 1：扫描加深机会（架构 + 性能 + 资源）

**先读：** `references/scan-and-html.md`、`../improve-codebase-architecture/SKILL.md`、`../codebase-design/SKILL.md`；`GLOSSARY.md`、`docs/adr/README.md`、`docs/agents/domain.md`、`docs/agents/agent-products.md`（单行生成物与 shell 陷阱）、相关 `.agents/rules/` 与 `docs/knowledge-base/`。用 `codegraph-knowledge-graph` 查符号/调用链/影响面；字面量用 `grep`。

1. **定范围（台账优先，不从 git 热点起手）：**
   - 先读 `docs/architecture/deepening/BACKLOG.md`：`open` 项（按强度 × 域覆盖排序）与「域覆盖表」里最冷的 2 个域。
   - 顺序：用户点名方向 > 台账 `open` top 3 > 最冷 2 域。`git log` 只用于两件事：给已落地候选做**回归核对**、给冷区挑**入口文件**（统计用 `git log --format= --name-only <range>`，不用无过滤 `git show` / `git log -p`）。
   - **冷却**：台账里最近 2 轮 `landed` 的模块，本轮不出新卡；除非有回归证据（失败测试 / 遥测 / 用户报告），并在进度文件写明证据。
   - **门槛（显著性）**：新卡至少满足一条——删 ≥1 个 module 或 ≥80 行；有可测指标（墙钟 / 内存 / payload / IPC 次数）；解锁一个点名的用户能力。不达标记台账 `micro`，走 `root-cause-to-close` 或随手小修，不进深化轮。
   - **上限**：`round` 模式每轮 1–3 项（用户可加）；「12 张卡全选」是扫描过松的信号，不是产能。
   - 只审高杠杆区域，不列理论重构。可派 fresh context 子代理走查（结构、耦合、测试难点），主代理核对证据；子代理的走查目标同样来自台账 / 冷区，不是「最近提交」。
2. **架构候选（严格用 `codebase-design` 词汇：module / interface / implementation / depth / seam / adapter / leverage / locality）：**
   - 理解一个概念要在多个小模块间跳转；接口复杂度≈实现的浅模块；为可测试性抽出的纯函数但真实缺陷在调用处；跨接缝泄漏 / 强耦合；难通过接口测试。
   - 对可疑项做 **deletion test**：删掉后复杂度被集中 = 候选，被转移 = pass-through。
   - 标依赖类别（`in-process` / `local-substitutable` / `ports & adapters` / `true external mock`）、接缝纪律（1 adapter = 假设，2 adapter = 真实；内部 / 外部接缝分开）、测试策略（replace, don't layer）。
3. **性能 / 资源候选（先测量后结论，详见 `scan-and-html.md` §4）：**
   - CPU / 主线程 / 事件循环：同步 I/O 或重计算阻塞（如 Tauri 同步命令）、不必要重渲染 / 大列表、过频定时器 / rAF / 轮询、重复解析 / 序列化、启动期工作。
   - 内存 / 资源生命周期：无界缓存 / 缓冲 / Map / Set、事件与 IPC 订阅 / 观察者 / 定时器未清理、object URL / DOM 残留、重复大 payload / base64、隐藏面板仍挂载、WebView / PTY / 子进程等原生资源未释放。
   - 磁盘 / 存储 / 启动 / 能耗：重复读写、SQLite N+1 / 缺索引 / 全表扫描、watcher / spawn 过频、冷启动 / bundle、隐藏或最小化仍运行、后台空闲耗电、渲染 / GPU 重绘。
   - **权衡：** 每个候选必须写性能 ↔ 资源取舍（延迟 / 吞吐 vs CPU / 内存 / 磁盘 / 能耗 / 复杂度），写明可能变差的方面与约束。
4. **候选卡（进度文件记 `C1…Cn`，HTML 显示 `01…N`）：** 台账 ID（`B-<n>`；新发现先建台账条目，已有项更新锚点）、标题、文件 / module、Problem 一句话、Solution 一句话、Wins ≤6、Before/After 图意、强度 `Strong / Worth exploring / Speculative`、依赖类别 tag、**证据来源**（实测 / codegraph / 遥测 / issue）、性能 / 资源影响（基线 / 测量方法 / 已测 vs 假设）、权衡 / 风险 / 工作量、**用大白话说**（3–5 句，不用 module/seam/interface/depth 术语：摩擦表现 / 代码为何如此 / after 后不同）、**after 验证清单**（影响的层面与功能 + 桌面/浏览器各走一遍：正常路径、一条边界、双端差异）、测试接缝、ADR / 规则冲突提示。证据来自读代码或实测。
5. **Exit criteria：** 范围内扫描完成（台账 `open` 项已核验或标 `stale`；冷区已走查并写覆盖表）；每个候选字段齐全并写入进度文件与台账；候选 ≤3 且过显著性门槛；有 Top recommendation 与理由；未入选的留 `open` 并更新「最近核验」。

## 2. Phase 2：HTML 可视化报告 + 用户选择

1. **触发：** 候选 ≥2 且用户要对比时才生成 HTML；只有 1 项时跳过本阶段，直接进 Phase 3（仍在进度文件与轮次 README 记一句「单项，未出 HTML」）。生成时按 `references/scan-and-html.md` §6（硬性规范）在 `docs/architecture/reviews/<YYYY-MM-DD>-<slug>/` 写暗主题自包含 `architecture-review.html` + `README.md`（摘要、候选/状态表：未开始 / 进行中（分支名）/ 已落地（提交）/ 已否决（ADR 或理由）、范围与未覆盖、下一步）+ `plan.md`（执行顺序、完成定义、落地要点）；**不写系统临时目录**。打开报告并告知路径。
2. 执行 §6 全部要求，核心：仅暗色、无亮色 fallback/切换；Mermaid `theme:"dark"` 暗色变量与暗色 `classDef`/自绘图示；每候选保留 Before/After 图（并排约 320px）、files `path:line`、Problem/Solution 各一句、Wins ≤6、强度 badge、依赖 tag、ADR/规则 callout，并必含 `用大白话说`（Problem/Solution 后，3–5 句、不用 module/seam/interface/depth 术语，讲清摩擦表现/代码原因/after 后变化）与 `after 之后，请这样验`（两列：影响的层面/功能；桌面/浏览器各走一遍——入口/操作/观察点、能给命令就给、覆盖正常路径 + 一条边界 + 双端差异）。
3. 自检与索引：`pnpm --dir adlo run check:docs-links` 绿；`node adlo/scripts/check-review-html.mjs <report.html>` 确认 Mermaid 真 SVG、无 `Syntax error` 且逐块通过（见 `references/scan-and-html.md` §6）；暗色主题下确认对比度；更新 `docs/architecture/reviews/README.md` 轮次索引/「按能力域找候选」表；新目录首次出现时在 `docs/architecture/README.md` 的 `reviews/` 一节登记。
4. 正文先给完整对照总表（编号/候选/类型/强度/性能资源影响/权衡风险/工作量）+ 报告路径 + Top recommendation；再按 §2.2 grilling 轮次让用户选择候选（子集 / 优先级 / 暂不处理），结果写进度文件与轮次 README 状态表，并把台账对应条目改 `scheduled` 或保持 `open`；此时不提接口方案。
5. **Exit criteria：** （≥2 项时）HTML + README（+ `plan.md`）已生成并自检、打开；索引已更新；用户已选定候选（或明确停止）并落盘；台账状态已同步。

## 3. Phase 3：Matt Pocock 流程解决选中项

按 `../root-cause-to-close/references/matt-flow.md`（`ask-matt` 主流程）执行，以选中加深机会为需求真源：

1. **澄清设计（`grill-with-docs` = `grilling` + `domain-modeling`）：** 确认 interface/seam、依赖类别/adapter、测试接缝、性能/资源目标与权衡、ADR/术语影响；即时更新 `GLOSSARY.md`/`docs/adr/` 并记进度文件。比较接口方案按 `../codebase-design/DESIGN-IT-TWICE.md` 的伸缩度执行：接口确有 ≥2 个可信形态与真实取舍时并行 3+ 子代理 → 按 depth/locality/seam 对比 → 推荐；机械小候选（单源常量、shared parser、探针合并等）用紧凑 2 方案对比（可只派 1 个对照子代理，或全轮共用 ≤3 个设计子代理），写进进度文件后 grilling 定案。
2. **路线：** 单会话 `implement`；多候选/多会话/宽重构 `to-spec` → `to-tickets`（tracer bullet + blocking edges；宽重构 expand–contract）→ 逐票 `implement`（fresh context）或 `implement-spec`；巨大/迷雾 `wayfinder` → `to-spec` → `to-tickets` → implement。
3. **实施：** `tdd` 公共接缝红绿切片、独立真值、防 mock 漂移；**每个候选把 red→green 命令/结果（或为什么无法先红的证据）写入进度文件**；跨 ≥3 调用点或 Rust/TS 边界先按 `AGENTS.md` 用 `codegraph_explore`（`maxFiles: 3`）定位符号/调用链，再 `read` 细节，避免整文件盲读；测试放加深后 interface，旧浅模块测试/包装按 `codebase-design`「replace, don't layer」删除；守双端一致、i18n、分层、契约单写者、全量测试需批准。性能/资源类记录改前改后测量（harness/profiler/query plan/rAF/payload/资源计数），无实测不宣称提升；收益不成立或代价过高回 grilling 重定。
4. **落地 + 验证 + 批准：** 每落地候选把「候选 → 落地提交 → 关键文件」映射写入进度文件与轮次 README 状态表（已落地（提交）/ 已否决写 ADR 或理由），并回写台账 `landed @<commit>`。逐项验证（受影响测试 + 删除性推演；UI 读真实 `getComputedStyle` 亮暗两套；桌面专属走 e2e 或用户编号步骤；后端用 `serve:server` 现构建；日志无未解 ERROR；性能/资源复测），正文报告；按 P3→P4 门控（`check-review-gate --phase r1`）等用户批准并写 `- P3→P4 用户批准：是（YYYY-MM-DD）`（明确授权直接收尾写 `不需要`）。
5. **Exit criteria：** 选中项已实现并验证；规格/工单/决策/接缝链接与候选→提交→文件映射齐备；性能/资源改前改后证据齐全；批准标记已写。

## 4. Phase 4：双轴审查循环（直到两轴收口）

**先读：** `references/dual-axis-review.md`（唯一契约）与 `../root-cause-to-close/references/review-brief.md` §2–§5（共享 Standards 基线）。
**适用：** 用户要求「双轴审查 / 审查到无问题 / 继续审查并修复」；一轮加深（**2+ 候选或 10+ 提交**）落地后收口；小缺陷不必启动，一旦启动按退出条件收尾。单候选 / 单提交小项直接走 Phase 3 验证，不启动；R2 的清理类发现修完即收口，不另开加深轮。

- **轮次与门控：** 先 R1（正确性 / 规格双轴）再 R2（清理 / 冗余防御双轴），各自循环至两轴零问题；报告落 `.review-diffs/<scope>-r1|r2-rev<N>-report.md`，门控 `check-review-gate --phase r1|r2|exit`（细则见 `references/dual-axis-review.md` §6）。
- **固定点与范围：** 默认分支分叉点（常用 `origin/slot-1`，用户指定优先）；`git rev-parse` 非空、空 diff 直接失败。记录 `git diff --shortstat <base>...HEAD` 与 `git log --oneline <base>..HEAD`；首轮全量 diff；复审只看上一轮修复以来 delta（`git diff <last-review-sha>...HEAD` + 受影响候选，提示词写明「本轮只看这些文件」）；收口前全量确认。候选→提交→关键文件映射直接给子代理，不让其重建。
- **两轴并行独立：** 每次派发**两个全新上下文子代理并行**（Standards / Spec），主代理只汇总、不合并/不重排。**Standards** 覆盖仓库规约、判断项、气味基线、副作用与安全、预存问题、优化机会、死代码、冗余守卫、多余的防御（细则见 review-brief §2–§5；保留正当错误处理/边界校验/生产 warn-error）；只报工具拦不住的问题；判断项标 `optional`。**Spec** 以 HTML 卡片 + `plan.md` + Matt spec/issue/进度文件 + ADR 为真源（README 状态表只是待验证声明）；只报规格缺失/部分落地、实现错误、用户可感知行为缺口、性能/资源目标与权衡未兑现或未如实标假设；不要求规格未写的重构。
- **提示词与退出：** 给固定点/diff/提交数/文件数/增删行数、候选映射、规范来源与 Spec 路径；只报值得再提交的可执行缺陷，可选/审美/纯风格标 `optional`；无缺陷固定短语 Standards=`no actionable defects`、Spec=`all <N> candidates meet their cards`；每条发现含 `file:line` + 失败方式 + 一行修法；告知已过门禁避免重复跑全量。修复后**重新并行派发两轴**（不能自判通过），复审核上轮发现关闭 + 回归（生命周期/清理/调度/错误路径）。**退出：两轴同时达标**；只有 optional 也收口但须在轮次 README 记「optional，未修」+ 理由。
- **修复规则：** 全部可执行缺陷都修；保留判断项在 README 写理由；修复带**会变红的锁**（删修复行/用例必红；空转测试不算）；不许放宽门禁/全局豁免/删断言过审；修复与文档分开提交（`type(scope): summary`）。每轮 `pnpm --dir adlo/frontend run check:round`（= check:review，静态+Rust fmt/clippy）+ 定向 `test:one`；完整 `check:changed` 只在两轴零问题、准备最终确认时跑一次；未提交小改动用 `check:slice`。
- **收口落地：** 更新轮次 README 候选状态、审查轮次与处置（HTML 快照不回改）；工作树干净与是否推送写入进度/README；文档漂移留 P5；重大架构缺口/需大改回 Phase 3 / `matt-flow.md`。
- **Exit criteria：** 双轴退出条件同时满足并写入轮次 README；上轮发现关闭复核；最终全量确认通过；最终验证（含性能/资源复测）重跑并记录。

## 5. Phase 5：文档同步（自包含）

按 `references/phase5-6-closeout.md` §1：十类逐项表态记进度文件，涉术语 / ADR 调 `domain-modeling`，三目录同步与哈希，`docs:index` 更新 `docs/architecture/deepening/<月>/README.md`，加深决策与性能证据写入对应文档。
**台账回写（本阶段强制项）：** 本轮 `scheduled` → `landed @<commit>` / `rejected（理由）`；未入选保持 `open` 并更新「最近核验」；`open` 超 90 天 → `stale`；更新「域覆盖表」的最近扫描 / 结论；某域 `open=0` 且最近候选验证跑过 → 记 `sealed @<commit>` + 重开触发器（新需求 / ADR 变更、模块 churn > 20%、实测回归）。

## 6. Phase 6：清理与归档总结（自包含）

按 `references/phase5-6-closeout.md` §2：先门禁后清理；Phase 4 已审时归档最新 R1/R2 到 `docs/architecture/deepening/<月>/reviews/<progress-stem>/` 并过 `check-review-gate --phase p6`（未审记原因，不伪造报告）；轮次目录 `docs/architecture/reviews/<date>-<slug>/` 不删；提交不 push，总结含双轴收口短语 / 性能证据 / 轮次路径 / 台账 open 数变化与封存域 / 工作树与推送状态。

## Red Flags（出现任一即停，回到对应阶段）

| 症状 | 回到 |
| --- | --- |
| 未定范围 / 未读代码与 ADR 就列加深机会；理论重构当候选；缺证据 / 性能 / 资源 / 权衡 | Phase 1 |
| 又按 `git log` 热点起手、未读台账就列候选；近 2 轮 `landed` 模块出新卡却无回归证据；为凑数收 `micro` 项 | Phase 1 |
| 候选 >3 项；单项仍强行走 HTML + 双轴；「全选」当成默认答案 | Phase 1–2 |
| 候选或报告缺文件路径、前后图、强度、依赖 tag、“用大白话说”、“after 之后，请这样验”，或编造性能数字 | Phase 1–2 |
| 报告写 Temp / 仓库外；亮色 fallback 或主题切换 / Mermaid 白底 / `Syntax error`；不落 `docs/architecture/reviews/<date>-<slug>/`、不建轮次 README 或未更新索引；只弹卡片不给正文总表；用户未选就动手 | Phase 2 |
| 加深机会直接改代码不走 Matt 流程；不走 grilling 定接口 / 接缝 / 权衡；未比较接口方案就定 | Phase 3 |
| 性能 / 资源无改前 / 改后测量；用「应该更快」代替证据；忽略资源 / 复杂度代价 | Phase 3 |
| 只叠新接口测试不删旧浅模块测试 / 包装；跳过 tdd 红绿；mock 漂移 / 同义反复 | Phase 3 |
| 双轴未用两个全新上下文并行子代理 / 合并重排结论；子代理自行重建候选映射；提示词缺固定点 / diff / 规范 / 收口短语；判断项未标 `optional` | Phase 4 |
| 自判通过 / 不复核上轮关闭与回归 / 只看 delta 未全量确认 / 空转测试 / 削弱门禁 / 每轮跑完整 `check:changed` / 修复与文档混提交 / 决策冲突不请示 / 文档问题混进需修复项 | Phase 4 |
| 跳过 P5 十类表态 / 领域模型 / 三目录同步 / `docs:index`（deepening 月索引）/ 轮次 README 同步；把进度写进 `docs/root-cause-to-close/` 或共用其模板 | Phase 5 |
| 延后项只写散文不进台账；`landed` / `rejected` 未回写；`open` 超 90 天未标 `stale`；域 `open=0` 未做封存评审 | Phase 5 |
| 先清理后门禁；已执行双轴审查却不归档 / 伪造报告；删除轮次 HTML / README / plan；未确认工作树与推送状态；总结凭记忆 | Phase 6 |
| 展示命令 / 输出 / 产物未脱敏；破坏性 git / 清理操作未确认 | 全程 |

## 相关技能与规则

- `improve-codebase-architecture`、`codebase-design`（`DEEPENING.md`、`DESIGN-IT-TWICE.md`）— 扫描、深模块词汇、依赖类别、接缝纪律、接口双设计
- `ask-matt`、`grill-with-docs`、`grilling`、`domain-modeling`、`to-spec`、`to-tickets`、`implement`、`implement-spec`、`wayfinder`、`prototype`、`handoff`、`retro`、`tdd`、`code-review` — Matt 流程与实施 / 审查
- `root-cause-to-close`（`references/matt-flow.md`、`references/review-brief.md`、§2.2/§2.3）— 流程路由、共享审查基线、提问与脱敏协议
- 规则 / 工具：`review-judgements`、`mandatory-testing`、`quality-gates`、`dev-rules`、`parallel-branch-development`、`codegraph-knowledge-graph`；验证 `ui-probe.mjs` / `playwright-cli` / `desktop-e2e-wdio`；调研 `research`
