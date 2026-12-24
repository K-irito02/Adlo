## 范围

- scope：env-provisioning
- phase：r2
- rev：2
- 审查文件：`adlo/crates/adl-env/src/providers.rs`、`adlo/crates/adl-env/src/providers/git.rs`、`adlo/crates/adl-env/src/providers/node.rs`（r2 rev2 最新快照，base `3d3bb38e`；`git.rs` / `node.rs` 与 r2 rev1 逐字节相同，本轮仅 `providers.rs` 变更）
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-24-215944.md` 事项 2（首次运行准备 Git 慢/卡 10%）
- R2 重点：复核 F1 注释修复，确认最新 diff 未被本轮改动破坏或引入新的清理问题（死代码/多余导出/冗余守卫/注释与实现一致性/测试有效性）。
- 只读审查：仅读取 `.review-diffs/` 最新快照与工作区源码；未修改源码/配置，未运行 git 命令、测试套件或门禁，未启动服务器/占用端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，`SourceAttemptFailure` 结构体文档注释称「耗尽全部候选源（exhausting all candidate download sources）」，但 `fetch_from_best_source` 在循环顶部检测 `reporter.is_cancelled()` 时提前返回 `cancelled: true`，并未尝试完全部候选源）：**已关闭**。
  - 证据：`adlo/crates/adl-env/src/providers.rs:177-178` 现为 `/// Details from trying an installer's candidate download sources.` + `/// \`cancelled\` marks an early exit before all candidates were tried.`，与取消分支 `providers.rs:201-202` 提前返回及循环自然结束 `providers.rs:220` 返回 `cancelled: false` 一致；不再有「穷尽全部候选源」的绝对断言。
  - 其余 r2 rev1 非 finding 记录项未受本轮影响（仅注释行变更，`git.rs` / `node.rs` 逐字节不变）。

## 新增发现

- 无。本轮仅修改 `providers.rs:177-178` 两行文档注释，修复本身精确且未引入新行为/清理问题；`order_urls_by_probe` / `rank_download_urls` / `download_artifact_bytes` / `fetch_from_best_source` 及新增测试实现与 r2 rev1 零问题快照一致。

## 记录不修

- 沿用 r2 rev1 记录的可选项（`order_urls_by_probe` 可收窄可见性、测试辅助循环可去重、`git/node::install` 错误映射可提共享 helper 等），本轮无变化，不重复升级。
- 进度文件/文档口径差异按规则留 P5 同步。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
