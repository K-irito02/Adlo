# P4：审查引擎（4a–4e 主代理流程）

> **历史流程说明：** 本文中的 `check:changed` / `check:review` / `check:review:since` / `test:one` / 前端相关命令属于 Tauri/React 时期记录，已随全面 Rune 迁移删除；现行等价为中间轮 `check:fast` + 定向 `cargo test -p <crate>` / `test:scripts`，收口 `check:repo`（全量 `check:all` 获批）与 `e2e:rune`。流程结构保留，仅把命令替换为现行门禁。
>
> **范围边界：** P4 只修**代码与代码内注释**。`GLOSSARY.md`、`docs/adr/`、`docs/design-system/`、`docs/operations/ui-manual/`、`docs/root-cause-to-close/**`、`docs/superpowers/specs/**`、`.scratch/**`、issue 规格 / 工单正文等文档工件留到 P5（或只作为审查需求真源）。P4 发现这些文档过期时，**当场写进进度文件的 P5 待办台账**（文件:行 + 修法 + 来源 F#），不把文档改动送进下一轮快照。台账只存在于对话 / 记忆时，复审无法判定已记录。

## 4a. 前置检查

- **P3→P4 批准门控（机械）：** `node adlo/scripts/check-review-gate.mjs --phase r1 --progress <progress.md>`（省略 `--progress` 时用最新进度文件；PowerShell 不展开 `*.md` 通配）。缺标记则退出 1，rev1 快照不生成（`review-snapshot.mjs --phase r1 --rev 1` 也会复核）。
- `git branch --show-current`、`git status --short`；未跟踪文件判定是否为本次产物。
- 定点预检（源自 `code-review`）：明确本轮定点（未提交 = `HEAD`；已提交未推送 = `merge-base(origin/HEAD, HEAD)` 或本次会话起点；用户指定优先）；`git rev-parse <定点>` 可解、diff 非空才派发；坏 ref / 空 diff 在此失败。
- 磁盘（可选）：`pwsh -NoProfile -File adlo/.cargo/clean-target.ps1 -WhatIf` 干跑后问用户；`target/debug` 超 30 GB 才全量 `cargo clean`（永久删除）。

## 4b. 采集变更 + 快照

| 类型             | 命令                                                                                |
| ---------------- | ----------------------------------------------------------------------------------- |
| 未提交（含暂存） | `git diff HEAD`                                                                     |
| 已提交未推送     | `$BASE = git merge-base origin/HEAD HEAD`；`git diff "$BASE..HEAD"`（无远端则跳过） |

**用 merge-base，不用 `origin/HEAD`**：分支落后时后者会把别人已合入 main 的改动算进本次审查。两类都无变更 → 跳过 4c–4e（进度文件记理由），只保留分级测试。

**已提交未推送**：分支领先 origin 且含已收尾会话时，用本次会话起点作 `--base`（记入进度文件）。`.review-diffs/` 跨会话保留：起步先移走旧报告或用 `--out` 会话目录（门控/归档同传 `--dir`）；两者会按最新 manifest 的 scope 过滤遗留报告。

