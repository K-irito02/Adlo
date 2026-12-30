## 范围

- scope：legacy-removal
- phase：r2
- rev：4
- 定向确认 rev3 F1 所列三处残余失效注释是否已改写，并核对 `paths.rs` / `handlers/harness.rs` 相关注释不再声称 Rune 与后端共用路径 helper；不重审 R1 已关闭项。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（残余失效注释）——已关闭：
  - `adlo/crates/workspace/src/tree_cache_store.rs:17-18` 已删除「与前端 TTL 下拉选项（5/15/60 分钟/1 天）一致」「双端共用」表述，改为描述本模块 TTL 合法范围（1..=1440 分钟）与越界拒绝写入，以及服务端 handler 与校验共用同一常量/校验逻辑，与 `validate_tree_cache_ttl` / `set_options` 实现一致。
  - `adlo/crates/browser/src/page_meta_service.rs:200-207` 已删除预览端 `RETRY_BASE_MS` / `RETRY_MAX_MS` / `markFailure` / `schedulePersist` 及「双端墓碑均持久化」字样；注释只描述本服务常量和 `note_failure` 经自身 store 尽力持久化（store 写失败仅 warn），无 `markFailure` / `schedulePersist` / 预览端引用。
  - `adlo/crates/server/src/handlers/storage.rs:224-225` 已删除 `httpBridge` / T6 实证字样，仅保留裸 opts body 与 `InvalidInput` 契约说明。
  - `adlo/crates/kernel/src/storage/paths.rs:7-8,104` 仅说明 Rune 壳层从 `/env/status` 获取数据根、adl-server 内部对账与 HTTP 处理共用路径方法；`adlo/crates/server/src/handlers/harness.rs:93-94` 说明服务端内部共用布局、Rune 壳层经 harness HTTP 端点消费，均未声称 Rune 与后端共用路径 helper。
- 复查本批修复的 diff（`page_meta_service.rs` 顶部容量注释、`upsert`/`remove` 写路径注释、测试注释，`tree_cache_store.rs:17-18`，`handlers/storage.rs:224-225`，`paths.rs`，`handlers/harness.rs`）未引入新的行为、契约或注释回归。

## 新增发现

- 无。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
