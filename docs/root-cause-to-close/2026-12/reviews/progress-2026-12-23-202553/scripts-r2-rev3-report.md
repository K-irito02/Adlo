## 范围

- scope：scripts
- phase：r2
- rev：3
- 审查文件：`adlo/scripts/worktree-env.test.mjs`、`adlo/scripts/worktree-session.test.mjs`（相对 base `ad1527385` 各仅 1 行：`makeEnvWorktree()` / `makeSessionWorktree()` 的 `fs.realpathSync(...)` 改为 `fs.realpathSync.native(...)`）。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-23-202553.md`「CI 第二次失败返工（R1 rev6 / R2 rev3）」；配套快照 `.review-diffs/manifest-r2-rev3.md` 及两份 `*-r2-rev3.diff`。
- Spec 轴核对：
  - 进度文件记录修复为「两处夹具改用 `fs.realpathSync.native`（各 1 行）」，实际 diff 与之一致，无缺失、无未要求的行为或范围蔓延。
  - `fs.realpathSync.native` 使用平台原生 realpath，可展开 Windows 8.3 短路径（`RUNNER~1` → 长路径），使夹具 `fixture.base` / `fixture.worktree` 与子进程 `git rev-parse --show-toplevel` 返回的长路径同形，注册表 `record.worktree` 命中比较；Node 各平台均可用，仓库已有 `adlo/scripts/skills-sync.mjs:1082-1083` 使用同一 API。
  - 删除性推演：回退为 `fs.realpathSync` 后，在 `os.tmpdir()` 为 8.3 短路径的 Windows runner 上夹具路径与 git toplevel 失配，`worktree-session.test.mjs` 的 `check ignores stale claims and prints the reap hint`、`fresh foreign claims still block claim and check` 与 `worktree-env.test.mjs` 的两个子进程用例会因读不到 registry 而断言变红（与 CI 失败用例一致）；本机长路径环境不复现属环境差异。
- R2 清理审查：
  - 死代码 / 未用导入 / 参数 / 导出：无。两文件导入与夹具辅助函数均被使用，本轮只替换 1 个调用表达式。
  - 多余防御 / 冗余守卫 / 重复兼容层：无。未新增分支、回退逻辑或 try/catch；`mkdtempSync` 返回的目录必然存在，`.native` 不会改变失败语义。
  - 应删或降级日志：无新增日志；既有子进程输出断言为行为验证。
  - 不必要复杂度：无新增抽象或辅助函数；`fixture.base` 仍指向同一真实目录，`finally` 的 `fs.rmSync` 清理同一目录，无残留路径或临时目录泄漏。
  - 注释 / 标题一致性：本轮无新增或修改注释、测试标题；既有注释与断言未受影响。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（R1 rev6 与 R2 rev2 结论均为零问题，分别归档于 `.review-diffs/scripts-r1-rev6-report.md` 与 `docs/root-cause-to-close/2026-12/reviews/progress-2026-12-23-202553/scripts-r2-rev2-report.md`）。本轮仅替换两处夹具 API，未引入 R1 rev6 主表项或上一轮 R2 问题。

## 新增发现

- 无。

## 记录不修

- `docs/root-cause-to-close/2026-12/progress-2026-12-23-202553.md` 的进度/汇总段待主代理在 P5 统一同步（不在 R2 范围）。
- `worktree-env.test.mjs` 末尾既有两处源码正则断言用例（`worktree:env points a missing slot registry...`、`worktree:env --all surfaces...`）属 pre-existing、非本轮引入，已在 R1/R2 前轮记录；本轮不改动、不列为 finding。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
