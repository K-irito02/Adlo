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
> **真相优先级：** 当前代码 / 命令输出 > 进度文件 > 本技能 > 记忆。
>
> **文档基准：** 本技能所有 `docs/...` 以仓库根（`adlo/` 的父目录）为基准；`adlo/docs/` 不另建目录。命令基准：`git` 在仓库根；`pnpm` / `cargo` 在 `adlo/` 下执行（`pnpm --dir frontend ...` 即 `adlo/frontend`）。

## 0. 章节路由

| 我在做什么                                         | 去            |
| -------------------------------------------------- | ------------- |
| 判断该不该用本技能、是需求还是问题                 | §1 范围与原则 |
| 新功能 / 新需求 / 重大 / 庞大改动                   | §1 路由 → `references/matt-flow.md` |
| 建进度文件、grilling 提问、处理脱敏/日志/埋点/测试 | §2 通用协议   |
| 还没定位根因                                       | P0            |
| 根因已确认 / 未确认                                | P1            |
| 写失败测试、改代码、加验证日志                     | P2            |
| 触发验证、读日志、决定是否通过                     | P3            |
| 用户已批准收尾，开始审查                           | P4            |
| 同步规则 / 技能 / 术语 / 文档                      | P5            |
| 清理临时产物、提交、总结                           | P6            |
| 出现违规征兆                                       | Red Flags     |

**参考文件（按需加载）：**

| 文件                                      | 内容                                                                 | 何时读                       |
| ----------------------------------------- | -------------------------------------------------------------------- | ---------------------------- |
| `references/matt-flow.md`                 | 新功能 / 重大改动的 Matt Pocock 流程路由（`ask-matt` 浓缩）          | 判定需求 / 大改、衔接 Matt   |
| `references/review-brief.md`              | P4 审查唯一契约（规约、气味基线、强制项、报告契约）                  | P4 派发前                    |
| `references/field-notes.md`               | 本仓实测依据、反例与代价                                             | 需要理解「为什么」时         |
| `references/playwright-cli-experience.md` | 浏览器自动化经验                                                     | 用 `playwright-cli` 时       |

> 流程中另引用 `docs/development/log-system-manual.md` §1（日志启动）与 `docs/root-cause-to-close/_template.md`（进度模板），按对应步骤读取；先读指针段落，需要细节再读全文。

## 1. 范围与原则

### 1.1 适用范围

| 类型                   | 特征                                            | 走法                                                                                                  |
| ---------------------- | ----------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| 解决 / 优化 / 修正     | Bug、测试失败、回归、偶发、性能、结构或行为修正 | 本技能 P0–P6                                                                                          |
| 收尾                   | 本轮工作完成、准备结束会话                      | 从 P4 进；已有结论复用，不重做                                                                        |
| 新功能 / 新需求        | 新功能、新组件、产品行为变更                    | 先记进度文件，走 Matt 主流程（`grill-with-docs` → …，见 `references/matt-flow.md`）；本技能管 P3–P6 |
| 重大 / 庞大改动        | 超出单会话、方向不明、架构级重构或调整          | 走 Matt 流程（`wayfinder` 或 `improve-codebase-architecture` → …，见 `references/matt-flow.md`），再回本技能 P3–P6 |
| 混合                   | 需求 / 大改 + 附带问题                          | 同一进度文件记录两类；Matt 规格/工单覆盖附带问题；问题类走 P0–P3，审查与文档同步统一覆盖              |
| 不确定                 | 无法判定                                        | 按 §2.2 的 grilling 轮次问用户，再开工                                                                 |

**判定口径：** 要新增能力或有意改变产品行为 → Matt 流程；现有行为不对 / 坏了 → P0–P6；拿不准先按 §2.2 问用户。需求 / 大改进入本技能前，Matt 流程的规格、工单、决策与测试接缝必须已落进度文件；不跳过本技能 P3→P4 批准与 P4 顺序门控。混合任务使用 Matt 流程时，其规格与工单必须同时覆盖附带问题类事项。

**单一主线：** 同一会话只走一条主线、只建一套进度文件，不并行启动与本技能重叠的根因/收尾流程。不要在每次编辑后触发收尾；编辑后只做分级测试（§2.6）。

### 1.2 核心原则

1. **先证明根因，再改代码。** P0 未完成时不进入 P1/P2。
2. **进度文件是唯一真实来源。** 决策、证据、数字当场落盘，不靠记忆。
3. **发现默认都要修，修前先验证真实性。** 误报 / 有据保留要记理由。
4. **决策先正文、后 grilling 轮次。** 见 §2.2；阶段门控见 P3→P4。

### 1.3 预检（进入 P0 前）

1. **分类** — 按 §1.1 判定类型；不确定先问。
2. **探索（只读，不修复）** — 先读错误 / 日志与用户产物，再用 `codegraph-knowledge-graph` 查符号 / 调用链；读相关文件、配置、`git log --oneline -20`。
3. **复述并等待确认** — 向用户确认三句话：问题 / 任务是什么、涉及哪片代码、计划按什么方向排查；用户确认后才进 P0（需求 / 重大改动类型先记进度文件，确认方向后按 §1.1 进入 Matt 流程）。混合任务：Matt 规格 / 工单必须同时覆盖附带的问题类事项。

**Exit criteria：** 类型已定、代码区域已定位、用户已同意方向、引用用户产物（日志 / 抓包 / 截图）的脱敏已完成、进度文件已建好并列出全部事项（所有类型都必须在进入 P0 / Matt 流程前建好）。

## 2. 通用协议（贯穿全程）

### 2.1 进度文件（唯一真实来源）

