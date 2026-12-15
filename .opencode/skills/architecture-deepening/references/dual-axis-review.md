# 双轴审查循环（Phase 4）

> 在本技能中，"双轴审查" = **Spec 轴 + Standards 轴**，每轮两轴都审、分开汇报、互不抵消；复用 `root-cause-to-close` P4 的快照 / 报告 / 顺序门控脚本与 `references/review-brief.md` 的仓库细则，直到所有 scope 在 R1 与 R2 都零问题。

## 1. 两轴定义

### Spec 轴（做对了需求吗）

对照 **需求真源**：进度文件、选中的加深机会（Phase 2 报告候选 + D# 记录）、Matt 流程的 spec / issue / 工单、相关 ADR。

- 选中的加深机会是否全部落地？有无缺失 / 部分实现 / 只改表面？
- 有无未要求的行为、接口、参数或范围蔓延？
- 已定方案是否忠实：module 边界、interface、seam 位置、adapter / 依赖类别、删除旧浅模块测试与包装是否按决定执行？
- 性能 / 资源目标与权衡是否兑现：改前/改后测量是否存在且可复现？预期收益是否被验证或如实标为假设？是否引入了未记录的新资源代价（内存、磁盘、启动、耗电、复杂度）？
- 测试是否在约定的公共接缝锁住用户可观察行为；性能/资源回归是否有测试或测量证据？

### Standards 轴（做得符合本仓标准和长期健康吗）

- **仓库规约**：根 `AGENTS.md`、`adlo/AGENTS.md`、`.agents/rules/`（`dev-rules`、`mandatory-testing`、`quality-gates`、`phase-boundary`、`hint-color-usage`、`rust-patterns`、`shell-encoding` 等）、`docs/development/project-engineering-constraints.md`、`docs/design-system/`（UI），以及 `review-brief.md` §2/§4 的规约与仓库专项。
- **判断项**：`.agents/rules/review-judgements.md` 全部条目 + `review-brief.md` §4.1–4.3 与 §5 必查项（异步状态、session-keyed 生命周期、托管运行时、IPC/JSON、i18n、a11y、分层、双端一致、未发布兼容等）。
- **气味基线**：`review-brief.md` §3 的 Fowler 气味（Mysterious Name / Duplicated Code / Feature Envy / Data Clumps / Primitive Obsession / Repeated Switches / Shotgun Surgery / Divergent Change / Speculative Generality / Message Chains / Middle Man / Refused Bequest）；明文规约优先，气味只是判断启发式，工具已强制的不重复报。
- **副作用与安全**：副作用范围、失败路径、并发/竞态/代际守卫、资源释放、数据丢失风险、权限/ACL/凭据、IPC 边界、WebView 安全、双端行为一致、i18n 与文案、性能副作用。
- **预存问题**：本次触及范围内原本就有的缺陷 / 脆弱模式；默认修（有注释/文档/提交佐证的合理设计除外，须记理由），不放过。
- **优化机会**：可验证的性能/资源/结构改进（如消除重复分配、减少 IPC 往返、合并重复订阅）；与本次目标相关的不要只记录；超出范围的大改记录并交用户。
- **死代码**：无调用方的导出/函数/字段/分支/资源/依赖；未被消费的 IPC/JSON 字段（镜像契约例外须注释说明）；过时测试/包装。
- **冗余守卫**：重复校验、重复条件、被上层保证后的多余分支、永远为真/假的防御条件；保留真正的系统边界校验。
- **多余的防御**：根因/重构后残留的兜底、无证据的兼容层、吞错/默认值掩盖问题、仅为假想场景的抽象；保留正当错误处理、系统边界验证、生产 `warn`/`error` 日志。

## 2. 与既有脚本的契约（复用 root-cause-to-close P4）

派发前先读 `../root-cause-to-close/references/review-brief.md`（§1 快照/只读约束/scope、§2 规约、§3 气味、§4 仓库专项、§5 强制项、§6 报告契约、§7 不修理由）。沿用其脚本与格式，避免门控/归档断层：

- 进度文件先写 `- P3→P4 用户批准：是（YYYY-MM-DD）`（或明确授权的 `不需要`），否则 `review-snapshot --phase r1 --rev 1` 拒绝。
- 定点 = 本次技能开始时的 HEAD（写入进度文件）；快照命令：
  ```powershell
  # 在仓库根执行；--scopes 按目录圈 scope（见 review-brief §1）
  node adlo/scripts/review-snapshot.mjs --phase r1 --rev <N> --base <start-sha> --progress <progress.md> --scopes <json|file>
  node adlo/scripts/review-snapshot.mjs --phase r2 --rev <N> --base <start-sha> --progress <progress.md> --scopes <json|file>
  ```
  先填 `claims-ack-<phase>-rev<N>.md` / `tests-ack-<phase>-rev<N>.md`（规则见 review-brief §1）；只审最新 rev 完整快照，不看增量、不用旧快照。
- 报告骨架（每 scope 每 rev 一份，phase ∈ r1|r2）：
  ```powershell
  pnpm --dir adlo run review:report -- create .review-diffs/<scope>-<phase>-rev<N>-report.md --scope <scope> --phase <phase> --rev <N>
  pnpm --dir adlo run review:report -- check .review-diffs/<scope>-<phase>-rev<N>-report.md
  ```
