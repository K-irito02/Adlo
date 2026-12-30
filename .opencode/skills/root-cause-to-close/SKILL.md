---
name: root-cause-to-close
description: Use when a bug, failing or flaky test, regression, or performance problem needs root-cause investigation before any fix, or when closing out finished work (R1/R2 review, doc sync, cleanup). New features/requirements and large or foggy changes start with the Matt Pocock flow (`ask-matt`: grill-with-docs → to-spec/to-tickets → implement), then this skill runs P3–P6. Also triggers on 排查 / 根因 / 回归 / 偶发 / 收尾 / 审查 / 清理. Not for trivial edits.
agent_created: true
---

# Root Cause to Close（根因排查 → 收尾归档全生命周期）

> **一句话：** 先证明根因，再改代码；改完用日志/测试证明有效；收尾走 R1/R2 审查、文档同步、清理。
>
> **任务路由：** Bug / 回归 / 性能 / 结构修正 → 本技能 P0–P6；新功能 / 新需求 / 重大庞大改动 → 先走 Matt Pocock 流程（`ask-matt`，浓缩版见 `references/matt-flow.md`），再回本技能 P3–P6。不再使用 Superpowers `brainstorming`。
>
> **视觉选型路由：** 用户可见的视觉/布局存在多种方向、需要用户先挑方案时，P2 前先调用 `prototype` 技能产出 3–5 套可切换活原型（用真实 app 外壳/代表性密度承载，含明暗主题与必要交互演示），用户选定后再实现；文字选项只用于非视觉架构决策。选型结果写入进度文件与对应 `prototype/README.md`。
>
> **真相优先级：** 当前代码 / 命令输出 > 进度文件 > 本技能 > 记忆。
>
> **文档基准：** 本技能所有 `docs/...` 以仓库根（`adlo/` 的父目录）为基准；`adlo/docs/` 不另建目录。命令基准：`git` 在仓库根；`pnpm` / `cargo` 在 `adlo/` 下执行。不确定 cwd 时在仓库根用 `pnpm run adlo -- <adlo-script>`（或 `-- cargo ...`），由根包装自动切到 `adlo/`。
>
> **现行命令（Rune 迁移后）**：日常静态门禁 `check:fast` / `check:repo`，脚本测试 `test:scripts`，Rust 定向/全量测试 `cargo test -p <crate>` / `cargo test --workspace`（全量需批准），桌面无头回归 `e2e:rune`；旧 `check:changed` / `check:review:since` / `test:one` / `dev:tauri` / `dev:preview` 已随 Tauri/React 移除，下文的历史 P4 流程表述按此等价替换。

## 0. 章节路由

| 我在做什么                                         | 去                                    |
| -------------------------------------------------- | ------------------------------------- |
| 判断该不该用本技能、是需求还是问题                 | §1 范围与原则                         |
| 新功能 / 新需求 / 重大 / 庞大改动                  | §1 路由 → `references/matt-flow.md`   |
| 建进度文件、grilling 提问、处理脱敏/日志/埋点/测试 | §2 通用协议                           |
| 还没定位根因                                       | P0 → `references/p0-investigation.md` |
| 根因已确认 / 未确认                                | P1                                    |
| 写失败测试、改代码、加验证日志                     | P2                                    |
| 触发验证、读日志、决定是否通过                     | P3                                    |
| 用户已批准收尾，开始审查                           | P4 → `references/p4-workflow.md`      |
| 同步规则 / 技能 / 术语 / 文档                      | P5 → `references/p5-docs-sync.md`     |
| 清理临时产物、提交、总结                           | P6 → `references/p6-cleanup.md`       |
| 出现违规征兆                                       | Red Flags                             |

**参考文件（按需加载）：**