- **位置：** `docs/root-cause-to-close/YYYY-MM/progress-YYYY-MM-DD-HHmmss.md`；模板 `docs/root-cause-to-close/_template.md`。
- **状态：** `待处理 → 进行中 → 待用户确认 → 已完成`。自动化 / 日志通过只到 `待用户确认`；`已完成` 只在用户确认已解决后标记。
- **时机：** 开工前列出全部事项（含中途新增）；进入 P0 置 `进行中`；每阶段 / Step 完成**立即**写结论、证据、决策理由、下一步；上下文压缩前确认已落盘；P6 前通读确认状态。用户提新任务立即追加 `待处理` 并告知；重排优先级则旧事项备注「已暂停 — 重排至 [新事项]」。
- **只留一份当前状态：** 每轮用 `check:changed` / Vitest 输出校对数字；旧轮结论压成一行（状态 + 最新计数 + 验证出处），新结论原地替换旧文案，不新增平行小节。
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

1. **按手册启动：** 读 `docs/development/log-system-manual.md` §1，用 CLI 加日志：桌面 `pnpm dev:tauri -- --log-level trace --terminal-log-mode multi`；浏览器 `pnpm dev:preview -- ...`；双端 `pnpm dev:both -- ...`。`--` 不可省；设过 `RUST_LOG` 先 unset（硬顶）。启动后先断言 `[ADL-LOG]` / `[ADL-CLI]` 行（session-only，重启即失效）。
2. **触发（二选一）：**
   - A. 有自动化能力（优先环境内置 browser 工具，否则 `playwright-cli`；见 `references/playwright-cli-experience.md`）→ 自己驱动，复现后读最新日志断言。
   - B. 无能力 → 用户当「手」：给编号步骤（启动模式 → 打开地址 / 窗口 → 点击 → 看什么）并声明预期日志文件与标记；等用户回复「操作完成」后再读日志。
3. **记录：** 进度文件记「本次用 A / B 触发」。

**「UI 动了」≠「日志写了」：两者都要断言。**

### 2.6 测试协议（分级执行）

- **定位范围：** `git diff --name-only` → Rust 按 crate（`cargo test -p <crate>`）、前端按 `__tests__/` 相关文件（`pnpm --dir frontend run test:one -- <file…>`）；保持 clippy / tsc 通过（`cargo check` 不单跑，clippy 已覆盖编译）。
- **默认只跑受影响部分：** 修复后、每轮审查后、收尾均同。全量（`cargo test --workspace` / 前端全量 `test`）仅在变更面广或分级已通过需兜底时、经用户同意后跑；前后端两组放在同一条消息里并行跑。
- **先单后全：** 迭代期与 P3 只跑受影响单文件（`test:one`）；完整 `check:changed`（含 vitest）只在 P4 退出前与 P6 提交前（文档同步后）各跑一次。
- **已提交后只改文档：** 在 `adlo/` 下运行 `pnpm --dir frontend run check:changed --base merge-base --skip-tests`（只跑静态项）；需要含测试时去掉 `--skip-tests`。不带 `--base` 会把整条分支的用例再跑一遍。
- **新用例先红后绿**（`tdd`）：写用例后先确认它按预期原因失败（RED），再改实现变绿；不先写一排测试再实现。**回归用例交付前做删除性推演：** 把修复回退一次，确认用例变红再恢复；进度文件记「回退后：<用例名> 变红」。只有回退证据才算回归保护；没有就按未验证处理。
- **工具失败：** 只修工具报告的问题；自动修复引入新变更则重跑类型检查；3 次不通过 → 停并报告等指示。
- **flaky：** 疑似用例连跑 5 次，≤2 败视为 flaky（验收排除并记录），>2 败视为真失败。

## P0：根因调查（修复前必须完成全部适用步骤）

1. **读错误信息** — 完整堆栈、行号、错误码，不跳过警告；先写清用户描述的**确切症状**，后续反馈环必须复现这个症状（不是邻近的另一个失败）。
2. **建紧反馈环**（先有环，再谈假设）— 一条能稳定变红的命令，须实际跑过并贴出调用与输出（脱敏）。候选：失败测试 / CLI 复现脚本（固定 fixture + 已知快照）/ `playwright-cli` 驱动 DOM-console-网络 / 回放真实抓包 / 最小 harness / `git bisect run` / 新旧双版本差分 / 用户当手（编号步骤）。
   - **桌面专属反馈环**：Tauri/WebView2 焦点、可见性、尺寸/布局等只在桌面出现的症状，先按 [session-evidence.md](../../../docs/agents/session-evidence.md)「桌面专属问题」在真实桌面实例用 `dev:status` + `cdp-eval`/`ui-probe` 采集现场状态并复现，再进 P2；jsdom/单测模拟作为后续回归保护。
   - **成环四标准（缺一不算）：** 变红能力（断言用户原症状，而非「没崩」）；确定性（次次同判）；秒级；可无人值守运行。
   - **收紧：** 更快、更锐（直接断言症状）、更确定（固定时间 / seed / 文件系统 / 网络）；偶发 bug 用循环触发、并行加压、缩小时间窗等方式把复现率抬到可调试，并记录运行次数与复现率。
   - **最小化：** 偶发问题先做维度分离对照（隔离 vs 全量、单 worker vs 并行、有缓存 vs 无缓存、CI vs 本地、固定 seed vs 随机）；再逐个砍输入 / 调用方 / 配置 / 数据 / 步骤，每砍一次重跑，只保留「去掉即变绿」的要素。
   - **无成环命令不进 P1**；先按脱敏红线向用户索取复现条件，不猜。
   - **自己启动实例前先护住证据**：dev 默认 `overwrite`，下一次启动会覆盖前端 console 的 `debug-logs.txt`；启动自己的实例前先读走上一轮日志，或改用 `--log-mode multi`（终端与 console 同时按启动切分，见 [session-evidence.md](../../../docs/agents/session-evidence.md)）。
