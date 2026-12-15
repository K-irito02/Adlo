---
name: architecture-deepening
description: 当用户要寻找并修复代码库的「加深机会」（架构摩擦、浅模块、接缝/适配器、性能与电脑资源消耗）时使用：按 codebase-design 审视并产出 HTML 可视化报告（含性能/资源权衡）→ 走 Matt Pocock 流程（grill-with-docs → to-spec/to-tickets → implement/tdd/code-review）解决选中项 → 循环执行双轴审查（Spec + Standards：仓库规约、判断项、气味基线、副作用与安全、预存问题、优化机会、死代码、冗余守卫、多余防御）至零问题 → 按 root-cause-to-close P5/P6 做文档同步、清理与总结。触发词：加深机会、架构审视、架构优化、性能优化、资源占用、双轴审查。
agent_created: true
---

# Architecture Deepening（加深机会发现 → 修复 → 双轴审查 → 收尾）

> **一句话：** 扫描加深机会（含性能 / 资源与权衡）→ 暗主题 HTML 报告交用户选择 → Matt 流程修复 → 双轴审查到两轴收口 → 按 `root-cause-to-close` P5/P6 收尾。
>
> **真相优先级：** 当前代码 / 命令输出 / 实测 > 进度文件 > 本技能 > 记忆。
>
> **文档基准：** 所有 `docs/...` 以仓库根（`adlo/` 的父目录）为基准；命令基准：`git` 与 `node adlo/scripts/...` 在仓库根执行；`pnpm --dir adlo/frontend run ...` / `pnpm --dir adlo run ...` 在仓库根执行（在 `adlo/` 下可省略 `--dir adlo` 前缀）。

## 0. 入口与通用协议

- 尚未完成本会话工作树自检时，先按 `parallel-branch-development` 输出 `[ENV]` 并确认工作树 / 分支；一分支 = 一工作树 = 一会话。
- **进度文件（唯一真实来源）：** 复制 `docs/root-cause-to-close/_template.md` 到 `docs/root-cause-to-close/YYYY-MM/progress-YYYY-MM-DD-HHmmss.md`；每个选中机会记为一个事项（决策、规格/工单、接缝、性能/资源证据、审查报告、P5 结论）。每阶段完成立即落盘，压缩前确认；状态 `待处理 → 进行中 → 待用户确认 → 已完成`，`已完成` 仅在用户确认后标。
- **提问 / 报告协议：** 按 `root-cause-to-close` §2.2——正文先完整输出分析 / 报告 / 对照表，再按 grilling 轮次（设计树 / frontier / 编号问题 + `➡️` 推荐答案）提问；禁止纯卡片轮次。事实自己查，只把决策交用户；脱敏按 §2.3。
- **不适用：** 普通 Bug 根因排查用 `root-cause-to-close`；琐碎改动不走本技能。

### 参考文件（按需加载）

| 文件 | 内容 | 何时读 |
| --- | --- | --- |
| `references/scan-and-html.md` | 加深机会 + 性能/资源扫描清单、权衡表、候选字段、HTML 报告规范 | Phase 1–2 |
| `references/dual-axis-review.md` | 双轴定义、全部审查维度、派发/报告契约与循环门控 | Phase 4 派发前 |
| `../root-cause-to-close/references/matt-flow.md` | Matt Pocock 流程路由（`ask-matt` 浓缩） | Phase 3 |
| `../root-cause-to-close/references/review-brief.md` | 仓库规约、气味基线、专项检查、判断项、报告契约基线 | Phase 4 |
| `../root-cause-to-close/SKILL.md` §P5 / §P6 | 文档同步与清理 / 总结唯一真源 | Phase 5–6 |
| `../codebase-design/SKILL.md`、`DEEPENING.md`、`DESIGN-IT-TWICE.md` | 深模块词汇、依赖类别、接缝纪律、接口双设计 | Phase 1 / 3 |

### 流程总览