| 文件                                      | 内容                                                                   | 何时读                     |
| ----------------------------------------- | ---------------------------------------------------------------------- | -------------------------- |
| `references/matt-flow.md`                 | 新功能 / 重大改动的 Matt Pocock 流程路由（`ask-matt` 浓缩）            | 判定需求 / 大改、衔接 Matt |
| `references/p0-investigation.md`          | P0 根因调查步骤：紧反馈环、多组件取证、排序假设、外部调研              | 进入 P0 前                 |
| `references/p4-workflow.md`               | P4 主代理流程：前置检查、快照、4c 顺序审查、4d 验证、4e 修复循环与退出 | 用户批准进入 P4 时         |
| `references/p5-docs-sync.md`              | P5 十类文档检查表、领域模型判定与强制调用、退出条件                    | 进入 P5 时                 |
| `references/p6-cleanup.md`                | P6 清理清单与 Node 清理脚本、提交规则、总结模板与退出条件              | 进入 P6 时                 |
| `references/red-flags.md`                 | Red Flags 速查表：违规征兆与回退阶段                                   | 出现违规征兆时             |
| `references/review-brief.md`              | P4 审查唯一契约（规约、气味基线、强制项、报告契约）                    | P4 派发前                  |
| `references/field-notes.md`               | 本仓实测依据、反例与代价                                               | 需要理解「为什么」时       |
| `references/playwright-cli-experience.md` | 浏览器自动化经验                                                       | 用 `playwright-cli` 时     |

> 流程中另引用 `docs/development/logs.md` §1（日志启动）与 `docs/root-cause-to-close/_template.md`（进度模板），按对应步骤读取；先读指针段落，需要细节再读全文。

## 1. 范围与原则

### 1.1 适用范围

| 类型               | 特征                                            | 走法                                                                                                               |
| ------------------ | ----------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| 解决 / 优化 / 修正 | Bug、测试失败、回归、偶发、性能、结构或行为修正 | 本技能 P0–P6                                                                                                       |
| 收尾               | 本轮工作完成、准备结束会话                      | 从 P4 进；已有结论复用，不重做                                                                                     |
| 新功能 / 新需求    | 新功能、新组件、产品行为变更                    | 先记进度文件，走 Matt 主流程（`grill-with-docs` → …，见 `references/matt-flow.md`）；本技能管 P3–P6                |
| 重大 / 庞大改动    | 超出单会话、方向不明、架构级重构或调整          | 走 Matt 流程（`wayfinder` 或 `improve-codebase-architecture` → …，见 `references/matt-flow.md`），再回本技能 P3–P6 |
| 混合               | 需求 / 大改 + 附带问题                          | 同一进度文件记录两类；Matt 规格/工单覆盖附带问题；问题类走 P0–P3，审查与文档同步统一覆盖                           |
| 不确定             | 无法判定                                        | 按 §2.2 的 grilling 轮次问用户，再开工                                                                             |

**判定口径：** 要新增能力或有意改变产品行为 → Matt 流程；现有行为不对 / 坏了 → P0–P6；拿不准先按 §2.2 问用户。需求 / 大改进入本技能前，Matt 流程的规格、工单、决策与测试接缝必须已落进度文件；不跳过本技能 P3→P4 批准与 P4 顺序门控。混合任务使用 Matt 流程时，其规格与工单必须同时覆盖附带问题类事项。

**单一主线：** 同一会话只走一条主线、只建一套进度文件，不并行启动与本技能重叠的根因/收尾流程。不要在每次编辑后触发收尾；编辑后只做分级测试（§2.6）。

### 1.2 核心原则

1. **先证明根因，再改代码。** P0 未完成时不进入 P1/P2。
2. **进度文件是唯一真实来源。** 决策、证据、数字当场落盘，不靠记忆。
3. **发现默认都要修，修前先验证真实性。** 误报 / 有据保留要记理由。
4. **决策先正文、后 grilling 轮次。** 见 §2.2；阶段门控见 P3→P4。

### 1.3 预检（进入 P0 前）

1. **分类** — 按 §1.1 判定类型；不确定先问。
2. **探索（只读，不修复）** — 先读错误 / 日志与用户产物；对每个拟改动域先调用顶层直接工具 `codegraph_explore({ query, maxFiles: 3 })`（插件 `.opencode/plugins/codegraph-explore/`；CLI 兜底 `pnpm --dir adlo run codegraph:explore -- "<query>"`；返回源码视作已读，不再逐文件重读，图不可用时回退 `read`/`grep` 并在进度文件记录原因），不够时再用精确符号名追加查询；然后读相关配置与 `git log --oneline -20`。
3. **复述并等待确认** — 向用户确认三句话：问题 / 任务是什么、涉及哪片代码、计划按什么方向排查；用户确认后才进 P0（需求 / 重大改动类型先记进度文件，确认方向后按 §1.1 进入 Matt 流程）。混合任务：Matt 规格 / 工单必须同时覆盖附带的问题类事项。