3. **查近期变更** — `git log --oneline -20`；怀疑某提交则 `git bisect`。
4. **多组件取证** — 能断点 / REPL 先断点（一个断点胜过十行日志）；否则在组件边界埋点记录进出状态，先定位「哪一层坏」。每个探针必须对应一条预测，一次只改一个变量；不要「全量打日志再 grep」。诊断日志带唯一前缀 `[DBG-xxxx]`，P6 单 grep 清零。性能退化不看日志：先建基线测量（计时 harness / profiler / query plan），先测量后修。
5. **数据流追踪** — 从表象向上追到源头，在源头修。前端用 `new Error().stack` + `console.error`；Rust 用 `tracing::error!` / `dbg!`；在危险操作**前**记录。
6. **模式分析** — 找可工作的相似功能，参考实现完整读（不跳读），逐项列差异（再小也不假设无关）及依赖的组件 / 配置 / 环境。
7. **列 3–5 个排序假设再逐个验证**（一次一变量）— 单假设锚定是常见死因。每个假设必须可证伪并记入进度文件：「如果 <X> 是根因，那么 <改 Y> 问题消失 / <改 Z> 加重」。**先把排序表给用户看再动手**（用户不在线则按自己的排序继续，不阻塞）。验证用最小诊断性改动，成立进 P1 / P2A，不成立还原后换下一假设，不叠加改动。
8. **外部调研（触发即调研）** — 触发：无方案 / 无候选 / 知识盲区 / 多次失败 / 方案分歧 / 直觉有更好做法；可用 `research` 技能委托后台调研。通道并行：最新资料（查询词带年份，读原文）+ 官方文档（版本对齐）+ 社区（区分「提议」与「已落地」）+ 同类产品对标（2–3 个）。复用前过适配：技术栈、运行环境（双端一致？）、治理约束（分层 / i18n / 权限 / 安全）、许可与维护、复杂度。多方案按 §2.2 走 grilling 轮次。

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
3. **搜同类根因模式并一并处理**；替换旧门控/流程语义时全仓回扫旧术语的注释与测试标题（含未进 diff 调用方）。
4. **加验证日志**（进出、转换前后值、错误路径、依赖假设），加完必须触发一次（见 §2.5）。临时日志用 `[DBG-xxxx]`；`check:changed` 的 source-hygiene 会拦截未豁免的 debug-tag——诊断期在该行尾加 `hygiene-allow`，P6 仍按前缀清零；或改用 `debugLogCollector` 收集的普通 `console` 输出。
5. 记进度文件 → P3。

**Exit criteria：** 失败测试已建并看过 RED（或已按接缝规则记为架构发现）**且**源头单点改动完成 **且**同类根因已扫 **且**验证日志已加并触发。

**失败迭代：** 第 1–2 次回 P0 或补外部调研；第 3 次起**停止**并质疑架构（每次修爆新位置 / 需大规模重构 / 修一处坏一处 → 与用户讨论，配合外部调研做架构评估）。若评估结论属重大 / 庞大改动或方向不明，停止打补丁，按 §1.1 走 Matt 流程（`improve-codebase-architecture` / `wayfinder` → `grill-with-docs` → `to-spec` → `to-tickets` → `implement` / `implement-spec`），完成后回 P3–P6。

### P2B：预防性措施（无根因）

按六维评估候选（覆盖范围 / 复杂度 / 副作用 / 可维护性 / 误判风险 / 可逆性）→ 按 §2.2 走 grilling 轮次 → 实施并记录 → P3。源头修复优先；防御性校验只放系统边界，且必须真实有效（根因修后多余防御会被 R2 清理）。

**Exit criteria：** 候选已按六维评估、用户已选定、改动已记入进度文件。

## P3：验证

**证据铁律：** 宣告通过必须引用本轮刚跑的命令 + 输出（含退出码 / 计数）；旧输出、子代理口头「已通过」、局部检查都不算。

1. **补日志**（P2A 已加则跳过）：格式 `[时间戳] [级别] [组件::函数] 消息 — 键=值`；DEBUG 路径追踪 / INFO 状态转换 / WARN 预期异常 / ERROR 意外失败。
2. **触发验证：** 有自动化能力则自己驱动（§2.5）；否则用户当「手」（编号步骤，等「操作完成」再读日志）；**不预告成功**；记进度文件。修复后重跑 P0 原始（未最小化）反馈环，确认用户原症状消失。
   - **后端接口**（不起桌面壳）：`pnpm --dir adlo run serve:server`——先构建 `adl-server`，再以临时数据目录启动，打印 URL 与 `proxyEffective`；用当前构建的二进制，不手跑旧二进制。
   - **UI / 主题：** 在真实浏览器 / WebView 读 `getComputedStyle`（亮暗两套都读），把 color / background / 关键变量写入进度文件。CSS 文本断言、截图、肉眼判断都不能替代 computed style。
   - **进程 / 环境：** 用真实子进程或终端验证最终二进制 / 最终快照；纯函数单测不能替代。
   - **桌面专属分支**（`isTauriShell` / WebView2 / 原生对话框 / 仅桌面可见）：二选一并在进度文件记录：① `pnpm run e2e`（或 `e2e:build` + 单 spec）；② 编号用户手动步骤并以用户回复为准。浏览器 + mock 单测不能证明桌面端行为。
3. **日志分析**（只取最新）：预期条目在 → 生效；错误条目 → 边界缺口；条目缺失 → 路径未触发；意外模式 → 假设错。
4. **分流：**
   - 通过（日志 + 触发方双确认）→ 状态置 `待用户确认`；`已完成` 只在用户确认后标记。停下走 P3→P4 门控。
   - 部分有效 → 回 P2 补缺口并记录。
   - 无效 / 回归 → 记录后按 方案 → 代码 → 方法 → 架构 逐层排查。
   - 用户说没解决 → 记「用户报告无效」进失败迭代（最多 3 轮；到第 4 轮直接升级报告）。
   - 用户报视觉差异但自动化无法复现 → 先索要截图 / 录屏 + 精确步骤（注明浏览器预览还是 Tauri 桌面），确认前不改设计数值试探；「未复现」与「已修复」分开记录。

