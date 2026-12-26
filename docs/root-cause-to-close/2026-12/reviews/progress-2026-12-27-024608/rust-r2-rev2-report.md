## 范围

- scope：rust
- phase：r2
- rev：2
- 审查文件（8）：`adlo/crates/workspace/src/tree.rs`、`adlo/crates/workspace/src/search.rs`、`adlo/crates/workspace/src/lib.rs`、`adlo/crates/workspace/src/tree_cache_store.rs`、`adlo/crates/server/src/handlers/workspace.rs`、`adlo/crates/server/src/router.rs`、`adlo/crates/server/tests/workspace_all.rs`、`adlo/crates/types/src/types/workspace.rs`
- 本轮变化核对：相对 r2 rev1，rust scope 仅有三处注释更新（`tree.rs` 两处、`tree_cache_store.rs` 一处、`handlers/workspace.rs` 一处，均为去除旧「校准门 / Task 4」措辞）；其余 diff 与 rev1 逐字节一致，无新增或修改的可执行代码、测试、导出与契约字段。跨 scope 只读核对 `adlo/frontend/src/shared/workspaceTreeOrder.ts` 的注释修复。
- 只读约束遵守：未修改源码/配置，未运行 git diff/log/show，未运行测试套件；仅读取快照 diff 与工作区源码。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，跨 scope 注释沿用已删除的 `list_tree_inner`）— **已关闭**：`adlo/frontend/src/shared/workspaceTreeOrder.ts:3-4` 已改为引用 `list_tree_children` / `list_tree_complete` 及其 `kind.cmp().then_with(|| name.cmp())` 排序；全仓 `adlo/` 搜索 `list_tree_inner` 零命中，`tree.rs` 现存 `list_tree_children`（`list_tree_children` 自身 `nodes.sort_by`）与 `list_tree_complete`（根节点及 `materialize_tree_node` 子节点同序排序）确实使用该比较器，注释与实现一致。
- 附带核对 rev2 的旧措辞清理（changes-panel R2 F3 相关，代码注释属代码范围）— **已关闭且无回归**：
  - `tree.rs:307-311`：`list_tree_cached_stale_ok` 注释不再写「Task 4 / 校准门 / 二次校准」，与函数 L1/L2 命中返 `(tree, true, captured_at)`、miss 经 `list_tree_fresh` 返 `(tree, false, scanned_at)` 的实现一致。
  - `tree.rs` L2 测试注释已去掉「供 Task 4 校准门」，剩余表述（命中包原样携带落盘行 `captured_at`、与首包相等证明未重扫）与用例断言一致。
  - `tree_cache_store.rs:47-48`：`TreeCacheStats` 注释保留「`enabled`/`ttl_minutes` 与 `get_options()` 同源」，与 `stats()` 从 `get_options()` 读取后填充一致。
  - `handlers/workspace.rs:321`：`TreePayload.captured_at` 注释改为「命中缓存行的捕获时间或本次扫描时间」，覆盖 `allow_stale`（缓存命中/未命中经 `list_tree_fresh`）与 `force`（`list_tree_force` 扫描时间）两分支，与实现相符。
- `adlo/crates` 搜索「校准」「list_tree_inner」「Task 4」仅剩 `handlers/storage.rs:58` 的无关旧注释（Plan C Task 4，非本 scope 文件且与本次改动无关）。

## 新增发现

- 无。

## 记录不修

- 沿用 rev1 记录的可选优化（不修）：`tree.rs` 的 `ClassifiedDirEntry` 在单目录列举路径仍会为符号链接目录执行未被消费的 `fs::canonicalize`；`search.rs` 的 `FileNameSearchRun::walk_dir` / `walk_entries` 恒返回 `Ok` 使 `Err` 分支不可达；`list_tree_children` 在 `normalize_relative_path` 之后的非 `Component::Normal` `continue` 分支不可达。均为性能/风格向可选重构，非死代码，本轮未改。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