1. **Phase 1 扫描** — 按 `codebase-design` 审视架构 + 性能 / 资源，产出有证据的加深机会候选。
2. **Phase 2 HTML 报告** — 生成暗主题 HTML 到 `docs/architecture/reviews/<date>-<slug>/`（含轮次 README / `plan.md`）并自检、打开；正文总表 + 推荐，grilling 选择候选。
3. **Phase 3 Matt 流程修复** — 选中机会走 `ask-matt` 主流程（`grill-with-docs` → `implement` 或 `to-spec` / `to-tickets` / `implement-spec`；大改 / 迷雾 `wayfinder`）；实施驱动 `tdd`、`code-review` 收尾；验证后取得进入审查批准。
4. **Phase 4 双轴审查循环** — Spec + Standards 每轮两个全新上下文并行子代理，覆盖仓库规约、判断项、气味基线、副作用与安全、预存问题、优化机会、死代码、冗余守卫、多余防御；按本地固定点 / delta / 收口短语循环到两轴同时达标。
5. **Phase 5 文档同步** — 按 `root-cause-to-close` P5 逐类表态、领域模型、三目录同步、`docs:index`。
6. **Phase 6 清理 + 总结** — 按 `root-cause-to-close` P6 清理（保留轮次归档目录）、提交、模板总结（含性能 / 资源证据）。

每步满足 Exit criteria 再进下一步；触发 Red Flags 停回对应阶段。

## 1. Phase 1：扫描加深机会（架构 + 性能 + 资源）

**先读：** `references/scan-and-html.md`、`../improve-codebase-architecture/SKILL.md`、`../codebase-design/SKILL.md`；`GLOSSARY.md`、`docs/adr/README.md`、`docs/agents/domain.md`、相关 `.agents/rules/` 与 `docs/knowledge-base/`。用 `codegraph-knowledge-graph` 查符号/调用链/影响面；字面量用 `grep`。

1. **定范围（YAGNI）：** 用户点名方向优先；否则 `git log --oneline` 找热点文件/区域，热点分散再扩网。只审高杠杆/近期变动区域，不列理论重构。可派 fresh context 子代理走查（结构、耦合、测试难点），主代理核对证据。
2. **架构候选（严格用 `codebase-design` 词汇：module / interface / implementation / depth / seam / adapter / leverage / locality）：**
   - 理解一个概念要在多个小模块间跳转；接口复杂度≈实现的浅模块；为可测试性抽出的纯函数但真实缺陷在调用处；跨接缝泄漏 / 强耦合；难通过接口测试。
   - 对可疑项做 **deletion test**：删掉后复杂度被集中 = 候选，被转移 = pass-through。
   - 标依赖类别（`in-process` / `local-substitutable` / `ports & adapters` / `true external mock`）、接缝纪律（1 adapter = 假设，2 adapter = 真实；内部 / 外部接缝分开）、测试策略（replace, don't layer）。
3. **性能 / 资源候选（先测量后结论，详见 `scan-and-html.md` §4）：**
   - CPU / 主线程 / 事件循环：同步 I/O 或重计算阻塞（如 Tauri 同步命令）、不必要重渲染 / 大列表、过频定时器 / rAF / 轮询、重复解析 / 序列化、启动期工作。
   - 内存 / 资源生命周期：无界缓存 / 缓冲 / Map / Set、事件与 IPC 订阅 / 观察者 / 定时器未清理、object URL / DOM 残留、重复大 payload / base64、隐藏面板仍挂载、WebView / PTY / 子进程等原生资源未释放。
   - 磁盘 / 存储 / 启动 / 能耗：重复读写、SQLite N+1 / 缺索引 / 全表扫描、watcher / spawn 过频、冷启动 / bundle、隐藏或最小化仍运行、后台空闲耗电、渲染 / GPU 重绘。
   - **权衡：** 每个候选必须写性能 ↔ 资源取舍（延迟 / 吞吐 vs CPU / 内存 / 磁盘 / 能耗 / 复杂度），写明可能变差的方面与约束。
