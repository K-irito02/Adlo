# Phase 5 文档同步与 Phase 6 清理归档（architecture-deepening 自包含）

> 本文件是 `architecture-deepening` Phase 5 / Phase 6 的唯一细则真源，不依赖 `root-cause-to-close` 的 P5 / P6。进度文件位于 `docs/architecture/deepening/YYYY-MM/progress-YYYY-MM-DD-HHmmss.md`（模板 `docs/architecture/deepening/_template.md`）。

## 1. Phase 5：文档同步

逐类表态「需要 / 无需 + 理由」记入进度文件（不可只写「变更小」跳过）：

| 类别 | 范围 / 落点 |
| --- | --- |
| 规则 | `.agents/rules/`（三目录同步 + 哈希校验） |
| 技能 | `.agents/skills/`（改动后跑 `agents:mirror`，必要时 `skills:docs` / `check:skills-worktrees`） |
| 治理 | `AGENTS.md` / `adlo/AGENTS.md` / `CONTEXT.md` |
| 领域模型 | `GLOSSARY.md` / `docs/adr/`（涉术语或 ADR 时必须调用 `domain-modeling`） |
| 根文档 | 仓库根 `README.md` / `CONTRIBUTING.md` / `RULES.md` / `SKILLS.md` 等 |
| 架构 / 开发 / 分析 | `docs/architecture/` / `docs/development/` / `docs/analysis/` |
| 设计 / 运维 | `docs/design-system/` / `docs/operations/` |
| 沉淀 | `docs/knowledge-base/` |
| 工程基线 | hooks / capabilities / 配置基线（`cargo` / `clippy` / `rustfmt` / `editorconfig` 等） |
| 本技能归档 | `pnpm --dir adlo run docs:index -- --root docs/architecture/deepening/current --month <round>` 更新当前轮 `README.md`；结算时链接回 `docs/architecture/reviews/deepening-progress.md` |

- 加深决策、interface / seam / adapter 选择与性能 / 资源权衡写入对应 `docs/architecture/`、`docs/knowledge-base/`、ADR 或 `GLOSSARY.md`。
- 同步轮次 `README.md` 状态表 / 审查处置、`docs/architecture/reviews/README.md` 轮次与能力域表。
- 性能 / 资源测量结论（命令 / 环境 / 数字）写进度文件与对应文档。
- 行为、术语或契约变化按 `domain-modeling` 同步 `GLOSSARY.md` 与 `docs/adr/`。
- 本轮删除或改名模块 / 键时，把旧标识符与已淘汰措辞登记到 `adlo/scripts/check-stale-terms.mjs` 的 `STALE_TERMS`（允许行尾 `stale-term-allow`），避免旧名回潮到注释与测试标题。

**Exit criteria：** 十类逐项表态；更新文件列出；规则 / 技能 / 规则镜像三目录哈希一致；`docs:index` 已重跑；轮次 README 与关键决策 / 性能证据已同步。

## 2. Phase 6：清理 + 归档总结

- **顺序铁律：** 最终门禁 / 测试通过后再清理；门禁返工产生新改动时，先重跑同范围双轴审查并重做最终验证。
- **清理：** 仓库根执行 `node adlo/scripts/cleanup-retro-artifacts.mjs --apply`（`.adl-logs/` 超 7 天文件与 `debug-logs*`，保留最新 `adl-server-logs*.txt`；根 `test-artifacts/` 超 3 天文件；`.playwright-cli/`）；`[DBG-` 清零；本次 Temp 探针产物用 `--temp-dir` + `--temp-prefix` 显式清理；破坏性操作先问用户。
- **审查报告归档（必做）：** Phase 4 已执行双轴审查时：
  1. 运行 `node adlo/scripts/archive-review-reports.mjs --progress <progress.md> --cleanup`，将最新 R1 / R2 报告与同轮文件移至 `docs/architecture/reviews/<progress-stem>-deepening/`，清理 `.review-diffs`。
  2. 运行 `node adlo/scripts/check-review-gate.mjs --phase p6 --progress <progress.md>`，必须返回 OK；归档目录由进度文件所在目录推导。
  - 仅本轮确实未执行双轴审查（例如未启动 Phase 4）时，在进度文件写明「未执行双轴审查 + 原因」，不伪造报告；不得以 `.review-diffs` 没有报告为由跳过已执行审查的归档。
- **轮次目录不删除：** `docs/architecture/reviews/<date>-<slug>/`（`architecture-review.html`、`README.md`、`plan.md`）是入库归档产物。
- **提交与总结：** 按 `type(scope): summary` 提交（不 push，不绕过 pre-commit；中文提交信息用 `git commit -F <文件>`）。总结只读进度文件 + 轮次 README，输出收尾表：审查写「双轴审查 R1/R2：N 轮收口（`no actionable defects` / `all N candidates meet their cards`）」，保留性能 / 资源行（改前→改后证据与环境），记录轮次 README 路径、工作树是否干净与是否已推送。

**Exit criteria：** 清理清单全部勾选（或未审查原因已记）；归档门控 OK；提交完成；总结表已输出；轮次 README / 索引 / 进度文件一致。