**Exit criteria：** 类型已定、代码区域已定位、用户已同意方向、引用用户产物（日志 / 抓包 / 截图）的脱敏已完成、进度文件已建好并列出全部事项（所有类型都必须在进入 P0 / Matt 流程前建好）。

## 2. 通用协议（贯穿全程）

### 2.1 进度文件（唯一真实来源）

- **位置：** `docs/root-cause-to-close/YYYY-MM/progress-YYYY-MM-DD-HHmmss.md`；模板 `docs/root-cause-to-close/_template.md`。
- **状态：** `待处理 → 进行中 → 待用户确认 → 已完成`。自动化 / 日志通过只到 `待用户确认`；`已完成` 只在用户确认已解决后标记。
- **时机：** 开工前列出全部事项（含中途新增）；进入 P0 置 `进行中`；每阶段 / Step 完成**立即**写结论、证据、决策理由、下一步；上下文压缩前确认已落盘；P6 前通读确认状态。用户提新任务立即追加 `待处理` 并告知；重排优先级则旧事项备注「已暂停 — 重排至 [新事项]」。
- **只留一份当前状态：** 每轮用 `check:fast` / `check:repo` 与测试输出校对数字；旧轮结论压成一行（状态 + 最新计数 + 验证出处），新结论原地替换旧文案，不新增平行小节。
- **数字：** 测试数、行数、轮次、条数必须来自命令输出或重新计数。循环期引用失败数时同时写当时用例总数（如 `4 failed | 23 passed`（当时 27 条））。证据数字只在最终门禁跑完后粘贴一次；先填预期值再改会让计数漂移。提交数写 `git log --oneline <base>..HEAD`，不写总数。
- **子代理报告：** 命名与报告契约见 `references/review-brief.md` §6；返回消息只给路径 + ≤5 行摘要 + `需修复项：N`。主代理收到后：先运行 `pnpm --dir adlo run review:report -- check <报告路径>` 验证物证，再正文转写关键信息 + 正文索引报告路径（缺一不可）。

### 2.2 用户提问与确认（正文先输出，问题走 grilling 轮次）

**铁律：** 任何需要用户拍板 / 知晓的提示，都先用正文完整输出分析或报告，再按 `grilling` 的轮次格式提问；卡片只承载本轮决策，不承载分析。只弹卡片、正文没有实质内容 = 违规。纯状态汇报可不提问；一旦需要用户回应，就按 grilling 轮次提问。

**grilling 轮次（所有决策 / 多方案 / 调研 / 门控 / 进度关卡都用）：**

1. **建设计树** — 把待定事项拆成决策树；只把「前置已定」的决策放进本轮 frontier（frontier = 现在就能问、不必猜未答答案的问题）。
2. **一轮问完 frontier** — 每个问题编号，写成「是 / 否即接受推荐」的形式，并给出 `➡️` 推荐答案；一轮覆盖整个 frontier。
3. **等回答再重算** — 用户回答后，已定决策推出新 frontier；把已定决策（含理由）写入进度文件，依赖本轮未定答案的问题放到下一轮，不提前问。用户两个方案都不接受 → 视为新决策树，回第 1 步重开一轮，不自行折中。
4. **事实自己查** — 文件、代码、命令、日志、外部资料用读取 / 搜索 / 子代理查，不把可查的事实变成问题；只把决策交给用户。
5. **共识前不动手** — 用户确认达成共识（或明确批准）前，不实施有副作用的改动。

**正文（先发）：**

- **决策 / 多方案 / 调研：** 对比总表 → 逐套专业讲述 + 一句话类比 + 优点 / 缺点 / 注意事项（不美化、不省略）+ 来源链接（外部调研时；纯内部代码方案可省略）+ 推荐项；调研类另附来源原文要点与适配结论（技术栈、双端一致、治理约束、许可维护、复杂度）。
- **报告 / 门控 / 升级：** 逐条写全结果、证据、每轮尝试与结论，不压缩成选项文案。

**卡片（后发）：** 只放本轮 frontier 的短决策（2–4 个选项）；卡片的具体字段按当前环境的提问工具，没有卡片工具时直接用正文提问。单个问题有明确选项时直接列该问题的选项（如 A / B / 先讨论）；多个问题且卡片工具支持多问时逐题收集，否则用「全部按推荐 / 部分调整（正文回复）/ 先讨论」三项。先单独发完整正文消息，确认发出后再发卡片工具调用；纯工具轮次（无正文、只弹卡片）视为违规。

