# Matt Pocock 流程路由（新功能 / 新需求 / 重大庞大改动）

> 依据 `.agents/skills/ask-matt/SKILL.md`；各技能细则是唯一真源，动手前读对应 `SKILL.md`（宿主未注册时直接 read，仓库 `AGENTS.md` 允许）。摘要只作导航，不替代原文。本仓配置：issue tracker 为 GitHub Issues（`gh`，见 `docs/agents/issue-tracker.md`）、triage 标签见 `docs/agents/triage-labels.md`、领域文档见 `docs/agents/domain.md`。
>
> **不再使用 Superpowers `brainstorming`。** 需求 / 新功能 / 重大改动一律从本流程进入；本技能只在实施完成后接 P3–P6。

## 1. 主流程：idea → ship（单会话或可拆票）

1. **澄清（`grill-with-docs` = `grilling` + `domain-modeling`）**
   - 按 `grilling` 的设计树 / frontier / 推荐答案轮次提问（格式与 §2.2 一致）；事实归 agent 查，决策归用户。
   - 术语与决策即时落盘：更新 `GLOSSARY.md` / `docs/adr/`（`domain-modeling`），并把已定决策写入进度文件。
   - 先确认测试接缝（最高公共接缝，一行写清抓什么 / 漏什么）。
2. **需要可运行答案时（分支）**
   - `handoff` 出当前会话 → 新会话 `prototype`（逻辑 / UI 分支；一次性代码，只回答一个设计问题）→ `handoff` 带回结论，并在进度文件引用。
   - 原型只作主要来源保留在一次性分支，不合入 main；只把验证过的决策折回真实代码。
3. **按规模选路线**
   - **单会话可完成：** 直接 `implement`。
   - **多会话 / 需要拆分：** `to-spec`（综合已有讨论，不重新访谈；确认接缝后发布 spec 到 GitHub issue，加 `ready-for-agent`）→ `to-tickets`（垂直切片 tracer bullet，声明 blocking edges；宽重构用 expand–contract；向用户确认粒度与依赖后按依赖顺序发布 issue）→ 逐票 `implement`（每票 fresh context）或 `implement-spec`（任务图 frontier 并发实施子代理 + 集成分支）。
   - **巨大 / 迷雾 / 超出单会话（greenfield、重大改动、方向不明）：** 先 `wayfinder`（GitHub 上 `wayfinder:map` 地图 + 子决策票；类型 `research|prototype|grilling|task`；原生 blocking；每会话最多解决一票，research 除外）→ 地图清晰后交 `to-spec` → `to-tickets` → `implement` / `implement-spec`。若发现实际很小，直接 `implement`。
4. **实施（`implement` / `implement-spec`）**
   - 逐票调用 `tdd`（红 → 绿，一次一个垂直切片；测试走约定公共接缝；期望值来自独立真源；mock 符合真实依赖契约）。
   - 经常跑静态检查与定向测试；本仓全量门禁 / 全量测试需用户批准（日常 `check:fast` / `check:repo` / `cargo test -p <crate>` / `test:scripts`，最终门禁由本技能 P4/P6 负责）。
   - 实施完成后调用 `code-review`（Standards + Spec 双轴、并行子代理、分离汇报）；不过本仓收尾仍以本技能 P4 的 R1/R2 顺序门控与报告契约为准。
5. **复盘（`retro`）**
   - 构建结束后在同一会话（清上下文前）跑 `retro`，只提对 agent 环境的改进（导航指针、自动检查、审查规范、steering、工具）。

## 2. 重大 / 庞大改动在根因或审查流程中的切换

出现以下任一情形，停止在原分支打补丁，改走 Matt 流程：
- P2A 失败迭代 ≥3 次，或每次修复都暴露新耦合 / 需大规模重构；
- P4 4e 发现需动核心架构、大重构、破兼容或业务方案分歧；
- 任务超出单会话、方向仍不明。

选路：
- **架构摩擦 / 需要深化模块：** `improve-codebase-architecture`（扫热点 → 临时目录可视化报告 → 用户选一个 → `grilling` + `domain-modeling`；词汇用 `codebase-design`）→ 回到主流程。
- **迷雾中的大目标：** `wayfinder` → `to-spec` → `to-tickets` → `implement` / `implement-spec`。
- **清晰的大改动：** `grill-with-docs` → `to-spec` → `to-tickets` → `implement` / `implement-spec`。

完成后回本技能：更新进度文件的流程 / 决策 / 规格与工单链接 / 测试接缝 → 重跑 P3 适用验证 → 用户批准 P3→P4 → P4 R1/R2（最新快照覆盖全部改动）→ P5 → P6。

## 3. 外部输入与上下文卫生

- **外部 bug 报告 / 功能请求**（不是自己或 `to-tickets` 产生的工单）：走 `triage` 分类、核验并产出 agent-ready issue；不要 triage `to-tickets` 生成的票。
- **上下文卫生：** 澄清 → spec → tickets 放在同一连续上下文；每票 `implement` 用 fresh context；接近 smart zone（约 150k tokens）在阶段边界 `compact`；`retro` 在清空前跑。
- **进度文件必须记录：** 流程（如 `Matt: grill-with-docs → to-spec → to-tickets → implement → 本技能 P3–P6`）、决策、spec issue 与工单链接、原型结论、测试接缝、验证证据。

## 4. 与本技能的交接边界

1. Matt 流程完成设计 / 实施 / 首轮 `code-review` 后，本技能接 P3（按事项适用的日志、真实渲染 / 桌面分支、测试与删除性推演）与用户确认门控。
2. 获准收尾后写 `- P3→P4 用户批准：是（YYYY-MM-DD）`（用户明确授权直接收尾写 `不需要`，见 SKILL P3→P4 门控），再进 P4 → P5 → P6。
3. 不跳过项目门禁：单工作树 / 分支固定、契约文件单写者、全量需批准、三目录同步、审查报告契约。
