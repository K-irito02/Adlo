---
name: architecture-deepening
description: 当用户要寻找并修复代码库的「加深机会」（架构摩擦、浅模块、接缝/适配器、性能与电脑资源消耗）时使用：按 codebase-design 审视并产出 HTML 可视化报告（含性能/资源权衡）→ 走 Matt Pocock 流程（grill-with-docs → to-spec/to-tickets → implement/tdd/code-review）解决选中项 → 循环执行双轴审查（Spec + Standards：仓库规约、判断项、气味基线、副作用与安全、预存问题、优化机会、死代码、冗余守卫、多余防御）至零问题 → 按 root-cause-to-close P5/P6 做文档同步、清理与总结。触发词：加深机会、架构审视、架构优化、性能优化、资源占用、双轴审查。
agent_created: true
---

# Architecture Deepening（加深机会发现 → 修复 → 双轴审查 → 收尾）

> **一句话：** 先扫描并提出有证据的加深机会（含性能/资源与权衡），HTML 可视化交用户选择；用 Matt 流程解决选中项；双轴审查循环到零问题；最后按 `root-cause-to-close` P5/P6 文档同步、清理与总结。
>
> **真相优先级：** 当前代码 / 命令输出 / 实测 > 进度文件 > 本技能 > 记忆。
>
> **文档基准：** 所有 `docs/...` 以仓库根（`adlo/` 的父目录）为基准；命令基准：`git` 与 `node adlo/scripts/...` 在仓库根执行；`pnpm --dir adlo/frontend run ...` / `pnpm --dir adlo run ...` 在仓库根执行（在 `adlo/` 下可省略 `--dir adlo` 前缀）。

## 0. 入口与通用协议

- 尚未完成本会话工作树自检时，先按 `parallel-branch-development` 输出 `[ENV]` 并确认工作树 / 分支；一分支 = 一工作树 = 一会话。
- **进度文件（唯一真实来源）：** 复制 `docs/root-cause-to-close/_template.md` 到 `docs/root-cause-to-close/YYYY-MM/progress-YYYY-MM-DD-HHmmss.md`；每个选中机会记为一个事项（类型、决策、规格/工单、测试接缝、性能/资源证据、失败迭代、审查报告、P5 结论）。每阶段 / Step 完成立即写进度，上下文压缩前确认落盘；状态 `待处理 → 进行中 → 待用户确认 → 已完成`，`已完成` 仅在用户确认后标。
- **提问 / 报告协议：** 按 `root-cause-to-close` §2.2——正文先完整输出分析 / 报告 / 对照表，再按 grilling 轮次（设计树 / frontier / 编号问题 + `➡️` 推荐答案）提问；禁止纯卡片轮次。可查事实自己查，只把决策交用户。脱敏按 §2.3（凭据 / 密钥写 `<REDACTED>`，抓取产物只引承载信号的行）。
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

> `improve-codebase-architecture` 的扫描与 HTML 方法已吸收进本技能与 `scan-and-html.md`；需要原文对照时再读该技能。

### 流程总览

1. **Phase 1 扫描** — 按 `codebase-design` 审视架构 + 性能 / 资源，产出有证据的加深机会候选。
2. **Phase 2 HTML 报告** — 生成自包含 HTML 到 OS 临时目录并打开；正文给对照总表 + 推荐，grilling 轮次让用户选择要解决的候选与优先级。
3. **Phase 3 Matt 流程修复** — 对选中机会走 `ask-matt` 主流程（`grill-with-docs` → `implement` 或 `to-spec` / `to-tickets` / `implement-spec`；大改 / 迷雾 `wayfinder`）；实施驱动 `tdd`、以 `code-review` 收尾；完成后验证并取得进入审查批准。
4. **Phase 4 双轴审查循环** — Spec + Standards 双轴，覆盖仓库规约、判断项、气味基线、副作用与安全、预存问题、优化机会、死代码、冗余守卫、多余防御；沿用 root-cause-to-close P4 的快照 / 报告 / 门控机制，R1 → R2 循环到全部零问题。
5. **Phase 5 文档同步** — 按 `root-cause-to-close` P5 逐类表态、领域模型、三目录同步、`docs:index`。
6. **Phase 6 清理 + 总结** — 按 `root-cause-to-close` P6 清理、归档审查报告、提交、模板总结（含性能 / 资源证据摘要）。