### P3→P4 门控（用户批准后才进 P4）

P3 自动化通过后必须停下，按 §2.2 用 grilling 轮次报告验证结果并提问，等用户亲自测试（用户可明示免测并授权，视为批准）。获准后**必须在进度文件写入**：`- P3→P4 用户批准：是（YYYY-MM-DD）`；用户明确授权直接收尾时写 `不需要（用户已明确授权直接收尾）`。没有该标记，`review-snapshot.mjs --phase r1 --rev 1` 与 `check-review-gate.mjs --phase r1` 会拒绝。需求 / 重大改动从 Matt 流程进入本技能后，同样在用户确认 / 批准后写入该标记，不跳过门控。

**两种确认分开记录：**

- **(a) 确认已解决：** 用户说「解决了 / 搞定了」→ 标记 `已完成` + 时间戳。
- **(b) 批准进入收尾：** 用户明确同意（「可以进收尾 / 进 P4 / 批准 / 可以」）→ 可进 P4。`不需要` 只用于用户明确说「直接收尾 / 免 P4 / 跳过审查」；「可以进收尾」按 (b) 处理。
- 同一句可同时满足两者；只得到 (a) 时仍须等明确批准。模糊词（「好了」「应该行」）二次确认一次，且二次确认后仍需用户给出明确的 (b) 批准句（「可以进收尾 / 进 P4 / 批准 / 可以」）；第二次「好了」不算批准。取得 (a) / (b) 后读进度文件做进度关卡：有未完成事项逐项问用户（正文逐项写，可与批准合并为同一轮 grilling）。

## P4：审查引擎

> **范围边界：** P4 只修**代码与代码内注释**。`GLOSSARY.md`、`docs/adr/`、`docs/design-system/`、`docs/operations/ui-manual/`、`docs/root-cause-to-close/**`、`docs/superpowers/specs/**`、`.scratch/**`、issue 规格 / 工单正文等文档工件留到 P5（或只作为审查需求真源）。P4 发现这些文档过期时，**当场写进进度文件的 P5 待办台账**（文件:行 + 修法 + 来源 F#），不把文档改动送进下一轮快照。台账只存在于对话 / 记忆时，复审无法判定已记录。

### 4a. 前置检查

- **P3→P4 批准门控（机械）：** `node adlo/scripts/check-review-gate.mjs --phase r1 --progress <progress.md>`（省略 `--progress` 时用最新进度文件；PowerShell 不展开 `*.md` 通配）。缺标记则退出 1，rev1 快照不生成（`review-snapshot.mjs --phase r1 --rev 1` 也会复核）。
- `git branch --show-current`、`git status --short`；未跟踪文件判定是否为本次产物。
- 定点预检（源自 `code-review`）：明确本轮定点（未提交 = `HEAD`；已提交未推送 = `merge-base(origin/HEAD, HEAD)` 或本次会话起点；用户指定优先）；`git rev-parse <定点>` 可解、diff 非空才派发；坏 ref / 空 diff 在此失败。
- 磁盘（可选）：`pwsh -NoProfile -File adlo/.cargo/clean-target.ps1 -WhatIf` 干跑后问用户；`target/debug` 超 30 GB 才全量 `cargo clean`（永久删除）。

### 4b. 采集变更 + 快照

| 类型             | 命令                                                                                |
| ---------------- | ----------------------------------------------------------------------------------- |
| 未提交（含暂存） | `git diff HEAD`                                                                     |
| 已提交未推送     | `$BASE = git merge-base origin/HEAD HEAD`；`git diff "$BASE..HEAD"`（无远端则跳过） |

**用 merge-base，不用 `origin/HEAD`**：分支落后时后者会把别人已合入 main 的改动算进本次审查。两类都无变更 → 跳过 4c–4e（进度文件记理由），只保留分级测试。

**已提交未推送**：分支领先 origin 且含已收尾会话时，用本次会话起点作 `--base`（记入进度文件）。`.review-diffs/` 跨会话保留：起步先移走旧报告或用 `--out` 会话目录（门控/归档同传 `--dir`）；两者会按最新 manifest 的 scope 过滤遗留报告。

1. `.review-diffs/` 已在 `.gitignore`，P6 删除。**先完成 4c 门禁再生成快照**（格式 / 类型失败发生在快照后会整轮返工）。
2. **一键快照：** `node adlo/scripts/review-snapshot.mjs --phase r1|r2 --rev <N> [--scopes <json|file>]`（`--phase` 默认 `r1`）。脚本：解析 base → `git add -N` → 每文件写 `<safe>-<phase>-rev<N>.diff`，并写 `changed-files-` / `commits-` / `manifest-<phase>-rev<N>.md`；空 diff 直接失败。scope 归属规则、默认 scopes 文件与未归属建议见 review-brief §1；按目录圈 scope，不要逐文件枚举。
   - 手工等价物：`git diff --output=<safe>-<phase>-rev<N>.diff HEAD -- <file>`——**`--output` 必须在 `--` 之前**（否则被当成 pathspec）。
   - **编码安全：** 落盘 diff 用脚本的 `--output` 或 `edit/write`；PowerShell 管道 / `Out-File` 会把 UTF-8 中文转成 GBK 乱码。
   - **未跟踪文件：** 脚本已 `git add -N`；手工执行必须先做，否则快照漏审。
   - **临时文件守卫：** 未跟踪的纯数字名 / `.tmp/.log/.out/.bak` 会被拒绝；临时脚本 / 输出放 `$env:TEMP` 或 `.review-diffs/tmp/`；确需纳入用 `--allow-untracked`。
   - **绝对断言门控：** 新增注释含「必然 / 永远 / always / never…」会生成 `claims-<phase>-rev<N>.md` + `claims-ack-<phase>-rev<N>.md`；逐条标 `[x]` 并写证据 / 降级措辞后脚本才放行。`--allow-claims` 只在每条断言都已由代码 / 测试证明时使用。
   - **新用例门控：** 见简报 §1（`tests-ack-…`）。