**轮次格式：**

```text
❓ **Q1** - **<问题标题>**：<问题正文，可含多个选项>

➡️ <推荐答案>

---

❓ **Q2** - **<问题标题>**：<问题正文>

➡️ <推荐答案>
```

> 编号在本轮内有效；跨轮引用写「上一轮 Q1」或「R2-Q1」，避免多轮后编号重复造成歧义。

### 2.3 脱敏红线

- 密钥 / token / 凭据一律写 `<REDACTED>`；凭据走环境变量，不进正文与进度文件。只写「已将 <字段名> 替换为 `<REDACTED>`」；不复述原文做对照 / 举例。
- 抓取产物（HAR、日志转储、core dump、截图录像）只引用承载信号的行，先确认无敏感信息，不贴全文。
- 脱敏后仍不足以诊断时，向用户索取：(a) 可复现环境访问权限；(b) 脱敏产物；(c) 临时生产埋点许可。信息不足时先索取，不猜进 P0。

### 2.4 日志协议

看 `.adl-logs/` 等被 `.gitignore` 排除的日志，用 `pnpm --dir adlo run log:tail -- --file <绝对路径> [--grep <regex>] [--tail 80]`；搜索工具遵循 `.gitignore`，会漏掉它们。逐项检查，缺项跳过；`multi` 会话文件按 `LastWriteTime` 取最新；同名覆盖文件直接读。`log-tail` 默认把每条命中行限制为 800 个字符并保留头尾，避免超长 URL / JSON 撑爆上下文；需要完整单行时显式提高 `--max-line-chars`，不要用无界读取代替。

| 检查项              | 路径                                                                                  |
| ------------------- | ------------------------------------------------------------------------------------- |
| 桌面壳 + 浏览器前端 | `<仓库根>/.adl-logs/terminal-logs*.txt`、`debug-logs*.txt`、`debug-logs-browser*.txt` |
| 后端引擎            | `<仓库根>/adlo/.adl-logs/adl-server-logs*.txt`                                        |
| 本地运行 / 诊断     | `<仓库根>/adlo/.run-logs/`、`/diagnostic-logs/`                                       |
| 发布态              | `<数据根>/logs/`（无 `.adl-logs`）                                                    |

**判读：** ERROR（崩溃堆栈 / IPC 失败等功能错误）必须修或记录；WARN 评估；INFO / DEBUG 忽略。**完成条件：无未解 ERROR。**

### 2.5 调试埋点触发（加完必须触发一次）

加了日志 / 埋点必须产生一次日志再下结论；「加完即认为生效」不算验证。

1. **按手册启动：** 读 `docs/development/logs.md` §1，用 CLI/env 加日志：设置 `$env:ADL_LOG_LEVEL='trace'`、`$env:ADL_CLI_LOG_MODE='multi'` 后运行 `pnpm run dev`（`run-rune-surface.mjs` 启动隔离 `adl-server` + `adlo-rune`；也可直接传 `pnpm run dev:web -- --log-level debug --log-mode multi --keep-logs`），或直接以 `--log-level trace --terminal-log-mode multi` 启动 `adl-server` 并手动设置 `ADL_SERVER_URL`。设过 `RUST_LOG` 先 unset（硬顶）。启动后先断言 `[rune-dev] mode=/instance=/data=/logs=/server=`（`dev:web`/`dev:both` 另有 `web=`）与日志中的 `[ADL-LOG]` / `[ADL-CLI]` 行（session-only，重启即失效）；不同工作树/每次运行的日志目录与端口互相隔离。
2. **触发（二选一）：**
   - A. 有自动化能力（优先环境内置 browser 工具，否则 `playwright-cli`；见 `references/playwright-cli-experience.md`）→ 自己驱动，复现后读最新日志断言。
   - B. 无能力 → 用户当「手」：给编号步骤（启动模式 → 打开地址 / 窗口 → 点击 → 看什么）并声明预期日志文件与标记；等用户回复「操作完成」后再读日志。
3. **记录：** 进度文件记「本次用 A / B 触发」。

**「UI 动了」≠「日志写了」：两者都要断言。**

### 2.6 测试协议（分级执行）

