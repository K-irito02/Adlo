## 范围

- scope：rust
- phase：r1
- rev：2
- 审查文件（8）：`adlo/crates/workspace/src/tree.rs`、`adlo/crates/workspace/src/search.rs`、`adlo/crates/workspace/src/lib.rs`、`adlo/crates/workspace/src/tree_cache_store.rs`、`adlo/crates/server/src/handlers/workspace.rs`、`adlo/crates/server/src/router.rs`、`adlo/crates/server/tests/workspace_all.rs`、`adlo/crates/types/src/types/workspace.rs`
- 需求真源：进度文件 `docs/root-cause-to-close/2026-12/progress-2026-12-27-024608.md`（事项 2、工单 06）与 GitHub spec #16；规则：根/`adlo` `AGENTS.md`、`.agents/rules/rust-patterns.md`、`error-handling.md`、`review-judgements.md`、`dev-rules.md`、`mandatory-testing.md`。
- rev2 变更文件：`search.rs`（walk_dir 读目录/枚举项失败跳过并记录日志、注释修正、补充 missing/Unix 权限拒绝定向测试）、`tree.rs`（无预算全量树用例按实际 fixture 行为改名并注明 P3 探针覆盖真实规模；新增 `#[cfg(unix)]` `list_tree_children_preserves_symlink_rules`）；其余 6 个 rust 文件与 rev1 快照逐字节相同。
- 只读约束遵守：未修改源码/配置，未运行 git diff/log/show，未运行测试套件；仅读取快照 diff 与工作区源码。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（medium，Spec，`search.rs:563-565` walk_dir 读目录错误上抛且注释失实）：**已关闭**。当前 `FileNameSearchRun::walk_dir`（`search.rs:563-588`）对 `fs::read_dir` 失败记录 `tracing::debug!` 并返回 `Ok(true)` 跳过该目录，对枚举项错误 `filter_map` 逐个记录日志并跳过该项，继续遍历其余兄弟目录，与 preview `search.ts:237-243` 的 `catch { return true; }` 语义一致；注释已改为「返回 `true` 表示继续遍历；`false` 表示已满足窗口 + 多探一条。目录读取或枚举项失败时记录日志并跳过该项/目录，继续遍历其余目录（与 preview 对齐）」，与实现一致。公共入口测试 `file_name_search_skips_permission_denied_directory_and_keeps_root_hits`（`#[cfg(unix)]`）构造 `locked` 权限 0o000 目录并断言 `search_file_names` 仍返回根命中 `app-root.ts`；删掉修复恢复 `?` 上抛后该用例 `unwrap()` 会红。另有 `file_name_search_skips_missing_directory_and_keeps_other_hits` 锁定 missing 目录 `walk_dir` 返回 `Ok(true)` 且其余命中保留（恢复上抛即红）。
- F2（low，Standards，`tree.rs:1115-1140` 无预算用例区分力不足）：**已关闭**。采用上轮建议 (b)：用例改名为 `list_tree_returns_all_nested_entries_for_multilevel_fixture`（`tree.rs:1117`），注释改为「兼容全量树接口返回多层级完整子树（真实 20 万+ 节点工作区的无截断实测由 P3 探针覆盖）」（`tree.rs:1115`），不再承诺「无节点预算/不按节点数截断」的断言未覆盖性质；断言与 26 节点多层级 fixture 实际锁定的行为一致（root 精确 `["a","b"]`、每层顶层文件存在、深层目录 10 项齐全），标题/注释与断言一致；真实规模无截断由进度文件记录的 P3 探针（209,510/217,225/187,100 节点）覆盖。
- F3（low，Standards，`tree.rs:1181-1208` `list_tree_children` 链接规则缺 Unix 对称用例）：**已关闭**。新增 `#[cfg(unix)] fn list_tree_children_preserves_symlink_rules`（`tree.rs:1273-1299`），用 `std::os::unix::fs::symlink` 构造 `link -> real`、`loop -> root`、`node_modules/linked -> real`，断言 `link` 直接子项含 `a.txt`、`loop` 返回空（祖先循环）、`node_modules` 列出 `linked` 且 `node_modules/linked` 返回空（依赖目录链接不展开副本）、根列出 `link` 且 `kind == "directory"`。删除性推演：去掉祖先链判断 `ancestors.contains(&next_canonical)` 时 `loop_children` 非空变红；去掉 `should_skip_symlink_expansion` 时 `linked_children` 含 `a.txt` 变红；链接不再按目标类型分类时 `root_children` 断言失败。

## 新增发现

- 无。rev2 两处修复未引入回归：`search.rs` 新测试、`tree.rs` 新 Unix 用例与现有实现/注释一致；其余 6 个 rust 文件与 rev1 一致且无新问题。未发现死代码、失效注释、导出或测试有效性回归。

## 记录不修

- P5 台账：docs/adr/0056-full-file-tree-and-layered-search-ignore.md:18 仍写「树缓存单行上限为 64MB（仍受 `MAX_TREE_NODES` 节点预算约束）」，与本轮移除节点预算/按目录懒加载决策不符 → P5 更新 Consequences 并同步新契约。
- P5 台账：docs/architecture/features/workspace-and-retrieval.md:53 仍写「`MAX_TREE_NODES` remains the node-count budget」 → P5 改为按目录懒加载、无节点预算、兼容全量树不按节点数截断。
- P5 台账：docs/knowledge-base/multi-workspace/full-tree-display-ignore-layering-2026-12-20.md:21 仍写「`MAX_TREE_NODES` 仍是节点数预算」 → P5 同步或标注被本轮决策取代（若保留为历史记录则补 superseded 说明）。
- 可选测试增强（不修）：Windows 上缺失目录跳过分支由同模块单测 `file_name_search_skips_missing_directory_and_keeps_other_hits` 直接调用私有 `walk_dir` 覆盖，Unix 权限拒绝用例已从公共入口覆盖同一分支；如需 Windows 公共入口覆盖可后续引入可注入读取器，不影响本轮行为正确性。
- 可选优化（不修）：`FileNameSearchRun` 的 `walk_dir`/`entry_allowed` 与 `SearchRun` 逻辑重复约 50 行；`list_tree_complete` 的 `PendingTreeDir.ancestors` 每目录仍 `clone` 后包 `Rc`（未实际共享）；均为非阻塞重构项。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
