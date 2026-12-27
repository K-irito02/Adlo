# R1 rev3 审查报告 — deepening-round（deepening-round）

## 范围

- 固定点：`origin/slot-1` = `6c62463738b3e3a7745473e328570a2ccb8200bd`；R1 rev3 快照 `.review-diffs/manifest-r1-rev3.md`（base origin/slot-1，33 commits / 143 files 全量快照；复审 delta：rev2 `07b72e4b0..3ebf89555` = 仅测试标题提交 `3ebf89555`）。
- 候选映射：01 `5a6b3de88`；02 `6cd12243f`；03 `433e84c43`；04 `a4a7c9b78`；05 `85a437809`；06 `d16da77a6`；07 `d860f3ec4` + `a5db96859` + `bd72bc50e`；08 `a9786690f` + `4a1fc6ba2`；09 `110b63a84` + `63e430381`；10 `0084f21db` + `cb7e1f235`；11 `d2126d80a`；12 `f25c2be67`；可选 `eaf50a58c`（03 SDK 内置身份说明）。
- 两轴各自独立、全新上下文并行派发；只读源码，只写各自 findings 文件。最终 findings：`.review-diffs/standards-r1-rev3-findings.md`（Standards）与 `.review-diffs/spec-r1-rev3-findings.md`（Spec）。

## 上轮问题关闭情况

### Standards 轴
- rev1 F1（diagnostic baseline 空串）— 已关闭：`diagnostic.ts` 恢复 wire 空串→null 并补回归用例（`63e430381`）。
- rev1 F2（无消费者导出 / 重复测试）— 已关闭：`adl-env` deps/config 可见性收紧、`adl-hosted`/`webapp-host` 重复 helper/导出/测试清理、TS 未用别名与 re-export 删除（`63e430381` / `cb7e1f235`）。
- rev1 F3①–④ — 已关闭：`pluginDropResolver` JSDoc 对齐 null/invalid 行为（`63e430381`）；`changed-gate-plan` 口径注释修正（`a5db96859`）；`default_browser` 用例锁定 writes→notify→ShellExecuteW→status read（`cb7e1f235`）；webapp-host 端口顺序用例改名限定 helper 层并注释生产入口 wiring（`cb7e1f235`）。
- rev2 F1（`changed-gate-plan.test.mjs:155` 标题夸大 Rust 断言）— 已关闭：标题改为 empty changes skip Rust-only scans，9/9 用例通过（`3ebf89555`）。
- 结论短语：`no actionable defects`；需修复项 0（critical 0 / high 0 / medium 0 / low 0）。

### Spec 轴
- rev1 F1(medium, 07 门控计划/ pre-commit 单一真源) — 已关闭：`changed-gate-plan.mjs` 完整类别/步骤/测试计划，`pre-commit-plan.mjs` + `.husky/pre-commit` eval 共享分类器，行为/parity 测试（`a5db96859`）。
- rev1 F2(low, 07 docs-only/TS-only 测量) — 已关闭：docs-only 22,865→6,409 ms（7→18 skipped），TS-only 57,321→37,945 ms（4→10 skipped），exit 0，已写入进度并诚实说明含 lint/typecheck 时间。
- rev1 F3(low, 01 PluginSearchMode 重算) — 已关闭：`pluginStatusCounts` / `filterPluginSearchResults` 下沉 `pluginTreeModel.ts` + `useMemo` + 行为测试（`bd72bc50e`）。
- rev1 F4(low, 08 git 结果复用) — 已关闭（按允许方式记录延后，进度文件说明 YAGNI 与实测已达秒级目标）。
- rev1 F5(optional, 03 SDK 内置身份限制) — 已修：SDK 新增 `BUILTIN_TRANSLATE_PLUGIN_ID` / `PLUGIN_BUS_PLUGIN_ID_RESTRICTIONS` + parity 测试 + README 表述（`eaf50a58c`）。
- rev3 delta 仅测试标题改动，无 Spec 影响；结论短语：`all 12 candidates meet their cards`；需修复项 0（critical 0 / high 0 / medium 0 / low 0）。

## 新增发现

- Standards：无新增可执行缺陷（rev3 仅复核 `3ebf89555`，未引入回归）。
- Spec：无新增可执行缺陷（12/12 候选仍满足卡片）。
- 记录不修（optional，不阻塞收口，均已在 rev2 findings「记录不修」列出）：SDK README API 表补 `BUILTIN_TRANSLATE_PLUGIN_ID` 符号名；`check-changed.mjs` `plan.testPlan.run` 冗余守卫与 `changed-gate-plan.mjs` `steps.tests` 同义字段；`pre-commit-plan` 单测标题轻微超出样本范围；`adl-env/config.rs` `source_for`/`slot_mut` 同构 match 合并；`changed-gate-plan` `README_PATH` 可收窄；`pluginTreeModel` 注释指向用例名；webapp-host 端口顺序 helper 级锁定。以上为低价值文档/重构项，按 round README 记录理由保留。

## 结论

- 需修复项：0
- critical：0
- high：0
- medium：0
- low：0
