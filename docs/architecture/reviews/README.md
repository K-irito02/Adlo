# 审查与取证中心

**交付报告**在 `architecture/reviews/<日期>-<slug>/`；**过程证据**按轮次或主题归在这里，只保留一个文件版本。文档整理不改写当时的技术结论、基准或原始证据。当前设计见 [当前架构](../current/README.md)，行为/术语改变后同步 ADR 与 GLOSSARY；报告中旧的源码锚点按该轮范围判断，不能自动当作现行接口。

| 入口 | 内容 |
| --- | --- |
| [进度索引](./deepening-progress.md) · [执行模板](./_template.md) · [机会台账](./reusable-ledger.md) | 轮次的文档/审查导航、进行中流程模板和后续候选；Phase 1 从台账选且回填，不在历史报告里现场造候选 |
| [R1/R2 审查约束](../../../.agents/skills/architecture-deepening/references/dual-axis-review.md) · [报告格式](../../../.agents/skills/architecture-deepening/references/scan-and-html.md) | 现行审查与报告的规范；只读原始归档，不反向维护旧规格 |
| [网页取证](./browser/webview2-profile-and-events.md) · [身份取证](./browser/webview2-tauri-identity.md) · [搜索风险](./browser/search-risk.md) · [嵌入模式与路线](./browser/embedded-browser-patterns.md) | 外部证据原件已合并到主题目录；Adlo 现行产品策略在浏览器架构，不把历史建议或未证实项当权威 |

## 结算轮次：从结论找证据

交付文件固定在每个历次轮目录的 README、plan 与 `architecture-review.html`。过程证据在 `progress-<时间>-deepening/` 根放相应进度与 `scope-manifest.json`，在 `reviews/<progress-stem>/` 放该轮最新 R1 / R2 报告。早期的 R1 rev2 和 rev3 为不同来源保留，不改写成假同名，也不删除归档。

| 日期/轮次 | 交付与计划 | 进度与复核证据 |
| --- | --- | --- |
| 2026-12-14 | [报告](./2026-12-14-deepening/README.md) · [计划](./2026-12-14-deepening/plan.md) | [HTML 归档](./2026-12-14-deepening/architecture-review.html)；本轮状态以报告为准 |
| 2026-12-17 | [报告](./2026-12-17-deepening/README.md) · [计划](./2026-12-17-deepening/plan.md) | [进度](./progress-2026-12-17-190412-deepening/progress-2026-12-17-190412.md) · [审查](./progress-2026-12-17-190412-deepening/reviews/) |
| 2026-12-19 | [报告](./2026-12-19-deepening/README.md) · [计划](./2026-12-19-deepening/plan.md) | [进度](./progress-2026-12-19-195722-deepening/progress-2026-12-19-195722.md) · [审查](./progress-2026-12-19-195722-deepening/reviews/) |
| 2026-12-25 | [报告](./2026-12-25-deepening/README.md) · [计划](./2026-12-25-deepening/plan.md) | [进度](./progress-2026-12-25-023126-deepening/progress-2026-12-25-023126.md) · [审查](./progress-2026-12-25-023126-deepening/reviews/) |
| 2026-12-26 早 | [报告](./2026-12-26-deepening/README.md) · [计划](./2026-12-26-deepening/plan.md) | [进度](./progress-2026-12-26-064713-deepening/progress-2026-12-26-064713.md) · [审查](./progress-2026-12-26-064713-deepening/reviews/) |
| 2026-12-26 晚 | [报告](./2026-12-26-deepening-b/README.md) · [计划](./2026-12-26-deepening-b/plan.md) | [进度](./progress-2026-12-26-230650-deepening/progress-2026-12-26-230650.md) · [审查](./progress-2026-12-26-230650-deepening/reviews/) |
| 2026-10 环境依赖 | [原实施记录](../../root-cause-to-close/2026-10/progress-2026-10-23-230432.md) | [当前设计](../current/env-dependencies.md) |

报告列候选强度、锚点与执行判断；每个轮目录自己的 README 是**当时**状态表。新候选只要在机会台账标记 `scheduled` 并记录轮次即可，不再把「所有候选」和「能力域」两份明细作为长期维护列表复制到每处。网页/图形细节只在规范中规定；比较以当轮和后续 ADR 为准。

## 如何复查与归档

- 按轮次读：[交付报告视角](./2026-12-17-deepening/README.md) → `plan.md` → HTML 里的 before/after；追溯实现时查相应进度、审查和有效提交。HTML 是保留的可视化快照，可能引用当时行号，不能拿行号重新定位现行文件。代码现已移动时用模块名/ADR 搜索。
- 写新 `architecture-deepening` 轮次在 `deepening/current/<round>/progress-YYYY-MM-DD-HHmmss.md` 落盘（模板在审查中心）；`docs:index -- --root docs/architecture/deepening/current --month <round>` 只更新对应的 `README.md`。`/process` 当前文档不是现成一次新轮的全部交付结构，需要对应报告目录时按技能流程创建。
- 结算由 `archive-review-reports.mjs --progress <path> --cleanup` 移回 `reviews/` 下唯一目录；清单在同轮根，报告在 `reviews/<progress-stem>/`。P6 以 `check-review-gate.mjs --phase p6 --progress <path>` 确认证据，再更新[进度索引](./deepening-progress.md)及当前轮状态；新轮台账仍只有一份。版本不改写，不保留另一份 `deepening/<月份>/reviews` 镜像。
- `docs:index --month <YYYY-MM>` 仍用于根因进度。架构加深的 `--root` 与历史月选择分开；既有归档只读，`check:review-gate` 和 `check:review-html` 是门禁工具，按工具当前输出验证，历史未独立重渲染时不伪造通过证据。
- 同类旧审查目录查不到时从本索引和提交历史定位；不要把审查文档重新分散回 `core`、`features`、`cross-cutting` 或 `analysis`。具体程序见 [实现脚本](../../../adlo/scripts/docs-index.mjs)、[归档脚本](../../../adlo/scripts/archive-review-reports.mjs)及 [架构加深技能](../../../.agents/skills/architecture-deepening/SKILL.md)。