3. 子代理只读快照；终端 `git diff` 由主代理执行。每轮修复后 rev 递增并重生成**该阶段最新快照**；门控只校验每个文件在本阶段的最新 rev（历史 rev 无需重生）。复审看最新完整 diff（不看增量、不复用旧快照）。派发时给 `manifest-<phase>-rev<N>.md` 路径。
   - **目录消失降级：** 若 `.review-diffs/` 生成后消失（观察到的环境清理/同步现象），不要重复生成覆盖证据；改用 `--out "$env:TEMP\opencode\review-diffs-<phase>-rev<N>"` 生成稳定快照，报告同目录，`check-review-gate` / `archive-review-reports` 传 `--dir <该目录>`，并在进度文件记录实际目录与现象。

**派发前自检（判断项）：**

1. 每个新增 / 修改用例的标题逐词核对断言；标题承诺的行为至少有一个会失败的断言。
2. 接线 / 委托类修复有用例覆盖调用点，不只测纯函数。
3. 新增注释只描述代码能证明的事实，不把意图写成事实。
4. 用户可见文案承诺的行为已在本轮双端落地。

### 4c. 两轮循环审查（顺序门控，两轮都不可跳过）

**生成快照前门禁：** 每个修复轮跑 `pnpm --dir frontend run check:review`（静态 + Rust fmt/clippy，无 vitest / cargo test）；**仅当本轮所有 scope 零问题、准备进 R2 / 退出 P4 时**跑完整 `check:changed`（含受影响测试）。门禁失败先修，再生成快照，不把门禁可发现的问题交给审查子代理。

```powershell
# 中间轮（本轮还可能返工）：只跑静态项
pnpm --dir frontend run check:review
# 多事项会话的后续 rev：只覆盖上一轮快照以来的改动（TS 轮次会跳过 Rust clippy）
pnpm --dir frontend run check:review:since -- --base <last-rev-sha>
```

**只有本轮已确定零问题（准备进 R2 / 退出 P4）时**，才在生成该快照前跑完整门禁：

```powershell
pnpm --dir frontend run check:changed      # 含受影响测试
pnpm run check:rust:changed                # Rust 受影响 crate
```

中间轮跑完整套件只会白烧数分钟（2026-11-26 实测 4 次完整门禁）；完整测试门禁留给最终快照，这是硬性完成条件。

**门控铁律：**

1. 两轮都必须跑（有变更时；无变更按 4b 跳过并记理由），每轮至少一次完整子代理派发。「自判干净」「改动小」「上一轮已删日志」都不算跳过理由。**自判 ≠ 审查通过**，只有子代理返回「零问题」才算通过。
2. **顺序门控：** R2 在 R1 零问题后启动；R1 与 R2 不并行。R1 循环达到「本轮零问题」并记入进度文件后，才允许进 R2；R2 达到「本轮零问题」才允许退出 P4。**派发 R2 前必须跑** `node adlo/scripts/check-review-gate.mjs --phase r2`；**进入 P5 前必须跑** `--phase exit`（R1 / R2 最新报告都须「需修复项：0」且 R2 至少一份）。门控非零时停下。
3. **每轮都是循环：** `审查（本轮范围）→ 4d 验证 → 4e 修复 → rev 递增并重生成最新快照 → 同范围复审`，循环到本轮零问题才放行。

**本轮零问题：** 最新一次子代理审查经 4d 逐项验证后无「需修复」残留（误报 / 有据保留已记理由，且下一轮复审无异议）。「需修复」的完整判定见 `references/review-brief.md` §6。**进度文件 / 设计文档的事实漂移属 P5，写入 P5 台账即视为关闭，不阻塞零问题；代码注释 / i18n 的 low 仍按需修复计。** low 可一次批量修完，只复审一次。

- **R1 循环（正确性，不通过不进 R2）：** 按事项 / scope 派发（小 diff 合并规则见 `references/review-brief.md` §1），同一消息并行派发。**可写子代理只允许写指定报告文件，源码只读；只有只读代理时，要求它把完整报告放进返回消息、由主代理落盘。** 提示词只给 crafted context：`references/review-brief.md` 路径 + 本轮 manifest + 文件范围 + 要验证的上轮项 + 报告路径；不给完整会话历史或主代理推理，不用自审 diff 替代派发。覆盖双轴并分开标注：**Spec 轴**（对照进度文件 / 规格 / 工单 / ADR：需求缺失或部分实现、范围蔓延、实现错位）与 **Standards 轴**（仓库规约、判断项、气味基线、副作用与安全、预存问题、优化机会）；根因与正确性仍是核心。修完 rev 递增后仍用 R1 范围复审。**复审按 scope 增量派发**：`review-snapshot` 会打印/写入「与上一 rev 逐字节相同」的 scope；这些 scope 的最新零问题报告仍描述当前代码，只需复审有变化的 scope（门禁的快照新鲜度仍校验全部最新快照）。
- **派发范围互斥：** 同一文件只归一个 scope；共享文件（`App.tsx`、`BrowserPanel.tsx`、`shared/ipc/` 等）由主代理指定归属，其他 scope 只读上下文、不产出 finding；合并时仍去重。
- **R2 循环（清理，仅 R1 零问题后进入）：** 同样读 `references/review-brief.md`。即使 R1 已删日志 / 死代码，仍必须完整派发一次。覆盖：死代码、冗余守卫、根因修后多余的防御、应删 / 降级的诊断日志。不标：正当错误处理、系统边界验证、生产 warn / error 日志。修完 rev 递增后仍用 R2 范围复审，循环至零问题；R2 复审同样按 scope 增量派发（见 R1 的「复审按 scope 增量派发」）。
- **合并：** 去重（同文件同行同类留最详者）→ severity 降序。