4. **候选卡（记进度文件 D1…Dn）：** 标题、文件 / module、Problem 一句话、Solution 一句话、Wins ≤6、Before/After 图意、强度 `Strong / Worth exploring / Speculative`、依赖类别 tag、性能 / 资源影响（基线 / 测量方法 / 已测 vs 假设）、权衡 / 风险 / 工作量、**用大白话说**（3–5 句，不用 module/seam/interface/depth 术语：摩擦表现 / 代码为何如此 / after 后不同）、**after 验证清单**（影响的层面与功能 + 桌面/浏览器各走一遍：正常路径、一条边界、双端差异）、测试接缝、ADR / 规则冲突提示。证据来自读代码或实测。
5. **Exit criteria：** 范围内扫描完成；每个候选字段齐全并写入进度文件；有 Top recommendation 与理由；无未解释的高影响热点。

## 2. Phase 2：HTML 可视化报告 + 用户选择

1. 按 `references/scan-and-html.md` §6 在 `docs/architecture/reviews/<YYYY-MM-DD>-<slug>/` 生成 `architecture-review.html`（暗主题、单文件自包含，**不写系统临时目录**）；同目录落 `README.md`（本轮摘要、候选与状态表（未开始 / 进行中（分支名）/ 已落地（提交）/ 已否决（ADR 或理由））、范围与未覆盖项、下一步）与 `plan.md`（执行顺序、每项完成定义、落地要点）；打开报告并告知路径。
2. 报告硬性要求（详见 `scan-and-html.md` §6）：只暗色、无亮色 fallback / 切换；Mermaid 用 `theme:"dark"` 暗色 `themeVariables`，`classDef` 与自绘图示同为深色底（页面 `#070b14` / 卡片 `#0c1220` / 边框 `#1e293b` / 图示 `#0a0f1a`）。候选保留 Before/After 图（并排约 320px）、files `path:line`、Problem/Solution 各一句、Wins ≤6、强度 badge、依赖 tag、ADR/规则 callout，并固定包含：
   - `用大白话说`（Problem/Solution 后、验证块前）：3–5 句，**不用** module / seam / interface / depth 术语；讲清摩擦表现、代码为何如此、after 后不同；可用界面名词 + 日常类比。
   - `after 之后，请这样验`：两列——`影响的层面 / 功能`（界面 / 持久化 / 运行模式，短句无实现细节）与 `桌面 / 浏览器各走一遍`（编号可执行步骤：入口 / 操作 / 观察点，能给命令就给；覆盖正常路径、一条边界（重启 / 空列表 / 大文件 / 关闭面板）、双端差异）。
3. 交付前自检：`pnpm --dir adlo run check:docs-links` 绿；无头浏览器渲染确认 Mermaid 为真 SVG、无 `Syntax error`（dump-dom 中 `<pre class="mermaid" data-processed="true">` 数 = 图数）；亮/暗两极显示器或截图确认对比度；更新 `docs/architecture/reviews/README.md` 轮次索引 +「按能力域找候选」表；新目录首次出现时在 `docs/architecture/README.md` 的 `reviews/` 一节登记。
4. 正文先给完整对照总表（编号 / 候选 / 类型 / 强度 / 性能资源影响 / 权衡风险 / 工作量）+ 报告路径 + Top recommendation；再按 §2.2 grilling 轮次让用户选择候选（全选 / 子集 / 优先级 / 暂不处理），结果写进度文件与轮次 README 状态表。**此时不先提具体接口方案**。
5. **Exit criteria：** HTML + README（+ `plan.md`）已生成、自检通过并打开；索引已更新；用户已选定候选（或明确停止）并落盘。

## 3. Phase 3：Matt Pocock 流程解决选中项

按 `../root-cause-to-close/references/matt-flow.md`（`ask-matt` 主流程）执行，把选中的加深机会作为需求真源：