- 子代理：可写报告的 general-purpose / general；当前环境只有只读代理时允许返回完整报告由主代理按同一契约落盘；只读快照与工作区源码，**禁止改源码/配置、禁止 `git diff/log/show`、禁止跑测试套件**；只写自己的报告；自行启动的服务返回前必须终止；临时文件只写 `$env:TEMP` 或 `.review-diffs/tmp/`；只给 crafted context（brief 路径 + manifest + scope + 上轮项 + 报告路径），不给会话历史或主代理推理。
- 双轴派发：每个 scope 的审查必须同时覆盖两轴。可用两个并行子代理（Spec / Standards）或一个审查代理按两轴分别分析；**无论哪种方式，最终每个 scope 每轮合并为一份 `<scope>-<phase>-rev<N>-report.md`**（门控认 scopes 清单与单结论行）。finding 模板在 review-brief §6 基础上加一行 `- 轴：Standards / Spec`，category 可增加 `性能|资源`（或归 `优化`）；结论行机械契约不变：全文仅一处 `- 需修复项：N`。
- 门禁前中间轮只跑 `pnpm --dir adlo/frontend run check:review`（静态 + Rust fmt/clippy，无测试）；**仅当本轮所有 scope 零问题、准备进 R2 / 退出 P4 的最终快照前**才跑完整：
  ```powershell
  pnpm --dir adlo/frontend run check:changed
  pnpm --dir adlo run check:rust:changed
  ```
  全量测试 / `check:full` / `cargo test --workspace` 仍需用户批准。

## 3. 循环步骤（R1 → R2，顺序门控）

1. **R1 双轴循环（实现验收 + 全部 Standards 维度）**
   - 派发所有 scope（并行）；`review:report -- check` 验证报告；主代理逐项验证 finding（见 §4）→ 修复 → rev+1 重新生成 r1 快照 → 复审有变化的 scope（快照打印的 `## Scope changes` 可复用未变 scope 最新零问题报告）。循环到 **所有 scope 最新 r1 报告都 `需修复项：0`**。
   - 跑 `node adlo/scripts/check-review-gate.mjs --phase r2 --progress <progress.md>`；非零不得进 R2。
2. **R2 双轴清理循环（清理 + 残余优化）**
   - R2 同样双轴派发：重点审死代码、冗余守卫、多余防御、旧浅模块测试/包装残留、应删/降级的诊断日志、残余优化机会；Spec 轴确认清理未改变选中目标和性能/资源权衡。循环修复/rev+1/r2 重生成/复审直到全部 r2 scope 零问题。
   - 跑 `node adlo/scripts/check-review-gate.mjs --phase exit --progress <progress.md>`；要求 R1 与 R2 最新均零且报告结构合法、R2 至少一份；非零不得进 Phase 5。
3. **收口证据**：最后一次修改之后重跑受影响测试、适用 UI/桌面/后端验证与性能/资源复测（命令、输出、时间、环境写进度文件）；最终快照覆盖最终代码。文档漂移写入 P5 待办台账，不进 R1/R2 需修复项。

## 4. 接收反馈与修复（源自 receiving-code-review）

- 逐项：读完 → 用自己的话复述要求 → 对照代码/调用链/运行事实验证 → 评估是否适用本仓 → 回应（有据接受或技术性反驳）→ 逐项实施并测试。
- 先澄清所有不明确或相互关联的 finding 再动手；不表演式认同（不写「完全正确 / 感谢」），不盲目照单全收；技术上不成立就带证据 pushback，写清理由并在下一轮粘给子代理（允许其异议，成立则重估）。
- 与用户既有决策 / 架构决定冲突 → 停并问用户。
- **YAGNI 检查**：finding 要求新增防御、兼容层、抽象或「完整实现」时，先 grep 实际使用方与现有约束；无使用方 → 删除 / 简化，不扩写（用户明确要求除外）。
- 默认都要修；Critical / High 先修并阻断后续；按 阻断/安全 → 简单 → 复杂 实施，一项一验证；low 可同轮批量修但每项仍须自测 / 删除性推演；测试缺口类 finding 一次补齐同源全部分支。
- 仅以下可不修（须先验证并在进度文件记理由，下一轮粘给子代理）：误报 / 过期快照假阳性；用户特殊设计 / 正当防御 / 合理兼容（有注释/文档/提交佐证且无改进空间）；无法确认则问用户。「无用防御 / 偷懒兼容 / 范围内预存问题」必须修。
- 修复子代理提交前必须跑 `pnpm --dir adlo/frontend run check:review`（静态项 + Rust fmt/clippy，无测试）并把退出码写进修复报告；每轮修完 rev 递增并重生成最新快照；同一问题 3 轮未解 → 停并报告等指示。
- 重大/庞大改动或架构级发现 → 停审查循环，按 `SKILL.md` Phase 3 / `matt-flow.md` 回 Matt 流程处理，完成后重跑验证再从新 rev 进双轴审查。