### 4d. 主代理问题验证（修复前置，逐项必做并记进度文件）

**接收反馈协议（源自 `receiving-code-review`）：** 逐项按「读完 → 用自己的话复述要求 → 对照代码 / 调用链 / 运行事实验证 → 评估是否适用于本仓 → 回应（有据接受或技术性反驳）→ 逐项实施并测试」执行。先澄清所有不明确或相互关联的 finding 再动手；不表演式认同（不写「完全正确 / 感谢」），不盲目照单全收；技术上不成立就带证据 pushback，写清理由，下一轮派发时粘给子代理并允许其异议。与用户既有决策 / 架构决定冲突 → 停并问用户。**YAGNI 检查：** finding 要求新增防御、兼容层、抽象或「完整实现」时，先 grep 实际使用方与现有约束；无使用方 → 删除 / 简化，不扩写（用户明确要求除外）。

默认都要修，Critical / High 先修并阻断后续，仅下表情形可不修（仍须先验证：重读代码、核对调用链、排除误报与过期快照）：

| 情形                                                                       | 处理                                                         |
| -------------------------------------------------------------------------- | ------------------------------------------------------------ |
| 误报 / 过期快照假阳性                                                      | 不修，记理由                                                 |
| 用户特殊设计 / 正当防御 / 合理兼容（有注释 / 文档 / 提交佐证）             | 仍须检查优化空间；确认无改进才保留并记理由；无法确认则问用户 |
| 无用防御（根因修后多余、重复守卫）/ 不合理·偷懒兼容 / 非本次引入但在范围内 | 修（含预存与低级别问题）                                     |

「不修」理由写入进度文件，并在下一轮派发时粘进子代理提示词（子代理看不到其它上下文）；其可异议，成立则重估，循环至一致。

### 4e. 修复循环与升级

- 需走 grilling 轮次的情形（满足任一）：动核心架构 / 大重构 / 破兼容、业务决策无法自判、多套可行方案、新依赖或安全策略变更、无法判定是否用户特殊设计。**正文先给完整方案分析（逐套优缺点风险 + 推荐项），卡片只放本轮 frontier 的 2–4 个短选项。** 若属于重大 / 庞大改动或方向不明，停止在审查循环里硬改，按 §1.1 走 Matt 流程（`improve-codebase-architecture` / `wayfinder` → `grill-with-docs` → `to-spec` → `to-tickets` → `implement` / `implement-spec`），完成后重跑 P3 适用验证；若已定方案推翻 / 改变 ADR 或术语，记入 P5 待办台账（P4 不改文档）。
- 约束：只修验证通过的问题；守 `.agents/rules/` 与双端一致、i18n、无硬编码文本等治理；不带无关变更。按 阻断 / 安全 → 简单 → 复杂 顺序实施，一项一验证；low 可同轮批量修但每项仍须自测 / 删除性推演。
- **测试缺口类 finding 一次补齐全分支**：修复「测试没锁住该修复」时，按 helper 的全部分支补用例（值域两端 / 缺失 / 损坏 / 两包线 / 依赖存在与否），不要只补报告举例的那一支，否则下一轮复审会继续发现同源缺口。
- 修复子代理提交前必须跑 `pnpm --dir frontend run check:review`（在 `adlo/` 下；静态项 + Rust fmt/clippy，无测试），并把退出码写进修复报告。只跑定向测试就提交，会把绝对断言注释和未格式化 Rust 留到事后清理提交（2026-11-27 retro）。
- 每轮修完必须 rev 递增并重生成最新快照，并重跑同范围审查；同一问题 3 轮未解 → 停并报告等指示。

**Exit criteria：** 已批准收尾（P3→P4 门控通过，或从 P4 直进的已授权）**且** R1 零问题 **且** R2 零问题（先后达标，有进度文件记录；无变更跳过须记理由）**且**分级测试通过。任一轮未跑、未循环至零问题，都不算 P4 完成。

**最终状态证据：** 最后一次端到端 / 视觉验证之后又改了代码，必须在最终快照上重跑对应验证（浏览器 `getComputedStyle` / 真实二进制 / PTY），并在进度文件记录命令与时间；否则不算 P4 完成。

## P5：文档同步（强制检查，可「无需更新」但不可跳过）

逐项表态「需要 / 无需 + 理由」，记入进度文件；「变更小」/ 计划文档 / commit 信息不算表态。