1. **澄清与设计（`grill-with-docs` = `grilling` + `domain-modeling`）：** 逐项确认 interface 形状、seam 位置、依赖类别/adapter、测试接缝、性能/资源目标与权衡、ADR/术语影响；术语和决策即时更新 `GLOSSARY.md`/`docs/adr/` 并写入进度文件。需要比较接口方案时按 `../codebase-design/DESIGN-IT-TWICE.md`（并行 3+ 子代理给截然不同接口 → 按 depth/locality/seam 对比 → 推荐），再由 grilling 定案。
2. **按规模选路线：**
   - 单会话：`implement`（同上下文）。
   - 多候选 / 多会话 / 宽重构：`to-spec`（确认接缝、发 GitHub issue 加 `ready-for-agent`）→ `to-tickets`（垂直 tracer bullet + blocking edges；宽重构用 expand–contract；先 prefactor）→ 逐票 `implement`（fresh context）或 `implement-spec`（任务图 frontier 并发 + 集成分支）。
   - 巨大 / 迷雾 / 超单会话或重大调整：`wayfinder` → 地图清晰后 `to-spec` → `to-tickets` → implement；实际很小直接 `implement`。
3. **实施纪律：**
   - `tdd`：在约定公共接缝先写行为测试，一次一红绿切片，期望值来自独立真源，mock 符合真实依赖契约；不把重构混进修复循环。
   - 测试放在加深后的 module interface；旧浅模块测试 / 包装按 `codebase-design`「replace, don't layer」删除；不留无用兼容 / 重复守卫（守未发布阶段约束）。
   - 守双端一致、i18n、分层、契约单写者、全量测试需批准；只修验证通过的问题，不顺手扩范围。
   - **性能 / 资源类必须记录改前 / 改后测量**（计时 harness / profiler / query plan / rAF 或 DOM 采样 / payload 大小 / 堆与资源计数 / 启动耗时，按事项适用）；无实测不宣称提升；收益不成立或代价过高就记录并回 grilling 重定方案。
4. **完成后验证 + 批准：** 每落地一个候选，把「候选 → 落地提交 → 关键文件」映射写入进度文件与轮次 README 状态表（已落地（提交）/ 已否决写 ADR 或理由）。逐项验证（受影响测试含删除性推演；UI 在真实浏览器 / WebView 读 `getComputedStyle` 亮暗两套；桌面专属分支走 e2e 或编号用户步骤；后端接口用 `serve:server` 现构建；日志无未解 ERROR；性能 / 资源复测证据），正文报告结果；按 `root-cause-to-close` P3→P4 门控等用户确认 / 批准，并在进度文件写 `- P3→P4 用户批准：是（YYYY-MM-DD）`（用户明确授权直接收尾写 `不需要`）。
5. **Exit criteria：** 所有选中机会已实现并验证；Matt 规格 / 工单 / 决策 / 接缝链接入进度文件；候选→提交→文件映射齐备；性能 / 资源改前改后证据齐全；P3→P4 批准标记已写。

## 4. Phase 4：双轴审查循环（直到两轴收口）

**先读：** `references/dual-axis-review.md`（唯一契约）与 `../root-cause-to-close/references/review-brief.md` §2–§5（Standards 基线）。

**适用：** 用户要求「双轴审查 / 审查到无问题 / 继续审查并修复」；一轮加深（**2+ 候选或 10+ 提交**）落地后收口；小缺陷不必启动，一旦启动按退出条件收尾。

