## 范围

- scope：scripts
- phase：r1
- rev：5
- 审查文件：`adlo/scripts/worktree-env.test.mjs`、`adlo/scripts/worktree-session.test.mjs`（相对 base `27aa614d9` 仅各 1 行：`makeEnvWorktree()` / `makeSessionWorktree()` 对 `mkdtempSync` 结果包一层 `fs.realpathSync`）。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-23-202553.md`「推送后 CI 失败返工」。
- 配套快照：`.review-diffs/manifest-r1-rev5.md`、`adlo_scripts_worktree-env.test.mjs-r1-rev5.diff`、`adlo_scripts_worktree-session.test.mjs-r1-rev5.diff`。
- 核对结论：
  - 根因与修复方向一致：`readActiveSessions`（`worktree-registry.mjs:137/153`）用 `path.resolve(...).toLowerCase()` 严格比较注册表 `record.worktree` 与调用方 `toplevel`；子进程 `git rev-parse --show-toplevel` 返回长路径，而原夹具把 `os.tmpdir()` 的 8.3 短路径（GitHub Windows runner 的 `RUNNER~1`）原样写入 `record.worktree`，两侧不等导致登记被过滤。`fs.realpathSync` 在 Windows（uv_fs_realpath → `GetFinalPathNameByHandleW`）解析短名为长路径，在 macOS/Linux（`/var` → `/private/var` 等）解析符号链接；夹具所有派生路径（`worktree`、`sessions`、`script`、`cwd`）与写入的注册表 `record.worktree` 都继承同一规范路径，两处子进程用例（`worktree-env` 的 stale/own 优先与 fresh 阻塞、`worktree-session` 的 claim/check）都恢复路径相等。判断成立。
  - 清理与布局：`base` 仍是 `mkdtempSync` 创建的同一目录（仅规范拼写），`finally` 的 `fs.rmSync(fixture.base, ...)` 删除同一真实目录，无新增临时目录或符号链接残留；`pool-worktrees/slot-1` 布局与 `sessionsDirFor` 的 `-worktrees` 分支判定不受影响（基线目录名未变）。
  - 更简写法：`fs.realpathSync(...)` 一行已是最小改动；无需要求改用 `realpathSync.native`（当前 API 在 Windows 同样走真实路径解析）或改动生产实现。两个测试文件无其他 `mkdtempSync` 夹具遗漏（`worktree-env.test.mjs` / `worktree-session.test.mjs` 各仅此一处）。
  - 测试有效性（删除性推演）：把该行回退为 `fs.mkdtempSync(...)` 后，在 `os.tmpdir()` 为短路径或符号链接路径的环境（CI Windows runner / macOS `/var`）中 `record.worktree` 与 git toplevel 失配，`worktree-session.test.mjs` 的 `check ignores stale claims and prints the reap hint`、`fresh foreign claims still block claim and check` 与 `worktree-env.test.mjs` 的两个子进程用例会因读不到 active claim 而状态码/输出断言变红（对应 CI 失败的 5 个用例）；本地长路径环境不复现属环境差异，不影响修复正确性。
  - 注释 / 死代码 / 冗余守卫：本次 diff 无注释、无新增分支或导出，无死代码或注释漂移。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（上一轮结论为零问题，报告归档于 `docs/root-cause-to-close/2026-12/reviews/progress-2026-12-23-202553/scripts-r1-rev4-report.md`）。本轮仅修正测试夹具路径，既有 16 条行为用例与实现未改动，未发现回归。

## 新增发现

- 无。

## 记录不修

- `worktree-disk.test.mjs` 等其他脚本测试仍使用裸 `fs.mkdtempSync`：本轮未改动，且 CI 全量 `check:repo` 未在这些用例暴露路径比较失配（不涉及注册表 `record.worktree` 与 git toplevel 相等比较）；不属本轮 diff，不列为 finding。
- `docs/**`、治理文档与进度文件内容由主代理在 P5 同步，不在 R1 需修复项范围。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
- critical：0
- high：0
- medium：0
- low：0