| 类别               | 路径                                                                                                                                                                              | 检查内容                                                                            |
| ------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------- |
| 规则               | `.agents/rules/`（真源）→ `.opencode/rules/`、`.trae/rules/`                                                                                                                      | 编码、架构、工具链变化；增删规则在根 `RULES.md` 登记                                |
| 技能               | `.agents/skills/`（真源）→ `.opencode/skills/`、`.trae/skills/`                                                                                                                   | 指令 / 触发条件变化；改后按子目录递归做三目录哈希比对                               |
| 治理               | `AGENTS.md`、`adlo/AGENTS.md`、`CONTEXT.md`                                                                                                                                       | 术语、功能、架构层级；需求 / 重大改动的 spec issue、工单状态与链接               |
| 领域模型           | `GLOSSARY.md`、`docs/adr/`                                                                                                                                                        | 用户可感知行为 / 术语 / 契约变化时**调用 `domain-modeling` 技能**更新定义、补 / 改 ADR；新术语登记 `_Avoid_`，词条正文只写概念语言       |
| 根文档             | `README.md`、`adlo/README.md`、`CONTRIBUTING.md`、`adlo/CONTRIBUTING.md`、`SECURITY.md`、`docs/development/project-engineering-constraints.md` | 安装使用、协作流程、安全策略、工程约束                                    |
| 架构 / 开发 / 分析 | `docs/architecture/`、`docs/development/`（上行点名除外）、`docs/analysis/`                                                                                                       | 决策、流程、分析结论                                                                |
| 设计 / 运维        | `docs/design-system/`、`docs/operations/`（UI 交互落 `ui-manual/`）                                                                                                               | 可复用 UI 模式、运维手册                                                            |
| 沉淀               | `docs/knowledge-base/`                                                                                                                                                            | 经验教训                                                                            |
| 工程基线           | `.husky/pre-push`、`adlo/src-tauri/capabilities/*.json`、`adlo/src-tauri/tauri.conf.json`、`adlo/.cargo/config.toml`、`adlo/clippy.toml`、`adlo/rustfmt.toml`、根 `.editorconfig` | 门禁命令 / Command 登记与通配 / CSP 与 `withGlobalTauri` / 构建基线；未触及表态无需 |
| 本技能归档         | `docs/root-cause-to-close/YYYY-MM/README.md`                                                                                                                                      | 跑 `pnpm --dir adlo run docs:index` 生成；冲突取任一侧重跑即恢复 |

**领域模型判定顺序：** 口径见 [docs/agents/domain.md](../../../docs/agents/domain.md) 的「收尾时的词表核对」。判定「领域模型无需」前，先列出本次变更引入的新名词 / 概念（功能名、UI 概念、协议名），逐个判定是否需要 GLOSSARY 术语或 ADR；「无新术语」必须附候选清单与理由。新收的 `_Avoid_` 同义词**用反引号包裹**才会被 `check:glossary` 强制拦截（扫描 i18n、`docs/operations`、`docs/architecture`）。

**领域模型强制调用：** 涉及术语 / ADR 时，P5 必须实际调用 `domain-modeling` 技能，不能只手工编辑文件；按其要求保证 GLOSSARY 词条正文只含概念语言（不写模块级、字段名、UI 控件名等实现细节），机械检查由 `check:glossary` 的实现名词规则兜底。

UI 引入可复用模式或修正规范时，提取标准并更新 `docs/design-system/` 与对应手册。用户可感知行为 / 术语变化时同步 `GLOSSARY.md` 与 `docs/adr/`；只改代码不改领域模型，视为 P5 未完成。

**Exit criteria：** 十类文档逐项表态，更新文件已列出，三目录哈希一致，索引已登记；新建进度文档在最终 `check:changed` 前 `git add`（文档链接只认已跟踪路径）。完成后直接进 P6（结算性工作，无需再批）。

## P6：清理 + 总结

**顺序铁律：** 最后一次分级测试 / 全量门禁通过后，再清理与总结提交；门禁返工产生新增改动时，先重建快照并重跑同范围审查，清理前确保改动已验证（清理删除快照后无法复审）。

### 6.1 清理（预授权，无需再问；先用读取确认存在，年龄按 `LastWriteTime`）

- [ ] 两处 `.adl-logs/`（仓库根与 `adlo/`）超 7 天文件 + 本次运行残留的 `debug-logs*`。清单用非递归命令（`Get-ChildItem -Recurse` 被 shell 权限拒绝）；**保留最新一份 `adl-server-logs*.txt`**——retro 与收尾排查要用它复核运行时 ERROR。管道直接喂 `Remove-Item` 在部分 harness 会被拒，改用显式路径：
  ```powershell
  $cut = (Get-Date).AddDays(-7)
  $keep = (Get-ChildItem adlo/.adl-logs -Filter 'adl-server-logs*.txt' -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1).FullName
  foreach ($f in Get-ChildItem .adl-logs -File -ErrorAction SilentlyContinue) {
    if ($f.LastWriteTime -lt $cut -or $f.Name -like 'debug-logs*') { Remove-Item -LiteralPath $f.FullName -Force }
  }
  foreach ($f in Get-ChildItem adlo/.adl-logs -File -ErrorAction SilentlyContinue) {
    $stale = $f.LastWriteTime -lt $cut -or $f.Name -like 'debug-logs*'
    $oldServerLog = ($f.Name -like 'adl-server-logs*') -and ($f.FullName -ne $keep)
    if ($stale -or $oldServerLog) { Remove-Item -LiteralPath $f.FullName -Force }
  }
  ```
- [ ] `debug-logs*.txt`、`debug-logs-browser*.txt`、`adl-server-logs*.txt` 运行残留。
- [ ] 根 `test-artifacts/` 超 3 天临时文件。
- [ ] `grep` 确认 `[DBG-` 诊断前缀清零；有残留先删。
- [ ] 运行 `node adlo/scripts/archive-review-reports.mjs --progress <progress.md> --cleanup`：归档最后一轮 `*-report.md` → 校验报告格式 → 校验 P6 归档门 → 删除 `.review-diffs/`。禁止把拷贝与 `Remove-Item .review-diffs` 链在同一 shell 命令里；若不用 `--cleanup`，必须先手动跑 `node adlo/scripts/check-review-gate.mjs --phase p6 --progress <progress.md>` 通过后再删快照。
- [ ] 用过 `playwright-cli`：`close-all` 关闭残留会话，删除仓库内 `.playwright-cli/` 与测试截图；Temp 产物整批删除。

**边界：** 上述「本技能自有临时产物」才属预授权；`.run-logs/`、`diagnostic-logs/`、发布态 `<数据根>/logs/` 及被跟踪文件需另行询问。删除未提交源码 / 他人改动 / 被跟踪文件、或 `cargo clean` 等破坏性操作前，必须先问用户。

### 6.2 提交