- **定位范围：** `git diff --name-only` → Rust 按 crate/包（`cargo test -p <crate>`，Rune 模型 `cargo test -p adlo-rune --lib`）、脚本按 `adlo/scripts/*.test.mjs`（`pnpm --dir adlo run test:scripts` 或 `node --test` 单文件）；保持 clippy 与 `cargo check` 通过。
- **默认只跑受影响部分：** 修复后、每轮审查后、收尾均同。全量（`cargo test --workspace` / `check:all`）仅在变更面广或分级已通过需兜底时、经用户同意后跑。
- **先单后全：** 迭代期与 P3 只跑受影响单文件/crate；完整 `check:repo` + `test:scripts` 只在 P4 退出前与 P6 提交前（文档同步后）各跑一次；`check:all`（全量）需用户批准。
- **仅文档增量 / 已提交后只改文档：** 纯文档改动跑 `pnpm --dir adlo run check:repo`（docs-links / doc-source-paths / docs-index / readme-parity / skills 等）与 `check:stale-terms` 即可，不重跑 Rust 全量测试；进度文件记录上一轮含测试门禁的时间/提交。
- **新用例先红后绿**（`tdd`）：写用例后先确认它按预期原因失败（RED），再改实现变绿；不先写一排测试再实现。**回归用例交付前做删除性推演：** 用 `pnpm --dir adlo run review:red-proof -- --test <test-file> --revert <source-file>`（或 `--revert-hunk <file>:<hunk|start-end>`）在隔离临时副本中回退选中文件/差异 hunk 跑单用例，确认输出 `PASS` 且原因是真实失败断言（`Tests no tests` / 依赖解析失败等收集错误不算 RED）并记录实际回退行范围；活工作树不会被修改。进度文件记「回退后：<用例名> 变红」。只有实跑过回退证据才算回归保护；没有就按未验证处理。
- **工具失败：** 只修工具报告的问题；自动修复引入新变更则重跑类型检查；3 次不通过 → 停并报告等指示。
- **flaky：** 疑似用例连跑 5 次，≤2 败视为 flaky（验收排除并记录），>2 败视为真失败。

## P0：根因调查（修复前必须完成全部适用步骤）

> **进入 P0 前读 `references/p0-investigation.md`**：读错误信息 → 建紧反馈环（变红能力 / 确定性 / 秒级 / 可无人值守）→ 查近期变更 → 多组件取证 → 数据流追踪 → 模式分析 → 列 3–5 个排序假设逐个验证 → 触发时外部调研。反馈环未成环不进 P1。

**Exit criteria：** 能说出候选根因及证据链，或已穷尽手段并记录每条路为何走不通（进 P1 路径 B）。

## P1：定径

- **路径 A（根因已确认，需全满足）：** 能解释确切机制；能从触发点追到表象；改根因可修且无副作用 → P2A。
- **路径 B（未确认，需全满足才可判）：** 先排除「调查不完整」这一常见原因（「无根因」很罕见）；三条全满足 → P2B：(a) 已穷尽 P0 全部手段（含外部调研）；(b) 属环境 / 第三方无升级路径 / 不可修复外部因素；(c) 已记录调查过程与排除理由。任一条不满足 → 回 P0。

## P2：修复

### P2A：直接修复（已知根因）

1. **先写失败测试并做红绿垂直切片**（`tdd`）：一次一个切片——测试→看它因正确原因失败（RED）→最小实现（GREEN）；不先写一排测试，不把重构混进修复循环（重构留 P4 或独立任务）。
   - **接缝：** 测试走公共入口 / 调用现场真实链路（最高可用公共接缝，来源须是 `tdd` 与 `codebase-design` 的接缝语言）；写测试前在进度文件记「接缝 + 抓什么/漏什么 + 期望值独立真源」。
   - **多调用点：** 共享谓词 / 参数 / 行为跨多个调用点时，每个调用点保留可删除性推演的断言（可用共享表驱动用例），不只测一处。
   - **独立真值：** 期望值来自已知字面量 / 规格 / 实算样例，不按实现同样方式计算（同义反复）；mock 行为来自真实依赖契约 / 录制响应 / 类型，造真实世界不会发生的返回或错误即 mock 漂移。
   - **正确接缝才建测试：** 接缝太浅（单调用者、私有方法 / 内部字段唯一断言）不建假信心用例，记为架构发现（写入进度文件）；若因此无法锁定回归且需要大改架构，按 §1.1 走 Matt 流程。无自动化条件则用一次性复现脚本。