每步满足 Exit criteria 再进下一步；触发 Red Flags 停回对应阶段。

## 1. Phase 1：扫描加深机会（架构 + 性能 + 资源）

**先读：** `references/scan-and-html.md`、`../improve-codebase-architecture/SKILL.md`（方法基线）、`../codebase-design/SKILL.md`（词汇）；`GLOSSARY.md`、`docs/adr/README.md`、`docs/agents/domain.md`、相关 `.agents/rules/` 与 `docs/knowledge-base/`。用 `codegraph-knowledge-graph` 查符号 / 调用链 / 影响面；字面量（文案、key、CSS 类、配置键）用 `grep`。

1. **定范围（YAGNI）：** 用户点名模块 / 子系统 / 痛点优先；否则 `git log --oneline` 回溯找热点文件 / 区域；热点分散再扩网。只审高杠杆 / 近期变动区域，不列理论重构。可派 fresh context 子代理走查（结构、耦合、测试难点），主代理核对证据。
2. **架构候选（严格用 `codebase-design` 词汇：module / interface / implementation / depth / seam / adapter / leverage / locality）：**
   - 理解一个概念要在多个小模块间跳转；接口复杂度≈实现的浅模块；为可测试性抽出的纯函数但真实缺陷在调用处；跨接缝泄漏 / 强耦合；难通过接口测试。
   - 对可疑项做 **deletion test**：删掉后复杂度被集中 = 候选，被转移 = pass-through。
   - 标依赖类别（`in-process` / `local-substitutable` / `ports & adapters` / `true external mock`）、接缝纪律（1 adapter = 假设，2 adapter = 真实；内部 / 外部接缝分开）、测试策略（replace, don't layer）。
3. **性能 / 资源候选（先测量后结论，详见 `scan-and-html.md` §4）：**
   - CPU / 主线程 / 事件循环：同步 I/O 或重计算阻塞（如 Tauri 同步命令）、不必要重渲染 / 大列表、过频定时器 / rAF / 轮询、重复解析 / 序列化、启动期工作。
   - 内存 / 资源生命周期：无界缓存 / 缓冲 / Map / Set、事件与 IPC 订阅 / 观察者 / 定时器未清理、object URL / DOM 残留、重复大 payload / base64、隐藏面板仍挂载、WebView / PTY / 子进程等原生资源未释放。
   - 磁盘 / 存储 / 启动 / 能耗：重复读写、SQLite N+1 / 缺索引 / 全表扫描、watcher / spawn 过频、冷启动 / bundle、隐藏或最小化仍运行、后台空闲耗电、渲染 / GPU 重绘。
   - **权衡：** 每个候选必须写性能 ↔ 资源取舍（延迟 / 吞吐 vs CPU / 内存 / 磁盘 / 能耗 / 复杂度），写明可能变差的方面与约束。
4. **候选卡（记进度文件 D1…Dn）：** 标题、文件 / module、Problem 一句话、Solution 一句话、Wins、Before/After 图意、强度 `Strong / Worth exploring / Speculative`、依赖类别（架构类）、性能 / 资源影响（基线 / 测量方法 / 预期方向；已测 vs 假设）、权衡 / 风险 / 工作量、测试接缝、ADR 冲突提示。证据来自读代码或实测。
5. **Exit criteria：** 范围内扫描完成；每个候选字段齐全并写入进度文件；有 Top recommendation 与理由；无未解释的高影响热点。

## 2. Phase 2：HTML 可视化报告 + 用户选择

