## 范围

- scope：scripts
- phase：r2
- rev：1
- 审查文件：`adlo/scripts/worktree-{disk,env,registry,session,sessions}.mjs` 及对应 `.test.mjs`（共 10 个；完整 diff 对 base `d05af5def`）。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-23-202553.md` 事项 1–4。
- 配套快照：`.review-diffs/manifest-r2-rev1.md`、`tests-r2-rev1.md`、`tests-ack-r2-rev1.md`。
- Spec 结论：四项需求与进度决策一致，未发现缺失、范围蔓延或实现错位。R2 清理审查覆盖：无只写不读字段、无未用导出/参数、无根因修复后残留的多余防御或重复兼容层、无应删/应降级的调试 `console.log`；命令行输出均为生产 CLI 状态/提示（`worktree:env` 的 NOTE 与阻塞消息走 stderr，`worktree-session` / `worktree:disk` 的 NOTE/SKIP 提示为既有 stdout 契约），`try/catch` 与 `fs.existsSync`/`statfsSync` 判断属正当错误处理与系统边界验证，不列为 finding。新增/改名 16 条用例已按删除性推演与 `tests-ack-r2-rev1.md` 逐条核对（未运行测试套件，按简报口径仅做读码推演）；每条的断言都能对应到具体修复行，未发现空断言、失效标题或只锁源码正则的新用例。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 R2 finding（R2 rev1 首审）。
- R1 rev4 已零问题关闭：R1 rev1 F1–F4 及 rev2/rev3 发现均已修复并在 rev4 复核，本轮完整复审确认修复仍在位、未回退。
- R1 记录不修项复核（均维持不修，无新增 finding）：
  - `worktree-env.test.mjs` 两条既有 `readFileSync` 源码正则用例（缺失 registry 提示、`--all` 技能漂移接线）：成立；仅 import 由 `readFileSync` 改为 `fs.readFileSync`，用例本身既有且不属本轮新增接线，本轮新增 env 行为由两个临时 git 工作树子进程用例覆盖。
  - `worktree-env.test.mjs` own 优先断言：结论成立且更稳定；实际实现 `own = active.find(({ record }) => record.owner === selfSession)` 按 owner 查找而非依赖 `readdirSync` 顺序，夹具名 `a-foreign.json` / `z-mine.json` 仅作可读性排序（R1 的“依赖目录顺序”理由可不采用，但不构成 finding）。
  - `worktree-disk.mjs` 头注释句式与 `usageText()`：成立；二者与 `describeWorktree` / `optionalSize` 行为一致（存在未测量显示 `—`、缺失显示 `0 B`、报告按 `--include-*` 扫描、`--clean` 只测待删、`--dry-run` 不测大小）。
  - `worktree-session.mjs` stale NOTE 读取 `entry.record.session` 未回退 `entry.name`：成立；与同文件既有 `record.session` 取值方式一致，生产 `claim` 写入的 registry 记录始终带 `session` 字段。
  - `staleClaimNotices` 对理论 null 不兜底：成立；`readActiveSessions` 用 `ageMs >= STALE_AFTER_MS` 标记 stale，`stale` 非空时 `staleTakeoverHint(stale)` 默认阈值同为 `STALE_AFTER_MS`，必返回回收命令，无生产路径为 null。
- 另核 `worktree-disk.mjs` 既有 `--keep-node-modules` CLI 兼容别名：仅属既有命令行参数别名且由 `parseArgs` 测试覆盖，本轮 diff 未新增/修改，也非数据格式兼容层，保持不修。

## 新增发现

- 无。

## 记录不修

- 上述 R1 记录不修项经本轮复核全部维持，理由见「上轮问题关闭情况」。
- `docs/**`、治理文档与进度文件的事实/措辞同步仍留 P5 统一处理，不在 R1/R2 需修复项范围。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
- critical：0
- high：0
- medium：0
- low：0