2. **在源头一次只改一处**（最小修复），不顺手改进；重构留 P4 / 独立任务。
3. **搜同类根因模式并一并处理**；替换旧门控/流程语义，或调整展示上限/过滤条件/托管环境策略时，全仓回扫旧术语的代码注释、i18n 帮助文案、测试标题/夹具与 ADR/GLOSSARY（含未进 diff 调用方；文档类漂移记 P5 台账）；语义翻转时把旧措辞登记到 `adlo/scripts/check-stale-terms.mjs` 的 `STALE_TERMS`（代码树自动拦截），并在进入 P3 前运行 `pnpm --dir adlo run check-stale-terms -- --grep "<旧行为短语>"` 确认全仓代码树零命中（退出码 0）并记入进度文件。
4. **加验证日志**（进出、转换前后值、错误路径、依赖假设），加完必须触发一次（见 §2.5）。临时日志用 `[DBG-xxxx]`；`check-source-hygiene` 会拦截未豁免的 debug-tag——诊断期在该行尾加 `hygiene-allow`，P6 仍按前缀清零；Rune 原生壳无 console 收集器，用 tracing/`eprintln` 或日志文件输出。
5. **先跑秒级前置再进 P3：** `pnpm --dir adlo run check:fast`（comment-claims / rune-i18n / dead-code / Rust pub docs / script lint）与 `cargo fmt --all -- --check`，通过后记进度文件 → P3。避免把注释断言、死导出或格式问题拖到耗时更长的门禁才暴露。

**Exit criteria：** 失败测试已建并看过 RED（或已按接缝规则记为架构发现）**且**源头单点改动完成 **且**同类根因已扫 **且**验证日志已加并触发。

**失败迭代：** 第 1–2 次回 P0 或补外部调研；第 3 次起**停止**并质疑架构（每次修爆新位置 / 需大规模重构 / 修一处坏一处 → 与用户讨论，配合外部调研做架构评估）。若评估结论属重大 / 庞大改动或方向不明，停止打补丁，按 §1.1 走 Matt 流程（`improve-codebase-architecture` / `wayfinder` → `grill-with-docs` → `to-spec` → `to-tickets` → `implement` / `implement-spec`），完成后回 P3–P6。

### P2B：预防性措施（无根因）

按六维评估候选（覆盖范围 / 复杂度 / 副作用 / 可维护性 / 误判风险 / 可逆性）→ 按 §2.2 走 grilling 轮次 → 实施并记录 → P3。源头修复优先；防御性校验只放系统边界，且必须真实有效（根因修后多余防御会被 R2 清理）。

**Exit criteria：** 候选已按六维评估、用户已选定、改动已记入进度文件。

## P3：验证

**证据铁律：** 宣告通过必须引用本轮刚跑的命令 + 输出（含退出码 / 计数）；旧输出、子代理口头「已通过」、局部检查都不算。

1. **补日志与秒级前置**（P2A 已加则跳过）：格式 `[时间戳] [级别] [组件::函数] 消息 — 键=值`；DEBUG 路径追踪 / INFO 状态转换 / WARN 预期异常 / ERROR 意外失败。若尚未跑过 `check:fast` / `cargo fmt --all -- --check`，先补跑再进入触发验证。
2. **触发验证：** 有自动化能力则自己驱动（§2.5）；否则用户当「手」（编号步骤，等「操作完成」再读日志）；**不预告成功**；记进度文件。修复后重跑 P0 原始（未最小化）反馈环，确认用户原症状消失。
   - **后端接口**（不起桌面壳）：`pnpm --dir adlo run serve:server`——启动独立 `adl-server`（临时数据目录）并打印地址；用当前构建的二进制，不手跑旧二进制。
   - **Rune UI / 主题：** 用无头场景 `adlo-rune --scene <scene> --tree <json> --snap <png>` 核对结构与文案，亮暗主题由 `theme.rs` token 覆盖；真实窗口视觉与交互交用户按编号步骤确认，日志/端点状态写入进度文件。
   - **进程 / 环境：** 用真实子进程或终端验证最终二进制 / 最终快照；纯函数单测不能替代。
   - **桌面专属分支**（CEF 浏览器 / 原生对话框 / 系统媒体会话 / 仅桌面可见）：二选一并在进度文件记录：① `pnpm --dir adlo run e2e:rune` + 针对性的 `cargo test -p adlo-rune --lib` / `--cef-smoke`；② 编号用户手动步骤并以用户回复为准。Rune 单测与 Web 降级路径不能证明桌面端行为。
