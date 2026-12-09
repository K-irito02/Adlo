## 范围

- scope：dev-lifecycle / phase：r1 / rev：3
- 文件（5，均为本 scope owner）：`adlo/scripts/dev-instance.mjs`、`dev-instance.test.mjs`、`dev-status.mjs`、`run-project-surface.mjs`、`stop-project-surface.mjs`；只读 `.review-diffs/adlo_scripts_*-r1-rev3.diff` 与工作区源码，未跑 git 审查命令。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-09-181712.md` 事项 1。
- 实跑（无后台进程、未占固定端口）：`node --test scripts/dev-instance.test.mjs` → 7 passed；Prettier `--check`（`dev-status.mjs` / `dev-instance.test.mjs`）通过。删除性推演在 `%TEMP%\opencode\adl-delcheck-*` 的完整 scripts 副本上跑同一测试文件，未改源码，副本已删除。
- 对照 rev2 快照确认 rev3 变更面：`dev-status.mjs` 仅告警文案分支 + 4 条 wiring 断言，其余三个文件与 rev2 相同。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 low 缺目的行为 wiring 锁：**已关闭**。`dev-instance.test.mjs:119-132` 新增 `markerState.status === "corrupt"`、`row.warnMockFallback`、`writeInstanceMarker(instanceMarker, markerOwner)`、`vite.once("exit"` 四条锁；删除性推演：删 `writeInstanceMarker` 调用 → 6 passed / 1 fail，删 `vite.once` 钩子 → 6/1，改回 `row.server === "(mock fallback)"` → 6/1，均实测变红。corrupt 锁的粒度残留见「记录不修」第 1 条（非回归）。
- F2 low `both` 告警文案：**已关闭**。`dev-status.mjs:137-143` 按 `marker?.mode === "both"` 分支：`both` 输出「浏览器标签页走 preview/mock 回退（桌面窗口仍用内嵌 ad-server）」，其余保留原文案；与 `describeDevServer` 的 `(embedded in app; browser tab mock fallback)` 及 `run-project-surface.mjs:116-125`（Vite 子进程 env 无 `VITE_ADL_SERVER_URL`）/`:234`（桌面窗口走 `cargo tauri dev` 内嵌后端）一致，不再自相矛盾。

## 新增发现

- 无。

## 记录不修

- 源码正则锁粒度：只删 `dev-status.mjs:107-109` 的 corrupt 诊断告警、保留 `:113-115` 的空 `else if` 守卫时，`dev-instance.test.mjs` 仍 7/7 绿（本轮实测）；同一字符串的另一处满足正则。要更强须把诊断抽成可注入函数。属 rev2 已记录的结构锁取舍，措辞类低风险。
- `both` 文案分支无测试锁：把 `:138-142` 改回单一文案仍全绿；纯展示文案不要求源码锁。
- `dev-status.mjs:113-115` 空 `if (markerState.status === "corrupt") {}` 守卫（rev2 起）可简化为 `else if (marker)`，纯风格，行为等价。
- marker 的 `schema` / `worktree` / `startedAt` 当前无读取方（诊断元数据，便于人工排障）；`serverUrl` 仅 `frontend/dev/ad-server-launch.mjs:229` 写入，`run-project-surface` 固定写 `null`，保留以区分 `dev:preview` 的真实后端。
- 前轮记录不修项仍成立：`waitForPortClosed` 固定探 `127.0.0.1`（非回环 `--host` 误判）、损坏 marker 下 `dev:stop` 仍打印 `stopped (or nothing was running)`、`dev-instance.mjs:2` 消费者清单待 P6 改指向。
- 本轮未发现注释/i18n 与实现漂移；新增注释（`both` 分支、`taskkill /F` 清 marker）均与最终代码相符。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
