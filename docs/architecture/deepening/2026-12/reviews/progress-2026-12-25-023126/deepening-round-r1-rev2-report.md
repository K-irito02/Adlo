## 范围

- scope：deepening-round（`adlo/**`；固定点 `e079272814ed8dea2d7e0bc4dc58131ee6e4b024`）
- phase：r1
- rev：2（delta 复审：只审 rev1→rev2 的 7 个变化文件 `main.rs`、`webview2_args.rs`、`dev-probe.mjs`、`dev-probe.test.mjs`、`dev-status.mjs`、`dev-wait.test.mjs`、`run-project-surface.mjs`；其余 13 个快照 diff 与 rev1 逐字节相同，沿用 rev1 结论；delta 提交 `f51025e5e`）
- 快照：`.review-diffs/manifest-r1-rev2.md`（20 reviewed / 7 docs excluded）；两轴各自独立、全新上下文并行派发，只读源码；findings：`.review-diffs/standards-r1-rev2-findings.md`、`.review-diffs/spec-r1-rev2-findings.md`。
- 候选映射：C1/B-20 `3b54e789b`（+ R1 修复 `f51025e5e`）；C2/B-06 `8db3137a7`；C3/B-05 `6ac875d02`（+ R1 修复 `f51025e5e`）。
- 已通过门禁：`check:round`（静态 + Rust fmt/clippy）；定向测试 `cargo test -p adlo --bins webview2_args`（3）+ `main_window_shares_webview_additional_args`（1），52 个 node 脚本测试（dev-probe / dev-wait / dev-instance / prototype-instance / worktree-env / dev-port / dev-ready）；tests-ack-r1-rev2 已填。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

### Standards 轴

- rev1 合并报告 F1（medium，SAFETY 注释声称单线程但 `single_instance::boot` 已派生管道线程）— 已关闭：`webview2_args::apply_startup_env` 前移到 `single_instance::boot` 之前（`main.rs:87` vs `:89`），SAFETY 注释与真实调用时序一致，`main_delegates_startup_env_to_shared_module` 断言 `apply_at < boot_at`；把 boot 移回 apply 前即变红。
- rev1 合并报告 F2（low，`waitForOwnDevServer` 2xx 空正文从立即 mismatch 变成轮询超时）— 已关闭：`readToken` 增加 `emptyAsNull = true` 默认值，`run-project-surface.mjs` 传 `emptyAsNull: false`，空正文恢复 `""` 并立即抛 token mismatch；`dev-wait.test.mjs` 新用例断言立即 mismatch 且 `calls === 1`。
- rev1 合并报告 F3（low，`dev-status`「one listener snapshot」测试未锁单次调用）— 已关闭：新增 `probeInstancePorts` helper 并让 `dev-status` 消费；行为用例断言探测顺序、`snapshotCalls === [[5173, 5175, 5201]]`（一次且两段并集）与 PID 映射，源码断言更新为 `probeInstancePorts(`；逐端口/分段调用即变红。
- rev1 合并报告 F4（low，`readListenerPids` JSDoc 过度承诺）— 已关闭：注释收窄为函数真实契约，与实现早退条件一致。
- rev2 复核：`no actionable defects`；需修复项 0（critical 0 / high 0 / medium 0 / low 0）。

### Spec 轴

- rev1 合并报告 F1（medium，SAFETY 注释/单线程时序）— 已关闭（同上）。
- rev1 合并报告 F2（low，2xx 空正文 token 语义变化）— 已关闭（`emptyAsNull: false` + `dev-wait.test.mjs` 新用例；`prototype-instance.readPrototypeToken` 默认 `true` 行为不变）。
- rev1 合并报告 F3（low，dev-status 单次快照测试）— 已关闭（`probeInstancePorts` 行为用例 + `dev-status` 消费）。
- rev1 合并报告 F4（low，JSDoc）— 已关闭（注释与实现一致）。
- rev2 复核：delta 7 文件未引入用户可感知缺口或候选卡回归；C1/C2/C3 均达标。`all 3 candidates meet their cards`；需修复项 0（critical 0 / high 0 / medium 0 / low 0）。

## 新增发现

- 无新增可执行缺陷（两轴 rev2 复核通过）。
- 记录不修（optional，不阻塞收口）：`dev-probe.mjs` 模块头列表未提 `probeInstancePorts` 新注入点（函数自身 JSDoc 已写）；`dev-status` 显式传默认值 `host` / `timeoutMs`；rev1 既有 optional 测试加固项（`status: 1` 空 stdout、`AbortSignal.timeout` 透传、`ENV_VAR` 单测等）；`probeInstancePorts` 为关闭 F3 在同一 seam 内新增的第四个导出（由 `dev-status` 生产消费 + 行为测试覆盖）；文档留 P5。

## 结论

- 需修复项：0
- critical：0
- high：0
- medium：0
- low：0