3. **日志分析**（只取最新）：预期条目在 → 生效；错误条目 → 边界缺口；条目缺失 → 路径未触发；意外模式 → 假设错。
4. **分流：**
   - 通过（日志 + 触发方双确认）→ 状态置 `待用户确认`；`已完成` 只在用户确认后标记。停下走 P3→P4 门控。
   - 部分有效 → 回 P2 补缺口并记录。
   - 无效 / 回归 → 记录后按 方案 → 代码 → 方法 → 架构 逐层排查。
   - 用户说没解决 → 记「用户报告无效」进失败迭代（最多 3 轮；到第 4 轮直接升级报告）。
   - 用户报视觉差异但自动化无法复现 → 先索要截图 / 录屏 + 精确步骤（注明 Rune 桌面还是 Web 模式），确认前不改设计数值试探；「未复现」与「已修复」分开记录。

### P3→P4 门控（用户批准后才进 P4）

P3 自动化通过后必须停下，按 §2.2 用 grilling 轮次报告验证结果并提问，等用户亲自测试（用户可明示免测并授权，视为批准）。获准后**必须在进度文件写入**：`- P3→P4 用户批准：是（YYYY-MM-DD）`；用户明确授权直接收尾时写 `不需要（用户已明确授权直接收尾）`。没有该标记，`review-snapshot.mjs --phase r1 --rev 1` 与 `check-review-gate.mjs --phase r1` 会拒绝。需求 / 重大改动从 Matt 流程进入本技能后，同样在用户确认 / 批准后写入该标记，不跳过门控。

**两种确认分开记录：**

- **(a) 确认已解决：** 用户说「解决了 / 搞定了」→ 标记 `已完成` + 时间戳。
- **(b) 批准进入收尾：** 用户明确同意（「可以进收尾 / 进 P4 / 批准 / 可以」）→ 可进 P4。`不需要` 只用于用户明确说「直接收尾 / 免 P4 / 跳过审查」；「可以进收尾」按 (b) 处理。
- 同一句可同时满足两者；只得到 (a) 时仍须等明确批准。模糊词（「好了」「应该行」）二次确认一次，且二次确认后仍需用户给出明确的 (b) 批准句（「可以进收尾 / 进 P4 / 批准 / 可以」）；第二次「好了」不算批准。取得 (a) / (b) 后读进度文件做进度关卡：有未完成事项逐项问用户（正文逐项写，可与批准合并为同一轮 grilling）。

## P4：审查引擎

> **进入 P4 时读 `references/p4-workflow.md`**（4a 前置检查、4b 快照、4c 顺序门控、4d 验证、4e 修复循环完整流程）；`references/review-brief.md` 是 R1/R2 审查唯一契约（规约、气味基线、强制项、报告契约）。

- **范围边界：** P4 只修**代码与代码内注释**；`GLOSSARY.md`、`docs/**`、`.agents|.opencode|.trae/**` 等文档工件留 P5（或只作需求真源）。P4 发现的文档过期当场写进进度文件 P5 待办台账（文件:行 + 修法 + 来源 F#；审查报告统一用独占行 `- P5 台账：…` 标注，`check-review-gate --phase exit` 会校验进度表非空），不送进下一轮快照。
- **顺序门控（铁律）：** R1（正确性，双轴 Spec + Standards）达到本轮零问题后才进 R2（清理）；两轮各自循环到子代理报告「需修复项：0」，自判/改动小/跳过派发均不算通过。派发 R2 前跑 `node adlo/scripts/check-review-gate.mjs --phase r2`，进入 P5 前跑 `--phase exit`。**exit 成功并记入进度前不得启动 P5 文档同步或修改文档 / README / 治理文件**（会改动快照覆盖文件使 exit stale）。每 2 个 review rev 或阶段切换用 `pnpm --dir adlo run review:handoff -- --progress <progress.md> --dir <out> --phase <phase> --rev <N> --write` 落盘 handoff 后切会话。
- **每轮循环：** `审查 → 4d 逐项验证（默认修；误报/有据保留记理由）→ 4e 修复 → rev 递增并重生成最新快照 → 同范围复审`；可用 `review-snapshot.mjs --phase r1|r2 --rev <N>` 一键快照，每轮生成快照前跑 `check:fast`（静态），仅收尾候选轮跑完整 `check:repo`（必要时 `check:all` 获批）。
- **Exit criteria：** 已批准收尾（P3→P4 门控通过或已授权直进）且 R1 零问题且 R2 零问题且分级测试通过。**最终状态证据：** 最后一次端到端 / 视觉验证后若又改代码，必须在最终快照上重跑对应验证并记录命令与时间。