1. `.review-diffs/` 已在 `.gitignore`，P6 删除。**先完成 4c 门禁再生成快照**（格式 / 类型失败发生在快照后会整轮返工）。`outDir/scopes.json` 会带 `scopes.meta.json` 记录 `OPENCODE_SESSION_ID`，自动复用时忽略其它会话遗留的 scopes；多会话并行仍建议用 `--out` 指定会话目录并在门控/归档传 `--dir`（旧 `--out` 目录报 `.review-diffs` 残留时不要手工覆盖别人的报告）。
2. **一键快照：** `node adlo/scripts/review-snapshot.mjs --phase r1|r2 --rev <N> [--scopes <json|file>]`（`--phase` 默认 `r1`；workdir = 仓库根）。脚本：解析 base → `git add -N` → 每文件写 `<safe>-<phase>-rev<N>.diff`，写入 `changed-files-` / `commits-` / `manifest-<phase>-rev<N>.md` 与 `state-<phase>-rev<N>.json`，并打印下一 rev 的 `check:review:since -- --since-state ...` 命令；空 diff 直接失败。base 默认规则：工作区有未提交改动时按 `HEAD`（只审本轮未提交差异，manifest 写明 base policy；需含已提交分支改动时显式传 `--base`），干净工作区才取 merge-base(origin/HEAD 或 origin/main, HEAD)。scope 归属规则、默认 scopes 文件与未归属建议见 review-brief §1；按目录圈 scope，不要逐文件枚举；首轮传入 `--scopes` 会把归属映射写入 `<out>/scopes.json`，后续 rev 可省略 `--scopes` 自动复用；未传且无既有 scopes 文件时使用内置默认 scope 预设。
   - 手工等价物：`git diff --output=<safe>-<phase>-rev<N>.diff HEAD -- <file>`——**`--output` 必须在 `--` 之前**（否则被当成 pathspec）。
   - **编码安全：** 落盘 diff 用脚本的 `--output` 或 `edit/write`；PowerShell 管道 / `Out-File` 会把 UTF-8 中文转成 GBK 乱码。
   - **未跟踪文件：** 脚本已 `git add -N`；手工执行必须先做，否则快照漏审。
   - **临时文件守卫：** 未跟踪的纯数字名 / `.tmp/.log/.out/.bak` 会被拒绝；临时脚本 / 输出放 `$env:TEMP` 或 `.review-diffs/tmp/`；确需纳入用 `--allow-untracked`。
   - **绝对断言门控：** 新增注释含「必然 / 永远 / always / never…」会生成 `claims-<phase>-rev<N>.md` + `claims-ack-<phase>-rev<N>.md`；逐条标 `[x]` 并写证据 / 降级措辞后脚本才放行。`--allow-claims` 只在每条断言都已由代码 / 测试证明时使用。
   - **新用例门控：** 见简报 §1（`tests-ack-…`）。填 ack 前先跑 `pnpm --dir adlo run review:red-proof -- --from-tests-ack <out>/tests-ack-<phase>-rev<N>.md` 批量验证（默认按同目录 manifest 的 scope 自动回退同语言非测试源文件、base 取 state JSON；Rust 内联测试与生产代码同文件时需显式 `--revert-hunk`）；也可单条 `--test <test-file> --revert <source-file>` 或 `--revert-hunk <file>:<hunk|start-end>` 验证回退后 RED。脚本覆盖前端 vitest、Node 测试与 Rust `cargo test`，在隔离临时副本中运行，不改活工作树（默认输出只含摘要与 reverted line ranges，`--verbose` 看逐文件 diff 名）。多行 `it.each`/`test.each` 参数化用例按模板标题（含 `%s` 等占位符）收录，`-t` 过滤会自动把占位符转成 `.*`；修复前工作树中间态回归无法回退 base 复现时，在 ack evidence 写 `manual-red-proof：<删掉哪行 + 修复前实跑断言>`，批量脚本跳过该行并由审查代理核对。RED 必须来自真实失败断言：`Tests no tests`、`Failed to resolve import`、Rust 编译错误等收集/依赖错误会判为非 RED（若复现工具环境问题，先修工具再重跑）。
3. 子代理只读快照；终端 `git diff` 由主代理执行。每轮修复后 rev 递增并重生成**该阶段最新快照**；门控只校验每个文件在本阶段的最新 rev（历史 rev 无需重生）。复审看最新完整 diff（不看增量、不复用旧快照）。派发时给 `manifest-<phase>-rev<N>.md` 路径。
   - **目录消失降级：** 若 `.review-diffs/` 生成后消失（观察到的环境清理/同步现象），不要重复生成覆盖证据；改用 `--out "$env:TEMP\opencode\review-diffs-<phase>-rev<N>"` 生成稳定快照，报告同目录，`check-review-gate` / `archive-review-reports` 传 `--dir <该目录>`，并在进度文件记录实际目录与现象。

**派发前自检（判断项）：**

