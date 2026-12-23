## 范围

- scope：scripts
- phase：r2
- rev：2
- 审查文件：`adlo/scripts/worktree-env.test.mjs`、`adlo/scripts/worktree-session.test.mjs`（相对 base `27aa614d9` 各 1 行：`makeEnvWorktree()` / `makeSessionWorktree()` 对 `fs.mkdtempSync(...)` 结果包一层 `fs.realpathSync`）。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-23-202553.md`「推送后 CI 失败返工」。
- 配套快照：`.review-diffs/manifest-r2-rev2.md`、`adlo_scripts_worktree-env.test.mjs-r2-rev2.diff`、`adlo_scripts_worktree-session.test.mjs-r2-rev2.diff`。
- 双轴核对：
  - Spec 轴：需求是修复 GitHub Windows runner 8.3 短路径（`RUNNER~1`）下夹具 `record.worktree` 与子进程 `git rev-parse --show-toplevel` 长路径不相等导致注册表登记被过滤的 5 条用例失败。两处夹具均在创建临时目录后立即取真实路径，所有派生路径（`worktree`、`sessions`、`script`、子进程 `cwd`）与写入注册表的 `worktree` 字段继承同一规范路径，与 git toplevel 恢复相等。改动最小、无缺失、无范围蔓延、无实现错位；生产脚本未改。
  - Standards 轴：无新增注释/导出/分支/日志/异常捕获，无文字断言漂移；`fs.realpathSync` 紧邻 `mkdtempSync`，目标目录刚创建必存在，不需要额外防御或回退。既有测试标题与断言仍逐条一致（`worktree:env ignores stale claims...` / `blocks fresh foreign claims...`、`claim ignores stale claims...` / `check ignores stale claims...` / `fresh foreign claims still block claim and check`）。两个夹具的返回值 `base` 仍是同一真实目录，`finally` 的 `fs.rmSync(fixture.base, ...)` 清理同一路径，无目录或符号链接残留。`pool-worktrees/slot-1` 布局未变，不影响 `sessionsDirFor` 判定。
- R2 清理审查（完整派发）：本轮 diff 无死代码、无只写不读字段、无未用导出/参数、无多余防御/冗余守卫、无可删或降级日志、无新增复杂度；两文件各自一行的 `fs.realpathSync` 是修复路径规范化失配的最小改动，不构成可提取/应删的重复。既有 `makeEnvWorktree` / `makeSessionWorktree` 夹具函数体的相似属既有布局，不在本轮变更范围。
- 测试有效性（删除性推演）：回退这两行后，在 `os.tmpdir()` 为 8.3 短路径或符号链接路径的环境（CI Windows runner / macOS `/var`）中 `record.worktree` 与 git toplevel 失配，`worktree-session.test.mjs` 的 `check ignores stale claims and prints the reap hint`、`fresh foreign claims still block claim and check` 与 `worktree-env.test.mjs` 的两个子进程用例会因读不到 active claim 而退出码/输出断言变红（对应 CI 失败）；本地长路径环境不复现属环境差异。未运行测试套件，按简报口径仅做读码推演。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 R2 finding（R2 rev1 零问题；本轮仅新增 CI 路径夹具修复）。
- R1 rev5 已零问题：本轮完整复核其结论仍成立，两处 `fs.realpathSync` 在位、无回归。
- R1 记录不修项复核（均维持，无新增 finding）：
  - `worktree-disk.test.mjs` 等其他脚本测试仍使用裸 `fs.mkdtempSync`：不涉注册表 `record.worktree` 与 git toplevel 相等比较，CI 未暴露失败，不属本轮 diff。
  - `worktree-env.test.mjs` 两条既有 `readFileSync` 源码正则用例：属既有接线守卫，本轮未改动，新增行为由临时 git 工作树子进程用例覆盖。
  - 既有 `worktree-session.mjs` stale NOTE 取值、`staleClaimNotices` 不兜底理论 null、`worktree-disk.mjs` 头注释句式等 R1 记录不修项：本轮未触及，理由同 R2 rev1 报告。

## 新增发现

- 无。

## 记录不修

- 上述 R1 记录不修项经本轮复核全部维持。
- `docs/**`、治理文档与进度文件的事实/措辞同步留 P5 统一处理，不在 R1/R2 需修复项范围。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
- critical：0
- high：0
- medium：0
- low：0