- **固定点与范围：** 默认分支分叉点（常用 `origin/slot-1`；用户给 SHA/tag 以用户为准）；`git rev-parse` 非空、空 diff 直接失败，不送子代理。记录 `git diff --shortstat <base>...HEAD` 与 `git log --oneline <base>..HEAD`；首轮看完整分支 diff；复审只看上一轮修复以来 delta（`git diff <last-review-sha>...HEAD` + 受影响候选，提示词写明「本轮只看这些文件」）；收口前再做一次全量确认。候选→落地提交→关键文件映射直接给子代理，不让其自行重建。
- **两轴并行独立：** 每次派发**两个全新上下文子代理并行**（Standards / Spec），互不污染；主代理只汇总、不合并/不重排结论。**Standards 轴**覆盖仓库规约、判断项、气味基线、副作用与安全、预存问题、优化机会、死代码、冗余守卫、多余的防御（细则见 review-brief §2–§5；保留正当错误处理/边界校验/生产 warn-error）；只报工具拦不住的问题；区分硬性违规与判断项，**判断项标 `optional`**。**Spec 轴**以 `architecture-review.html` 卡片 + `plan.md` + Matt spec/issue/进度文件 + ADR 为真源（README 状态表只是待验证声明）；只报规格缺失/部分落地、实现错误、用户可感知行为缺口、性能/资源目标与权衡未兑现或未如实标假设；不要求规格未写的重构。
- **提示词契约与收口：** 必给固定点、diff 命令、提交数/文件数/增删行数、候选→提交→文件映射、两轴规范来源与 Spec 路径；只报值得再提交的可执行缺陷，可选/审美/纯风格标 `optional`；无缺陷固定短语 Standards=`no actionable defects`、Spec=`all <N> candidates meet their cards`；每条发现给 `file:line` + 具体失败方式 + 一行修法（不许「可以更好」）；告知已通过门禁，避免重复跑全量，只允许定向复跑确认怀疑。修复后**重新并行派发两轴**（不能自判通过），复审显式复核上轮发现关闭与回归（生命周期/清理/调度/错误路径）。**退出：两轴同时满足（`no actionable defects` 与全部候选达标）**；只有 optional 也可收口但须在轮次 README 记「optional，未修」+ 理由。
- **修复规则：** 全部可执行缺陷都修；保留判断项须在轮次 README 写理由；修复必须带**会变红的锁**（删修复行/用例必红；fixture 缺目标或断言不在目标文件的空转测试不算）；不许放宽门禁/全局豁免/删断言过审；修复与文档分开提交（`type(scope): summary`）。每轮跑 `pnpm --dir adlo/frontend run check:round`（= check:review，静态 + Rust fmt/clippy，无 vitest）+ 定向 `pnpm --dir adlo/frontend run test:one -- <file…>`；完整 `check:changed`（含受影响 vitest）只在两轴零问题、准备最终确认时跑一次；未提交小改动用 `check:slice`。
- **收口与落地：** 更新轮次 README 候选状态、审查轮次与处置（HTML 是当轮快照，不回改历史结论）；确认工作树干净并记录是否已推送。文档漂移留 P5；重大架构缺口/需大改 → 按 Phase 3 / `matt-flow.md` 回 Matt 流程。
- **Exit criteria：** 两轴退出条件同时满足并写入轮次 README；上轮发现全部关闭复核；最终全量确认通过；最终验证（含性能 / 资源复测）在最终改动后重跑并记录。

## 5. Phase 5：文档同步（按 root-cause-to-close P5）

读 `../root-cause-to-close/SKILL.md` 的 **P5** 逐步执行（唯一真源，不重抄十类表）：十类逐项表态「需要 / 无需 + 理由」记进度文件；涉及术语 / ADR 必须调用 `domain-modeling`；规则 / 技能三目录同步与哈希校验；`docs:index` 更新归档；同步 `AGENTS.md` / `CONTEXT.md` / 架构文档 / 设计运维 / 知识库 / 根文档 / 工程基线。本技能额外：
- 加深决策、interface / seam / adapter 选择与性能 / 资源权衡写入对应 `docs/architecture/`、`docs/knowledge-base/`、ADR 或 `GLOSSARY.md`。
- 同步轮次 `README.md` 状态表 / 审查处置、`docs/architecture/reviews/README.md` 轮次与能力域表、`docs/architecture/README.md` 的 `reviews/` 登记；性能 / 资源测量结论（命令 / 环境 / 数字）写进度文件与对应文档。
- **Exit criteria：** 十类逐项表态、更新文件列出、三目录哈希一致、索引已登记、轮次 README 与关键决策 / 性能证据已同步。

## 6. Phase 6：清理 + 总结（按 root-cause-to-close P6）