1. 每个新增 / 修改用例的标题逐词核对断言；标题承诺的行为至少有一个会失败的断言。默认值 / 开关变更覆盖初始值、持久化 fallback（缺键 / 脏值）、显式持久化 `true` / `false` 与 UI 开关双向断言，不只测单侧。
2. 接线 / 委托类修复有用例覆盖调用点，不只测纯函数；共享 helper 要让 provider / 闭包委托测试确认 reporter、参数实际透传。
3. 新增注释只描述代码能证明的事实，不把意图写成事实；新增错误 / 取消 / 回退类型的注释逐个提前返回分支核对（例如 `cancelled` / `integrity_failed` 不能写成「耗尽全部候选源」这类绝对范围）。被修改函数 / 组件的既有 JSDoc 与相邻注释也逐句对照最终行为，不只看新增行。
4. 用户可见文案承诺的行为已在本轮双端落地。
5. 行为上限 / 过滤条件 / 托管环境策略变更：已回扫代码注释、i18n 帮助文案、测试标题/夹具与 ADR/GLOSSARY；旧措辞已登记到 `adlo/scripts/check-stale-terms.mjs` 的 `STALE_TERMS`（代码树自动拦截）；文档类漂移已记入 P5 台账。

## 4c. 两轮循环审查（顺序门控，两轮都不可跳过）

**生成快照前门禁：** 每个修复轮跑 `pnpm --dir adlo/frontend run check:review`（workdir = 仓库根；静态 + Rust fmt/clippy，无 vitest / cargo test）；**仅当本轮所有 scope 零问题、准备进 R2 / 退出 P4 时**跑完整 `check:changed`（含受影响测试）。门禁失败先修，再生成快照，不把门禁可发现的问题交给审查子代理。

```powershell
# 中间轮（本轮还可能返工）：只跑静态项
pnpm --dir adlo run check:review
# 后续 rev：只覆盖上一轮快照以来的改动（review-snapshot 会打印可复制的 --since-state 命令）
pnpm --dir adlo/frontend run check:review:since -- --since-state "<out>/state-<phase>-rev<N>.json"
# 已提交的迭代也可用 `-- --base <last-rev-sha>`
```

**中间 rev 的测试策略**：只跑本轮改动相关的定向 `test:one`（不要每轮跑全量 related `review-tests`）；`review-tests:log` / 完整 `check:changed` 只在本次审查宣布零问题的候选轮（准备进 R2 / 退出 P4）执行，避免每个中间 rev 花 2–4 分钟重跑全量受影响测试。

**只有本轮已确定零问题（准备进 R2 / 退出 P4）时**，才在生成该快照前跑完整门禁：

```powershell
# workdir = 仓库根；check:changed 已含受影响 Rust crate 的 fmt/clippy/test，不要再叠加 check:rust:changed 或手动 cargo test
pnpm --dir adlo/frontend run check:changed      # 含受影响测试
# 若用 check:changed:log 启动：立刻 wait:logged 等它结束，期间不要并发跑其它 Rust / 完整测试命令
pnpm --dir adlo run check:changed:log && pnpm --dir adlo run wait:logged -- --name check-changed --tail 120
```

中间轮跑完整套件只会白烧数分钟（2026-11-26 实测 4 次完整门禁）；完整测试门禁留给最终快照，这是硬性完成条件。直接单跑 `check:rust:changed` 时若同工作树 `check:changed` 任务在跑，脚本退出 2 并提示先 `wait:logged`；把等待放在同一流程里，不要另起重复的 Rust 门禁。

**门控铁律：**

