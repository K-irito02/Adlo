## 范围

- scope：scripts
- phase：r1
- rev：6
- 审查文件：`adlo/scripts/worktree-env.test.mjs`、`adlo/scripts/worktree-session.test.mjs`（相对 base `ad1527385` 各仅 1 行：`makeEnvWorktree()` / `makeSessionWorktree()` 的 `fs.realpathSync(...)` 改为 `fs.realpathSync.native(...)`）。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-23-202553.md`「CI 第二次失败返工（R1 rev6 / R2 rev3）」。
- 配套快照：`.review-diffs/manifest-r1-rev6.md`、`adlo_scripts_worktree-env.test.mjs-r1-rev6.diff`、`adlo_scripts_worktree-session.test.mjs-r1-rev6.diff`。
- 核对结论：
  - API 可用性：`fs.realpathSync.native` 自 Node 9.2.0 起在 Windows / Linux / macOS 均可用（libuv `uv_fs_realpath` → 平台原生 realpath），Node 22 无需实验 flag，非平台限定；仓库已有 `adlo/scripts/skills-sync.mjs:1082-1083` 使用同一 API。
  - Windows 8.3 短名：Node 26 本地实测 `fs.realpathSync('C:\\PROGRA~1')` 仍返回 `C:\\PROGRA~1`，`fs.realpathSync.native('C:\\PROGRA~1')` 返回 `C:\\Program Files`（`GetFinalPathNameByHandleW`，去掉 `\\?\` 前缀），与进度文件所记 Node 22 实测一致；短名由此展开为与子进程 `git rev-parse --show-toplevel` 相同的长路径形态。
  - 符号链接：`.native` 在各平台仍解析符号链接 / junction（Linux/macOS 走 `realpath(3)`；macOS `/var` → `/private/var`、Linux 符号链接 tmp 目录与 git toplevel 的解析结果一致）。
  - 与 git toplevel 规范化一致：`worktree-registry.mjs:137/153` 两侧都经 `path.resolve(...).toLowerCase()` 比较；Windows 下 `path.resolve` 把 git 输出的 `C:/...` 统一为反斜杠并大小写不敏感，夹具与 `record.worktree` 均由同一 `base` 派生，故 `readActiveSessions` 能命中登记。CI 失败日志中 toplevel 为长路径，`.native` 的长路径基线与之一致。
  - 更简写法：1 行直接替换已是最小改动；替代方案「用 `git rev-parse --show-toplevel` 反查夹具路径」需额外进程且把测试路径绑定到 git 调用，不如原生 canonicalize 直接。
  - 测试有效性（删除性推演）：回退 `ad1527385` 的 `fs.realpathSync`（或更早的裸 `mkdtempSync`）后，在 `os.tmpdir()` 为 8.3 短路径的 Windows runner / 符号链接路径环境中 `fixture.worktree` 与 git toplevel 失配，`worktree-session.test.mjs` 的 `check ignores stale claims and prints the reap hint`、`fresh foreign claims still block claim and check` 与 `worktree-env.test.mjs` 的两个子进程用例因读不到 registry 而输出/状态码断言变红（对应 CI 失败的 5 个用例）。本机长路径环境不复现属环境差异。
  - 清理与布局：`fixture.base` 指向同一真实目录，`finally` 的 `fs.rmSync` 删除同一目录；`pool-worktrees/slot-1` 布局与 `sessionsDirFor` 分支判定不受影响。
  - 注释 / 死代码 / 冗余守卫：本轮 diff 无新增注释、分支、导出或临时目录；无死代码、冗余守卫或注释漂移。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（上一轮 rev5 结论为零问题，归档于 `docs/root-cause-to-close/2026-12/reviews/progress-2026-12-23-202553/scripts-r1-rev5-report.md`）。该报告关于「当前 API 在 Windows 同样走真实路径解析」的判断已在进度文件与 rev6 修正；本轮仅替换两处 API，未改动生产实现或其他夹具。

## 新增发现

- 无。

## 记录不修

- `docs/root-cause-to-close/2026-12/progress-2026-12-23-202553.md` 的进度/汇总段待主代理在 P5 统一同步（不在 R1 范围）。
- `worktree-disk.test.mjs` 等其他脚本测试仍使用裸 `fs.mkdtempSync`：不涉及注册表 `record.worktree` 与 git toplevel 的相等比较，且不在本轮 diff，不列为 finding。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