1. 按 `references/scan-and-html.md` §6 生成**单个自包含 HTML** 到 OS 临时目录（`$env:TEMP` / `%TEMP%`，否则 `$TMPDIR` / `/tmp`，如 `<tmpdir>/architecture-deepening-<timestamp>.html`），**不写入仓库**；用系统命令打开（Windows `start <path>`、macOS `open`、Linux `xdg-open`）并告知绝对路径。
2. 报告包含：页头（仓库、日期、图例）、候选卡（强度 / 类型 / 依赖类别徽章、文件、Before/After 图、Problem/Solution、Wins、性能/资源与权衡、ADR callout）、Top recommendation 大卡 + 锚点链接；词汇严格按 `codebase-design`。
3. 正文先给完整对照总表（编号 / 候选 / 类型 / 强度 / 性能资源影响 / 权衡风险 / 工作量）+ 报告绝对路径 + Top recommendation；再按 §2.2 grilling 轮次让用户选择要解决的候选（全选 / 子集 / 优先级 / 暂不处理），结果写进度文件。**此时不先提具体接口方案**。
4. **Exit criteria：** HTML 已生成并打开；用户已选定候选（或明确停止）；选择结果写入进度文件。

## 3. Phase 3：Matt Pocock 流程解决选中项

按 `../root-cause-to-close/references/matt-flow.md`（`ask-matt` 主流程）执行，把选中的加深机会作为需求真源：

1. **澄清与设计（`grill-with-docs` = `grilling` + `domain-modeling`）：** 逐项确认 interface 形状、seam 位置、依赖类别 / adapter、测试接缝、性能 / 资源目标与权衡、ADR / 术语影响；术语和决策即时更新 `GLOSSARY.md` / `docs/adr/` 并写入进度文件。需要比较接口方案时按 `../codebase-design/DESIGN-IT-TWICE.md`（并行 3+ 子代理给截然不同接口 → 按 depth / locality / seam 对比 → 推荐），再由 grilling 定案。
2. **按规模选路线：**
   - 单会话：`implement`（同上下文）。
   - 多候选 / 多会话 / 宽重构：`to-spec`（确认接缝、发 GitHub issue 加 `ready-for-agent`）→ `to-tickets`（垂直 tracer bullet + blocking edges；宽重构用 expand–contract；先 prefactor）→ 逐票 `implement`（fresh context）或 `implement-spec`（任务图 frontier 并发 + 集成分支）。
   - 巨大 / 迷雾 / 超单会话或重大调整：`wayfinder` → 地图清晰后 `to-spec` → `to-tickets` → implement；实际很小直接 `implement`。
3. **实施纪律：**
   - `tdd`：在约定公共接缝先写行为测试，一次一红绿切片，期望值来自独立真源，mock 符合真实依赖契约；不把重构混进修复循环。
   - 测试放在加深后的 module interface；旧浅模块测试 / 包装按 `codebase-design`「replace, don't layer」删除；不留无用兼容 / 重复守卫（守未发布阶段约束）。
   - 守双端一致、i18n、分层、契约单写者、全量测试需批准；只修验证通过的问题，不顺手扩范围。
   - **性能 / 资源类必须记录改前 / 改后测量**（计时 harness / profiler / query plan / rAF 或 DOM 采样 / payload 大小 / 堆与资源计数 / 启动耗时，按事项适用）；无实测不宣称提升；收益不成立或代价过高就记录并回 grilling 重定方案。
4. **完成后验证 + 批准：** 逐项验证（受影响测试含删除性推演；UI 在真实浏览器 / WebView 读 `getComputedStyle` 亮暗两套；桌面专属分支走 e2e 或编号用户步骤；后端接口用 `serve:server` 现构建；日志无未解 ERROR；性能 / 资源复测证据），正文报告结果；按 `root-cause-to-close` P3→P4 门控等用户确认 / 批准，并在进度文件写 `- P3→P4 用户批准：是（YYYY-MM-DD）`（用户明确授权直接收尾写 `不需要`）。
5. **Exit criteria：** 所有选中机会已实现并验证；Matt 规格 / 工单 / 决策 / 接缝链接入进度文件；性能 / 资源改前改后证据齐全；P3→P4 批准标记已写。

## 4. Phase 4：双轴审查循环（直到零问题）

**先读：** `references/dual-axis-review.md` 与 `../root-cause-to-close/references/review-brief.md`。复用 root-cause-to-close P4 的快照 / 报告 / 门控脚本，每轮按 **Spec + Standards 双轴**覆盖全部维度，两轴分开汇报、互不抵消：