1. 两轮都必须跑（有变更时；无变更按 4b 跳过并记理由），每轮至少一次完整子代理派发。「自判干净」「改动小」「上一轮已删日志」都不算跳过理由。**自判 ≠ 审查通过**，只有子代理返回「零问题」才算通过。
2. **顺序门控：** R2 在 R1 零问题后启动；R1 与 R2 不并行。R1 循环达到「本轮零问题」并记入进度文件后，才允许进 R2；R2 达到「本轮零问题」才允许退出 P4。**派发 R2 前必须跑** `node adlo/scripts/check-review-gate.mjs --phase r2`；**进入 P5 前必须跑** `--phase exit`（R1 / R2 最新报告都须「需修复项：0」且 R2 至少一份）。门控非零时停下。
3. **每轮都是循环：** `审查（本轮范围）→ 4d 验证 → 4e 修复 → rev 递增并重生成最新快照 → 同范围复审`，循环到本轮零问题才放行。
4. **P4/P5 顺序硬约束：** `check-review-gate --phase exit` 通过并写入进度前，不得派发 P5 文档代理或修改任何文档 / README / 治理文件——这些文件也在快照覆盖内，提前修改会让 exit 报 `snapshots are stale`（必须先撤回文档改动、重跑 exit，再恢复文档）。R2 零问题候选轮通过 exit 后才启动 P5；exit 失败只修代码或门控，不先做文档。
5. **跨 scope 修复定向确认：** finding 的修复落在其它 scope 文件、本 scope diff 与上一 rev 逐字节相同时，`review-snapshot` 会把它列为 `targeted confirmation required`（并打印 `review:report create` 命令）；必须为该 scope 建 `<scope>-<phase>-rev<N>-report.md` 定向确认关闭，直到报告为 0，否则门控仍读取旧非零报告。

**本轮零问题：** 最新一次子代理审查经 4d 逐项验证后无「需修复」残留（误报 / 有据保留已记理由，且下一轮复审无异议）。「需修复」的完整判定见 `references/review-brief.md` §6。**进度文件 / 设计文档的事实漂移属 P5，写入 P5 台账即视为关闭，不阻塞零问题；代码注释 / i18n 的 low 仍按需修复计。** low 可一次批量修完，只复审一次。

- **R1 循环（正确性，不通过不进 R2）：** 按事项 / scope 派发（小 diff 合并规则见 `references/review-brief.md` §1），同一消息并行派发。**可写子代理只允许写指定报告文件，源码只读；只有只读代理时，要求它把完整报告放进返回消息、由主代理落盘。** 提示词只给 crafted context：`references/review-brief.md` 路径 + 本轮 manifest + 文件范围 + 要验证的上轮项 + 报告路径；不给完整会话历史或主代理推理，不用自审 diff 替代派发。覆盖双轴并分开标注：**Spec 轴**（对照进度文件 / 规格 / 工单 / ADR：需求缺失或部分实现、范围蔓延、实现错位）与 **Standards 轴**（仓库规约、判断项、气味基线、副作用与安全、预存问题、优化机会）；根因与正确性仍是核心。修完 rev 递增后仍用 R1 范围复审。**复审按 scope 增量派发**：`review-snapshot` 会打印/写入「与上一 rev 逐字节相同」的 scope；这些 scope 的最新零问题报告仍描述当前代码，只需复审有变化的 scope（门禁的快照新鲜度仍校验全部最新快照）。
- **派发范围互斥：** 同一文件只归一个 scope；共享文件（`App.tsx`、`BrowserPanel.tsx`、`shared/ipc/` 等）由主代理指定归属，其他 scope 只读上下文、不产出 finding；合并时仍去重。
- **R2 循环（清理，仅 R1 零问题后进入）：** 同样读 `references/review-brief.md`。即使 R1 已删日志 / 死代码，仍必须完整派发一次。覆盖：死代码、冗余守卫、根因修后多余的防御、应删 / 降级的诊断日志。不标：正当错误处理、系统边界验证、生产 warn / error 日志。修完 rev 递增后仍用 R2 范围复审，循环至零问题；R2 复审同样按 scope 增量派发（见 R1 的「复审按 scope 增量派发」）。
- **合并：** 去重（同文件同行同类留最详者）→ severity 降序。

## 4d. 主代理问题验证（修复前置，逐项必做并记进度文件）

**接收反馈协议（源自 `receiving-code-review`）：** 逐项按「读完 → 用自己的话复述要求 → 对照代码 / 调用链 / 运行事实验证 → 评估是否适用于本仓 → 回应（有据接受或技术性反驳）→ 逐项实施并测试」执行。先澄清所有不明确或相互关联的 finding 再动手；不表演式认同（不写「完全正确 / 感谢」），不盲目照单全收；技术上不成立就带证据 pushback，写清理由，下一轮派发时粘给子代理并允许其异议。与用户既有决策 / 架构决定冲突 → 停并问用户。**YAGNI 检查：** finding 要求新增防御、兼容层、抽象或「完整实现」时，先 grep 实际使用方与现有约束；无使用方 → 删除 / 简化，不扩写（用户明确要求除外）。