- `git status` 确认只含本轮改动；按 `type(scope): summary` 提交（scope：`core/frontend/rust/stores/browser/terminal/ipc/docs/deps/tooling`）。
- 进度文件只记录本次提交的 subject；最终 hash 在提交完成后的会话总结中报告，不写进正在创建的同一次提交，避免 amend 后 hash 自引用。
- 提交信息可简述根因 / 修复要点（及关联 issue），便于后续排查；含中文或特殊字符时用 `git commit -F <文件>`。
- 不 `push`（由用户执行或明确批准）；不绕过 pre-commit（不用 `--no-verify`）。

### 6.3 总结（只读进度文件生成）

1. 总表每个单元格只写**一行短结论**（状态图标 + ≤20 字；不换行、不含 `|`、不写括号长说明）。
2. 轮次、数量、hash、理由等细节放表下条目，一行一条。
3. 子代理转写与索引另起段落，不进表。

```markdown
## 收尾完成

| 步骤     | 结果                       |
| -------- | -------------------------- |
| 事项     | ✅ N 项已确认 / M 项待确认 |
| 审查     | ✅ R1 x 轮 + R2 y 轮零问题 |
| 日志     | ✅ 无未解 ERROR            |
| 质量检测 | ✅ 通过（受影响范围）      |
| 文档同步 | ✅ 更新 N 个               |
| 领域模型 | ✅ GLOSSARY / ADR 已核对   |
| 清理     | ✅                         |
| 提交     | ✅ <hash> <subject>        |

- 审查：R1 首轮结论…；R1 复审…；R2…；共 N Agent。
- 日志：诊断前缀 / 日志年龄 / 保留项。
- 质量检测：前端文件数 / 用例数；Rust clippy / 单测。
- 文档同步：更新文件列表；其余类别无需理由。
- 清理：删除项；保留项及理由。
- 提交：完整 hash + 分支状态。
- 子代理报告转写：…（报告路径索引附后）。
```

**Exit criteria：** 清理清单全部勾选、提交完成、总结表已按模板输出。

## Red Flags（出现任一即停，回到对应阶段）

| 症状                                                                                                                        | 回到                                      |
| --------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------- |
| 未分类 / 未确认意图就调查或修复；凭提示词未读代码下结论                                                                     | 预检                                      |
| 需求 / 重大改动未走 §1.1 的 Matt 流程或未记进度；混合任务只覆盖一类                                                         | 预检 / `references/matt-flow.md`          |
| 「试试改 X 看行不行」、多变量同改、无失败测试 / 未看 RED / 验证日志先修                                                   | P0 / P2A                                  |
| 先写一排测试再实现；测试期望重算实现或 mock 行为与真实依赖漂移                                                              | P2A / `tdd`                               |
| 无成环反馈环就进 P1 / 直接修；单假设锚定开测；诊断日志无前缀 tag                                                            | P0                                        |
| 展示命令 / 输出 / 产物未脱敏（含把凭据写进正文与进度文件）                                                                  | §2.3 脱敏红线                             |
| 未穷尽调查就进预防性；2 次失败不回 P0；≥3 次失败不停质疑架构                                                                | P0 / P1                                   |
| 用搜索读 `.gitignore` 内日志；分析旧日志而非最新                                                                            | §2.4 日志协议                             |
| 加埋点不触发就下结论；只看 UI 变化不看日志（或反之）                                                                        | §2.5 调试埋点                             |
| playwright 会话命令 pipe 截断输出；在仓库根跑浏览器测试污染仓库；route mock 后不清理                                        | `references/playwright-cli-experience.md` |
| 跑全量测试替代分级；工具失败未分析直接重试；修完不重审                                                                      | §2.6 测试协议 / P4                        |
| 子代理改源码 / 自行 `git diff` / 只看增量复审 / 复用旧快照 / 串行派发                                                       | P4 4c                                     |
| R1 只审一次就放行 / 自判干净跳过 R2 或任一次复审 / R1 未零问题提前启动 R2（未跑 `check-review-gate`）                       | P4 4c                                     |
| 未验证真实性就修；表演式认同 / 盲目照单全收 / 不明确项边猜边修；不修未记理由                                               | P4 4d                                     |
| 无用防御 / 偷懒兼容被保留；「不修」未查优化空间；预存问题被放过；与用户既有决策冲突不请示                                    | P4 4d                                     |
| 重大 / 庞大改动仍在审查循环里硬改，不走 Matt 流程                                                                           | P4 4e / §1.1                              |
| 跳过文档逐项检查；规则 / 技能未同步三目录；增删规则未登记索引；触及工程基线未查；以「变更小」跳过                           | P5                                        |
| 某阶段完成未立即落盘；子代理无独立报告；总结凭记忆；进度关卡未过先进收尾                                                    | §2.1 记录协议                             |
| P3 完成后未经用户明确批准自行进入 P4（含以「验证已通过」自判放行）；宣告通过引用旧输出 / 口头结论                           | P3 / P3→P4 门控                           |
| 需决策 / 报告时完整分析或报告不进正文（只写进卡片或干脆未输出）                                                             | §2.2 用户提问与确认                       |
| 提问不走 grilling 轮次：无设计树 / 无 frontier / 无推荐答案；把可查事实变成问题；一轮只问一个互不依赖的问题；不等回答就实施 | §2.2 用户提问与确认                       |
| 破坏性 git 操作；未经确认的清理 / 提交他人改动（`cargo clean` 为永久删除）                                                  | 全程                                      |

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
- `run-project-surfaces` — 按手册启动 Tauri / 浏览器 / 双端（启动器，不代操作）
- `playwright-cli` — 浏览器模式自动化触发；经验见 `references/playwright-cli-experience.md`
- 规则 `mandatory-testing`（`.agents/rules/mandatory-testing.md`）— 每次变更的验收流程；与本技能测试协议互补（前者轻量、后者收尾兜底）
- 外部可选（引入前先与用户确认）：Playwright MCP、WebdriverIO `@wdio/tauri-service`
