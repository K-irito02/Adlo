## 范围

- scope：dev-lifecycle
- phase：r2
- rev：4
- 文件：`adlo/frontend/dev/ad-server-launch.mjs`、`adlo/scripts/dev-instance.mjs`、`dev-instance.test.mjs`、`dev-status.mjs`、`run-project-surface.mjs`、`stop-project-surface.mjs`
- 只读快照：`.review-diffs/*-r2-rev4.diff`（未跑 git、未跑测试套件；测试有效性用删除性推演）

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`dev-status` 头注释声称标记含 `mode`，但 `dev:preview` 不写 / 字段清单随写入点漂移）：**已关闭**。
  - `adlo/frontend/dev/ad-server-launch.mjs:214-219`：`writeInstanceMarker` 载荷新增 `mode: 'preview'`，与 `run-project-surface.mjs:150-157` 的 `mode` 写法一致；dev:preview 的 marker 不再缺字段。
  - `adlo/scripts/dev-status.mjs:6-7`：注释改为「（字段见各启动器的 `writeInstanceMarker` 调用）」，不再复述可枚举清单（简报 §5.8），写入点由 `run-project-surface.mjs:157` 与 `ad-server-launch.mjs:214` 两处定义，指向完整。
  - 语义核对：`describeDevServer`（`dev-instance.mjs:75-95`）先判 `marker.serverUrl`，dev:preview 健康时命中该分支输出真实 serverUrl；仅无后端回退（serverUrl 为 null）才落到 `(mock fallback)` 并告警——`mode: 'preview'` 未被特判也不改变既有输出。
  - 清理归属不受影响：`shouldClearMarker` 只比 `port` / `launcherPid`（`dev-instance.mjs:105-108`），新增 `mode` 不参与比较，`ad-server-launch.mjs:130-137` 的按归属清理仍成立。
  - 回归锁：`dev-instance.test.mjs:128` 断言 `shouldClearMarker(currentMarker.owner, readInstanceMarker(path))` 精确匹配源码，退回无条件 `clearInstanceMarker` 会变红。
  - 上一轮 F3（「部分关闭」）即本条，现一并关闭。

## 新增发现

- 无。本轮实际变更为「ad-server-launch 写 `mode: 'preview'` + dev-status 头注释改为指针」，逐项核对：
  - 旧字段移除（`schema` / `worktree` / `startedAt`）无读取点：全仓 marker 消费者只读 `port` / `serverUrl` / `mode` / `launcherPid`（`dev-status.mjs:94-103`、`stop-project-surface.mjs:30-69`、`dev-instance.mjs:128-145`）。
  - `run-project-surface` 的 `mode` 仍旧只取 `browser` / `tauri` / `both`（`run-project-surface.mjs:39-50`），与 `preview` 不冲突；`dev-status.mjs:137` 的 `both` 文案分支不会被 preview marker 误命中。

## 记录不修

- `describeDevServer` 未特判 `mode: 'preview'`，也无「带 `serverUrl`」用例；preview 正确性依赖先行分支，属既有测试覆盖缺口，非本轮回归。
- `dev-instance.test.mjs` 的 dev:preview wiring 锁只断言 cleanup 调用，不断言 `currentMarker = { path, owner }` 赋值；删掉赋值会让清理静默失效而测试仍绿，测试健壮性，可选加固。
- 沿用 rev3 已记录项：`dev-status.mjs:113` 的 `markerState.status !== "corrupt"` 冗余（corrupt 时 `marker` 已为 null）、`waitForPortClosed` 固定连 `127.0.0.1` 对非回环绑定可能误判（预存）、硬杀残留 `.tmp` 文件；均为纯风格 / 预存可选项。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