- **Spec 轴：** 选中加深机会 / 进度文件 / spec / 工单 / ADR 的缺失、部分实现、范围蔓延、实现错位；方案忠实度（module / interface / seam / adapter / 依赖类别 / 旧浅模块测试与包装删除）；性能 / 资源目标与权衡是否兑现或如实标假设；测试是否锁住接口行为。
- **Standards 轴：** 仓库规约 + 判断项（`review-judgements.md` 等）+ 气味基线（Fowler）+ 本仓专项 + 副作用与安全 + 预存问题 + 优化机会 + 死代码 + 冗余守卫 + 多余的防御（保留正当错误处理 / 系统边界校验 / 生产 warn-error 日志）。

**循环机制（顺序门控，不可跳过）：**
- 定点 = 本次技能开始时的 HEAD（记进度文件）。每轮生成最新完整快照：
  `node adlo/scripts/review-snapshot.mjs --phase r1|r2 --rev <N> --base <start-sha> --progress <progress.md> --scopes <json|file>`
  先按 `review-brief.md` §1 处理 scope 归属、`claims-ack` / `tests-ack`；报告用 `pnpm --dir adlo run review:report -- create <path> --scope <scope> --phase <r1|r2> --rev <N>` 建骨架；子代理只读快照 / 源码、只写报告（只有只读代理时可返回完整报告由主代理落盘）；crafted context，不给会话历史；不自审 diff 替代派发。
- 每个 scope 每轮同时覆盖两轴（可拆 Spec / Standards 并行子代理，但合并为一份 `<scope>-<phase>-rev<N>-report.md`）；finding 标 `轴：Standards / Spec`，结论行仍单处 `- 需修复项：N`。
- **R1 双轴循环：** 并行派发各 scope → 主代理逐项验证 finding（`receiving-code-review`：先验证再修、不明确先澄清、有据 pushback、不表演式认同、与用户决策冲突先问、YAGNI 检查；默认全修，Critical/High 先修，low 可同轮批量）→ 修复 → rev 递增重生成快照 → 复审有变化 scope；直到所有 scope R1 零问题。通过后跑 `node adlo/scripts/check-review-gate.mjs --phase r2 --progress <progress.md>` 才可进 R2。
- **R2 双轴清理循环：** 重点死代码、冗余守卫、多余防御、旧浅模块测试 / 包装残留、应删 / 降级诊断日志、残余优化；Spec 轴确认清理未偏离目标与权衡；循环到所有 scope R2 零问题。通过后跑 `node adlo/scripts/check-review-gate.mjs --phase exit --progress <progress.md>`。
- 中间轮只跑 `pnpm --dir adlo/frontend run check:review`；仅当本轮全 scope 零问题、准备进 R2 / 退出 P4 的最终快照前才跑完整 `pnpm --dir adlo/frontend run check:changed` 与 `pnpm --dir adlo run check:rust:changed`；全量测试仍需用户批准。
- 文档漂移写 P5 待办台账，不进需修复项；同一问题 3 轮未解或需重大架构改动 → 停并报告用户，按 Phase 3 / `matt-flow.md` 回 Matt 流程，完成后重跑验证并从新 rev 进双轴审查。
- **Exit criteria：** `check-review-gate --phase exit` OK（R1 / R2 最新全部零问题且报告合法）；最终改动后的验证（含性能 / 资源复测）已在新快照上重跑并记录；无未关闭需修复项。

## 5. Phase 5：文档同步（按 root-cause-to-close P5）

读 `../root-cause-to-close/SKILL.md` 的 **P5** 并逐步执行（唯一真源，不重抄十类表）：十类逐项表态「需要 / 无需 + 理由」记进度文件；涉及术语 / ADR 必须调用 `domain-modeling`；规则 / 技能三目录同步与哈希校验；`docs:index` 更新归档；同步 `AGENTS.md` / `CONTEXT.md` / 架构文档 / 设计运维 / 知识库 / 根文档 / 工程基线。本技能额外：
- 加深决策、interface / seam / adapter 选择与性能 / 资源权衡写入对应 `docs/architecture/`、`docs/knowledge-base/`、ADR 或 `GLOSSARY.md`，不留在 Temp HTML 或对话里。
- 性能 / 资源测量结论（命令、环境、数字）写入进度文件并同步到对应文档；HTML 报告路径记进度文件。
- **Exit criteria：** 十类逐项表态、更新文件列出、三目录哈希一致、索引已登记、关键决策与性能证据已同步。