读 `../root-cause-to-close/SKILL.md` 的 **P6** 逐步执行，以下为本技能差异：
- 顺序铁律：最终门禁 / 测试通过后再清理；门禁返工产生新改动先重跑双轴复审并重做最终验证。清理日志 / 临时产物 / `[DBG-]` / `.playwright-cli/` / 测试截图与 Temp 截图等照 P6。
- **轮次目录是入库归档产物，不删除**：`docs/architecture/reviews/<date>-<slug>/`（`architecture-review.html`、`README.md`、`plan.md`）。本技能的审查结论在轮次 README；若不存在 `.review-diffs/*-r1|r2-rev*-report.md`，P6 的 `archive-review-reports.mjs` 步骤不适用——跳过并在进度文件说明「审查记录在轮次 README，无 .review-diffs 报告」，不要伪造报告；若存在（与其他技能混用时）照常归档校验。
- 提交按 P6（`type(scope): summary`，不 push，不绕过 pre-commit）；总结只读进度文件 + 轮次 README，沿用 root-cause 模板并把「审查」写为「双轴审查 Standards + Spec：N 轮收口（`no actionable defects` / `all N candidates meet their cards`）」，保留「性能资源」行（改前→改后证据与环境），记录轮次 README 路径、工作树是否干净与是否已推送。
- **Exit criteria：** P6 清理清单全部勾选（含归档例外说明）、提交完成、总结表已输出、轮次 README / 索引 / 进度文件一致。

## Red Flags（出现任一即停，回到对应阶段）

| 症状 | 回到 |
| --- | --- |
| 未定范围 / 未读代码与 ADR 就列加深机会；把理论重构当候选；候选缺证据 / 性能 / 资源 / 权衡 | Phase 1 |
| 候选或报告缺文件路径、前后图、强度、依赖 tag、“用大白话说”、“after 之后，请这样验”，或编造性能数字 | Phase 1–2 |
| 报告写到 Temp/仓库外；亮色 fallback/切换、Mermaid 白底或 `Syntax error`；不落 `docs/architecture/reviews/<date>-<slug>/`、不建轮次 README/不更新索引；只弹卡片不给正文总表；用户未选就动手 | Phase 2 |
| 加深机会直接改代码不走 Matt 流程；不走 grilling 定接口/接缝/权衡；未比较接口方案就定 | Phase 3 |
| 性能/资源改动无改前改后测量；用「应该更快」代替证据；忽略资源/复杂度代价 | Phase 3 |
| 只叠新接口测试不删旧浅模块测试/包装；跳过 tdd 红绿；mock 漂移/同义反复 | Phase 3 |
| 双轴未用两个全新上下文并行子代理/合并重排结论；子代理自行重建候选映射；提示词缺固定点/diff/规范来源/收口短语；判断项未标 `optional` | Phase 4 |
| 自判通过跳过复审；复审不核上轮发现关闭/回归；只看 delta 未全量确认；空转测试/削弱门禁；每轮跑完整 `check:changed`；修复与文档混提交；决策冲突不请示或文档问题混进需修复项 | Phase 4 |
| 跳过 P5 十类表态/领域模型/三目录同步/文档索引；轮次 README 或索引未同步 | Phase 5 |
| 先清理后门禁；删除轮次 HTML/README/plan；伪造 `.review-diffs` 报告归档；未确认工作树与推送状态；总结凭记忆 | Phase 6 |
| 展示命令 / 输出 / 产物未脱敏；破坏性 git / 清理操作未确认 | 全程 |

## 相关技能与规则

- `improve-codebase-architecture`、`codebase-design`（`DEEPENING.md`、`DESIGN-IT-TWICE.md`）— 扫描、深模块词汇、依赖类别、接缝纪律、接口双设计
- `ask-matt`、`grill-with-docs`、`grilling`、`domain-modeling`、`to-spec`、`to-tickets`、`implement`、`implement-spec`、`wayfinder`、`prototype`、`handoff`、`retro`、`tdd`、`code-review` — Matt 流程与实施 / 审查
- `root-cause-to-close`（`references/matt-flow.md`、`references/review-brief.md`、§2.2/§2.3、P5/P6）— 进度与提问协议、审查基线、收尾唯一真源
- 规则 / 工具：`review-judgements`、`mandatory-testing`、`quality-gates`、`dev-rules`、`parallel-branch-development`、`codegraph-knowledge-graph`；验证 `ui-probe.mjs` / `playwright-cli` / `desktop-e2e-wdio`；调研 `research`