## P5：文档同步（强制检查，可「无需更新」但不可跳过）

> **进入 P5 时读 `references/p5-docs-sync.md`**：十类文档路径与检查内容（规则、技能、治理、领域模型、根文档、架构/开发/分析、设计/运维、沉淀、工程基线、本技能归档），领域模型判定顺序、`domain-modeling` 强制调用与 `_Avoid_` 反引号要求。

逐项表态「需要 / 无需 + 理由」，记入进度文件；「变更小」/ 计划文档 / commit 信息不算表态。UI 引入可复用模式或修正规范时更新 `docs/design-system/` 与对应手册；用户可感知行为 / 术语变化时同步 `GLOSSARY.md` 与 `docs/adr/`。

**Exit criteria：** 十类文档逐项表态，更新文件已列出，三目录哈希一致，索引已登记；新建进度文档在最终 `check:repo` 前 `git add`（文档链接只认已跟踪路径）。完成后直接进 P6（结算性工作，无需再批）。

## P6：清理 + 总结

> **进入 P6 时读 `references/p6-cleanup.md`**：清理清单与 Node 清理脚本、`archive-review-reports --cleanup` 归档门、`git commit` 规则、总结表模板与 Exit criteria。

**顺序铁律：** 最后一次分级测试 / 全量门禁通过后，再清理与总结提交；门禁返工产生新增改动时，先重建快照并重跑同范围审查，清理前确保改动已验证（清理删除快照后无法复审）。清理预授权边界、提交与总结步骤见 `references/p6-cleanup.md`。

**Exit criteria：** 清理清单全部勾选、提交完成、总结表已按模板输出。

## Red Flags（出现任一即停，回到对应阶段）

出现违规征兆时读 `references/red-flags.md`，按表回到对应阶段。

## 相关技能与规则

- `ask-matt` — Matt Pocock 技能路由入口（需求 / 重大改动先看；`references/matt-flow.md` 是本仓浓缩版）
- `grill-with-docs` / `grilling` / `domain-modeling` — 需求澄清与决策（设计树 / frontier / 推荐答案）、词表与 ADR
- `to-spec` / `to-tickets` / `implement` / `implement-spec` / `wayfinder` / `prototype` / `handoff` / `retro` / `improve-codebase-architecture` / `codebase-design` — Matt 主流程、大改与复盘；见 `references/matt-flow.md`
- `codegraph-knowledge-graph` — 预检 / P0 的代码探索
- `tdd` — P2A 失败测试与红绿垂直切片（接缝、独立真值、防实现耦合 / 同义反复 / mock 漂移）
- `systematic-debugging` — P0 调查方法论补充；本技能负责端到端编排
- `diagnosing-bugs` — 紧反馈环 / 排序假设 / 埋点优先级（P0 步骤 2/4/7 的依据）
- `code-review` — Standards + Spec 双轴审查与定点 / 规约 / 气味基线（P4 前置预检与 R1 的依据）
- `receiving-code-review` — P4 4d 审查反馈接收、验证与有据 pushback
- `requesting-code-review` — P4 派发审查子代理：crafted context、不传会话历史、不自审替代
- `verification-before-completion` — 宣告成功前以新证据验证（P3 / P6）
- `run-project-surfaces` — 按手册启动 Rune 桌面 / 无头场景 / `e2e:rune`（启动器，不代操作）
- `playwright-cli` — 浏览器模式自动化触发；经验见 `references/playwright-cli-experience.md`
- 规则 `mandatory-testing`（`.agents/rules/mandatory-testing.md`）— 每次变更的验收流程；与本技能测试协议互补（前者轻量、后者收尾兜底）
- 外部可选（引入前先与用户确认）：Playwright MCP、WebdriverIO `@wdio/tauri-service`