## 6. Phase 6：清理 + 总结（按 root-cause-to-close P6）

读 `../root-cause-to-close/SKILL.md` 的 **P6** 并逐步执行（唯一真源）：
- 顺序铁律：最终门禁 / 测试通过后再清理；门禁返工产生新改动先重建快照并重跑双轴审查。
- 清理日志 / 临时产物 / `[DBG-]` / `.playwright-cli/` 等；用 `node adlo/scripts/archive-review-reports.mjs --progress <progress.md> --cleanup` 归档 R1/R2 最新报告并过 P6 归档门；OS Temp 下的 HTML 报告默认清理（用户要求保留则记路径与理由）。
- 提交按 P6（`type(scope): summary`，不 push，不绕过 pre-commit）；总结只读进度文件，沿用 root-cause 模板并把「审查」写为「双轴审查 R1 x 轮 + R2 y 轮零问题」，明确「性能资源」行（改前→改后证据与环境）。
- **Exit criteria：** P6 清理清单全部勾选、报告归档门通过、提交完成、总结表已输出。

## Red Flags（出现任一即停，回到对应阶段）

| 症状 | 回到 |
| --- | --- |
| 未定范围 / 未读代码与 ADR 就列加深机会；把理论重构当候选；候选缺证据 / 性能 / 资源 / 权衡 | Phase 1 |
| 候选或报告缺文件路径、前后图、强度，或编造性能数字；把假设写成实测 | Phase 1–2 |
| HTML 写进仓库 / 污染工作树；只弹卡片不给完整正文与对照总表；用户未选就动手 | Phase 2 |
| 加深机会直接改代码不走 Matt 流程；不走 grilling 定接口 / 接缝 / 权衡；未比较接口方案就定 | Phase 3 |
| 性能 / 资源改动没有改前 / 改后测量；用「应该更快」代替证据；忽略资源 / 复杂度代价 | Phase 3 |
| 只叠新接口测试不删旧浅模块测试 / 包装；跳过 tdd 红绿；mock 漂移 / 同义反复 | Phase 3 |
| 单轴审查 / 只审一次 / 自判干净跳过复审 / 跳 R2 / 未跑 `check-review-gate`；子代理改源码 / 看旧快照 / 自审替代 | Phase 4 |
| 审查反馈未验证就修 / 表演式认同 / 不明确项边猜边修 / 与用户决策冲突不请示；文档问题混进需修复项 | Phase 4 |
| 跳过 P5 十类表态 / 领域模型强制调用 / 三目录同步 / 文档索引 | Phase 5 |
| 先清理后门禁；未归档审查报告就删快照；提交前未确认最终证据；总结凭记忆 | Phase 6 |
| 展示命令 / 输出 / 产物未脱敏；破坏性 git / 清理操作未确认 | 全程 |

## 相关技能与规则

- `improve-codebase-architecture`、`codebase-design`（`DEEPENING.md`、`DESIGN-IT-TWICE.md`）— 扫描、深模块词汇、依赖类别、接缝纪律、接口双设计
- `ask-matt`、`grill-with-docs`、`grilling`、`domain-modeling`、`to-spec`、`to-tickets`、`implement`、`implement-spec`、`wayfinder`、`prototype`、`handoff`、`retro`、`tdd`、`code-review` — Matt 流程与实施 / 审查
- `root-cause-to-close`（`references/matt-flow.md`、`references/review-brief.md`、§2.2/§2.3、P5/P6）— 进度与提问协议、审查框架、收尾唯一真源
- 规则：`review-judgements`、`mandatory-testing`、`quality-gates`、`dev-rules`、`parallel-branch-development`、`codegraph-knowledge-graph`
- 验证：`ui-probe.mjs`、`playwright-cli`、`desktop-e2e-wdio`；外部调研：`research`
