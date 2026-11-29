# harness-backend — R2 rev4 定向复核报告

## 范围

- 归属文件：`adlo/crates/harness-version/src/lib.rs`、`spec.rs`；依据 `.review-diffs/manifest-rev4.md`（base `09ebec6`）与 `*.diff-rev4`。
- 只读：未改源码，未跑 git/测试/门禁，未启动服务。
- 本轮只核对一件事：R2 rev3 的 F1（`REGISTRY_LATEST` / `DSH_PACKAGE`、`latest_available` / `update` / `reinstall` / `install_version` 无生产消费方）是否属「预存、超出本次范围」，主代理按「记录不修」关闭是否成立。

## 上轮问题关闭情况

- R1 rev2：已零问题（无需复核）。
- R2 rev3 F1：[记录不修]，**同意主代理理由**。复核证据：
  - rev4 的 `lib.rs` diff 与 rev2/rev3 完全一致（blob `56624510a`），全部 hunk 行为 `@@ -53,8`、`-246,8`、`-291,12`、`-313,8`、`-368,9`、`-1250,6`、`-1290,7`、`-1509,7`、`-1517,8`、`-1536,7`；六个符号位于 `lib.rs:28`、`31`、`215`、`648`、`684`、`768`，均落在所有 hunk 范围之外 → 在 base `09ebec6` 即已存在且本轮未改动，不是本 diff 新增行。
  - `spec.rs` rev4 与 rev3 同一 blob（`84f186f0a`），本轮无新增改动。
  - 本 diff 只删除 `parse_catalog` 的 `prerelease_tags` 取预发布逻辑及相关字段/测试；稳定通道（`resolve_stable_latest`、`latest_available_for`、`update_for`、`install_version_with_task`）未变，因此没有「本轮使这些符号的事实失效」：`latest_available`/`update`/`reinstall`/`install_version` 在 base 即已无调用方，`REGISTRY_LATEST`/`DSH_PACKAGE` 的文档与实现脱节在 base 即已存在。
  - 结论：删除这批预存 `pub` API 属无关清理且会扩大回归面，符合「本轮只修变更引入的问题」；转「记录不修」并另开清理事项成立，不保留在主表。

## 新增发现

无（按要求只核对上述一点，不新开其他 finding）。

## 记录不修

- 预存无消费方导出（base `09ebec6` 已存在，本轮 diff 未触及，另开清理事项处理）：
  - `adlo/crates/harness-version/src/lib.rs:28` `REGISTRY_LATEST`、`:31` `DSH_PACKAGE`（零引用，且 `DSH_PACKAGE` 文档所称 `{base}/{DSH_PACKAGE}` 用法在 base 即已不存在，实际用 `spec.package`）。
  - `lib.rs:215` `latest_available`、`:648` `update`、`:768` `reinstall`（全仓零调用）。
  - `lib.rs:684` `install_version`（仅 `lib.rs:1352/1354` 单测调用，属预存的「仅测试保留 pub」，随清理事项一并降级/删除）。
- 清理时的注意点（供另开事项使用）：删除 `latest_available` 需同步改 `lib.rs:219` 的 `[`latest_available`]` 文档链接与 `lib.rs:34` 的历史提及；`install_version` 的测试可改调 `install_version_with_task_for(&spec::DSH, …)`。

## 结论

- 需修复项：0
- 明细：critical/high/medium/low 各 0/0/0/0。