默认都要修，Critical / High 先修并阻断后续，仅下表情形可不修（仍须先验证：重读代码、核对调用链、排除误报与过期快照）：

| 情形                                                                       | 处理                                                         |
| -------------------------------------------------------------------------- | ------------------------------------------------------------ |
| 误报 / 过期快照假阳性                                                      | 不修，记理由                                                 |
| 用户特殊设计 / 正当防御 / 合理兼容（有注释 / 文档 / 提交佐证）             | 仍须检查优化空间；确认无改进才保留并记理由；无法确认则问用户 |
| 无用防御（根因修后多余、重复守卫）/ 不合理·偷懒兼容 / 非本次引入但在范围内 | 修（含预存与低级别问题）                                     |

「不修」理由写入进度文件，并在下一轮派发时粘进子代理提示词（子代理看不到其它上下文）；其可异议，成立则重估，循环至一致。

## 4e. 修复循环与升级

- 需走 grilling 轮次的情形（满足任一）：动核心架构 / 大重构 / 破兼容、业务决策无法自判、多套可行方案、新依赖或安全策略变更、无法判定是否用户特殊设计。**正文先给完整方案分析（逐套优缺点风险 + 推荐项），卡片只放本轮 frontier 的 2–4 个短选项。** 若属于重大 / 庞大改动或方向不明，停止在审查循环里硬改，按 §1.1 走 Matt 流程（`improve-codebase-architecture` / `wayfinder` → `grill-with-docs` → `to-spec` → `to-tickets` → `implement` / `implement-spec`），完成后重跑 P3 适用验证；若已定方案推翻 / 改变 ADR 或术语，记入 P5 待办台账（P4 不改文档）。
- 约束：只修验证通过的问题；守 `.agents/rules/` 与双端一致、i18n、无硬编码文本等治理；不带无关变更。按 阻断 / 安全 → 简单 → 复杂 顺序实施，一项一验证；low 可同轮批量修但每项仍须自测 / 删除性推演。
- **会话切分**：同一分支跨 rev 也按阶段切会话——每 2 个 review rev 或 R1→R2 / P4→P5 切换时，先运行 handoff 命令把当前 rev、报告、未关闭项、门禁状态与下一步追加到进度文件，再 handoff / 开新会话继续；不要依赖 token 阈值或等 Auto-compaction：`pnpm --dir adlo run review:handoff -- --progress <progress.md> --dir <out> --phase <phase> --rev <N> --write`。`review-snapshot` 在 rev ≥ 2 或进入 R2 时会打印 handoff 提醒。
- **测试缺口类 finding 一次补齐全分支**：修复「测试没锁住该修复」时，按 helper 的全部分支补用例（值域两端 / 缺失 / 损坏 / 两包线 / 依赖存在与否），不要只补报告举例的那一支，否则下一轮复审会继续发现同源缺口。
- 修复子代理提交前必须跑 `pnpm --dir adlo/frontend run check:review`（workdir = 仓库根；静态项 + Rust fmt/clippy，无测试），并把退出码写进修复报告。只跑定向测试就提交，会把绝对断言注释和未格式化 Rust 留到事后清理提交（2026-11-27 retro）。
- 每轮修完必须 rev 递增并重生成最新快照，并重跑同范围审查；同一问题 3 轮未解 → 停并报告等指示。

**Exit criteria：** 已批准收尾（P3→P4 门控通过，或从 P4 直进的已授权）**且** R1 零问题 **且** R2 零问题（先后达标，有进度文件记录；无变更跳过须记理由）**且**分级测试通过。任一轮未跑、未循环至零问题，都不算 P4 完成。

**最终状态证据：** 最后一次端到端 / 视觉验证之后又改了代码，必须在最终快照上重跑对应验证（浏览器 `getComputedStyle` / 真实二进制 / PTY），并在进度文件记录命令与时间；否则不算 P4 完成。
