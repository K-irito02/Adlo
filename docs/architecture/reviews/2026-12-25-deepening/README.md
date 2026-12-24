# 2026-12-25 · 加深深度审查

> 摘要：按台账 `open` top（重验 B-25 已在 12-19 落地）+ 冷区走查（更新 / 运行活动 / 编辑器 / 发布打包 / 主题国际化）为范围，逐项重验 `file:line` 与实测，产出 3 个 deepening 候选（2 Strong / 1 Worth exploring），顶部建议先做 01（WebView2 启动参数单源）。

## 怎么看

- 报告：[architecture-review.html](./architecture-review.html)（暗主题，自包含；Tailwind 与 Mermaid 走 CDN，图形需联网渲染）。
- 每条候选都含：before/after 图、files、problem / solution、wins，以及「用大白话说」与「after 之后，请这样验」两段，方便落地后逐项复核。
- 报告里的 `file:line` 以 `slot-1 @ e07927281`（2026-12-25）为准。
- 进度文件：`docs/architecture/deepening/2026-12/progress-2026-12-25-023126.md`（候选卡、实测数字与后续决策落盘于此）。

## 候选与状态

| # | 候选 | 强度 | 依赖类型 | 状态 |
| --- | --- | --- | --- | --- |
| 01 | WebView2 启动参数收成一个真源，补回 `--allow-file-access-from-files`（B-20） | Strong | in-process | 已落地（`3b54e789b`） |
| 02 | 剩余 3 个门禁脚本的 `--base` 解析收进 shared `parseBaseArg`（B-06） | Strong | in-process | 已落地（`8db3137a7`） |
| 03 | dev-status 实例探针收一份：一次 netstat 表 + 精确端口匹配（B-05） | Worth exploring | local-substitutable | 已落地（`6ac875d02`） |

状态取值：未开始 / 进行中（分支名）/ 已落地（提交）/ 已否决（ADR 或理由）。

> 2026-12-25：用户选择「全选 · 按推荐顺序 01 → 02 → 03」；grilling 决策 Q2–Q4 均取推荐 A（写入进度文件）；3 项已按顺序 TDD 落地（`3b54e789b`、`8db3137a7`、`6ac875d02`），P3 验证通过，待用户批准进入 P4 双轴审查。

## 本轮范围与依据

- 范围：台账 `open` top（B-06 / B-20 / B-25 → B-25 已核为 12-19 轮 C10 `c5b6b9f06` 落地，顺位取 B-05）+ 冷区走查（更新 / 运行活动 / 编辑器 / 发布打包 / 主题国际化）。
- 冷却：最近 2 轮 landed 模块（12-19 终端 / 浏览器 / 存储设置 / CDP / 门禁 changed-set / 后端 offload / 剪贴板 / 前端轮询；12-20 性能遥测）不出新卡；本轮 3 项均为台账既有 open 项。
- 证据：`main.rs:85-87` 参数串缺 flag + wry 0.55.1 环境变量优先级（已查 wry 源码与 WebView2Feedback）；3 个门禁脚本本地 parser 未迁移（`check-bridge-parity.mjs` 已由 `020de8e2d` 迁移）；`dev-status` netstat 实测 27.4–28.9 ms / 次、`:51730` 误配已验证。
- 决策约束已核对：ADR-0022（本地文件信任 / WebView2 参数一致）、ADR-0026 / 0027 / 0028（更新与发布）、`quality-gates.md`、`review-judgements.md`。
- 冷区结论：更新 / 运行活动 / 发布打包 / 主题国际化未发现进轮候选；编辑器仅 `cmScrollSync.ts` 同文件重复（micro，记台账 B-28）。

## 审查与收口（2026-12-25）

- 固定点 `origin/slot-1` = `e07927281`；快照体系 `.review-diffs/`，单 scope `deepening-round`，20 个代码文件（7 个 docs 留 P5）；R1/R2 各两轮，两轴均用全新上下文子代理并行。
- **R1 双轴（Standards + Spec）**：
  - rev1：Standards 2（medium 1 SAFETY 单线程时序 / low 1 `dev-status` 单次快照测试未锁单次调用）+ Spec 3（low 2 同上 SAFETY 时序、`run-project-surface` 2xx 空正文 token 语义、`dev-probe` JSDoc 过度承诺）→ 合并 4 项（medium 1 / low 3）→ 修复 `f51025e5e`。
  - rev2：Standards `no actionable defects`、Spec `all 3 candidates meet their cards`（F1–F4 全关）；合并报告 `.review-diffs/deepening-round-r1-rev2-report.md`。
- **R2 双轴（清理 / 冗余防御）**：
  - rev1：Standards 3 low（`dev-instance` 未使用 `spawn` 导入、`main.rs` 注释把 `tauri.conf.json` 说成共用来源、`check-gate-composition` 标题仍写 `parseBaseArg`）→ Spec 0 → 修复 `77ddd5333`。
  - rev2：Standards `no actionable defects`、Spec `all 3 candidates meet their cards`（F1–F3 全关）；合并报告 `.review-diffs/deepening-round-r2-rev2-report.md`；`check-review-gate --phase exit` OK。
- **最终确认**：`check:changed`（base `merge-base`，e07927281..HEAD）OK；修复轮 `check:round` OK；定向测试 26 / 52 node + 4 Rust 通过；`dev:status` 冒烟正常。
- **optional 未修（记录理由）**：见两轮合并报告「记录不修」（`browser_webview_setup.rs:51` 重导出按 Q2=A 保留、`args_for` 可见性、探针边界归一与可选测试加固、预存注释漂移等）；C1 桌面本地 HTML 探针待用户 / 后续 e2e 实跑。
- **归档**：最新 R1/R2 报告与 `scopes.json` 归档于 `docs/architecture/deepening/2026-12/reviews/progress-2026-12-25-023126/`。

## 下一步

1. 3/3 已落地并完成 R1/R2 双轴收口与最终 `check:changed`；复验按每张卡片的「after 之后，请这样验」走桌面 / 浏览器链路（C1 桌面本地 HTML 探针建议由用户或后续 e2e 补证）。
2. 本分支提交未推送；如需合并 / 推送请由用户确认（`merge --ff-only` + `push:both` 等以并行开发技能为准）。
