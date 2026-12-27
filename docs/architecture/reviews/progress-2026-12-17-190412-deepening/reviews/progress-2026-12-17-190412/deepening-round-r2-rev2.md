# R2 rev2 清理审查报告 — deepening-round（deepening-round）

## 范围

- 固定点：`origin/slot-1` = `6c62463738b3e3a7745473e328570a2ccb8200bd`；R2 rev2 快照 `.review-diffs/manifest-r2-rev2.md`（全量 37 commits / 143 files 快照；复审 delta：R2 rev1 `3ebf89555..HEAD` = `086e192d1`、`e86e95126`、`d23ff2def`）。
- 两轴独立、全新上下文并行；findings：`.review-diffs/standards-r2-rev2-findings.md`（Standards）、`.review-diffs/spec-r2-rev2-findings.md`（Spec）。

## 上轮问题关闭情况

### Standards 轴
- R2 rev1 F1（死代码/仅测试导出）— 已关闭：`check-source-assertions.mjs` 删除未用 `execFileSync`/`git()`/`--base` 注释；`skills-worktrees-sync.mjs` 删除无生产调用方的 `newestMtimeMs` 及其单测（mtime 覆盖由 `buildDesiredTree` 测试承担）；`envDeps.ts` 删除仅测试导入的 `ENV_VERSIONLESS_KEYS`/无消费派生字段，测试改由描述符表断言。
- R2 rev1 F2（失效/损坏注释）— 已关闭：`mock-env.ts` 注释改为 EnvStatus 代表态不写死键数；`pluginTreeModel.ts` 引用改为真实用例标题；`EnvDepRow.tsx` 删除混入韩文乱码。
- R2 rev1 F3（门控计划冗余字段/守卫、`--base` 解析重复）— 已关闭：`changed-gate-plan.mjs` `steps` 收窄为实际消费字段，删除重复 `steps.tests`/`files.srcChanges/cssChanges`，`check-changed.mjs` 统一消费 `plan.testPlan` 并合并重复守卫；`scripts/lib/git-scope.mjs` 新增共享 `parseBaseArg`（`--base <ref>`/`--base=<ref>`、拒绝缺值/空值/未知参数/`--` 后跟值），替换 8 个脚本本地副本（含 `check-source-hygiene` 内联版与 `check-vendored-pristine` 旧 `parseBase`，移除 `rawBase` 别名），新增 `git-scope.test.mjs` 用例与 gate 组合测试。
- 结论短语：`no actionable defects`；需修复项 0（severity 0/0/0/0）。

### Spec 轴
- R2 rev1 F1（`dsh.ts:295` 预发布注释）— 已关闭：注释改为预发布桶首（semver 降序、不读取 dist-tags），与 ADR-0042 / Rust 语义一致。
- R2 rev1 F2（`check-source-assertions.mjs` 遗留 helper 与 `--base` 声明）— 已关闭：同 Standards F1，脚本实跑 `OK (676 test files)`。
- 清理为等价变换或纯清理，未改变 12 个候选行为/验收/性能声明；`all 12 candidates meet their cards`；需修复项 0（severity 0/0/0/0）。

## 新增发现

- 无新增可执行缺陷。
- R1/R2 记录不修的 optional 项（`source_for`/`slot_mut` 重构、`depLabels` 类型弱化、SDK README 未列 `BUILTIN_TRANSLATE_PLUGIN_ID` 符号、`pre-commit-plan` 单测标题措辞、`README_PATH` 可收窄、`EnvironmentSettings` 注释可指向 `ENV_DEPENDENCY_KEYS`、`default_browser` 注册表部分失败预存行为、webapp-host helper 级端口顺序锁定）按原样保留，理由见 `.review-diffs/standards-r2-rev1-findings.md`「记录不修」。

## 结论

- 需修复项：0
- critical：0
- high：0
- medium：0
- low：0
