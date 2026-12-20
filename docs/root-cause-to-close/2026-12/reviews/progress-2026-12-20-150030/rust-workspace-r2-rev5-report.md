## 范围

- scope：rust-workspace
- phase：r2
- rev：5
- owner 文件（6）：
  - adlo/crates/workspace/src/gitignore.rs
  - adlo/crates/workspace/src/lib.rs
  - adlo/crates/workspace/src/search.rs
  - adlo/crates/workspace/src/tree.rs
  - adlo/crates/workspace/src/tree_cache_store.rs
  - adlo/crates/workspace/src/watch.rs
- 核对方式：读取 `.review-diffs/manifest-r2-rev5.md`、`tests-ack-r2-rev5.md`、r2 rev4 本 scope 报告、r2 rev5 快照 diff 与最终源码（含相邻消费者 `preview.rs`、`git/git_helpers.rs`、`fs.rs`、`tree.rs` 等）。按文件 SHA256 对比 rev4/rev5 快照，仅 `lib.rs` 变化；其余 5 个 owner 文件（gitignore.rs、search.rs、tree.rs、tree_cache_store.rs、watch.rs）逐字节相同，沿用 rev4 已核实结论。定向复核 `lib.rs:48-49`、`:58-68`、`:695` 的新注释与代码依据，并复核 rev2/rev3/rev4 已关闭项在最终源码中仍保持关闭。未运行任何测试（含单测）；未启动 dev server / 浏览器 / 后台进程，无端口占用。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- rev4 F1（low，`lib.rs:695` 测试注释残留旧术语「检索级门限」）：已关闭。`lib.rs:695` 已改为「大纲锁定 1MB 后台批量门限：2MB 文本 outline 应拒绝而非全量解析（R7）」；检索 `adlo/crates/workspace/src` 已无「检索级门限」残留。对应测试仍断言 `outline(&dir, "big.md")` 对 2MB 文本返回 `AppError::InvalidInput`，与 `lib.rs:50` 使用 `DEFAULT_MAX_FILE_BYTES`（1MB）的行为一致。
- rev4 F2（low，`lib.rs:64-66` 的 `(InvalidInput)` 对 git base blob 不成立、「其它文本读取路径」过宽）：已关闭。最终注释（`lib.rs:64-67`）为「文本读取上限（8MB）：供 read_file、变更预览 current/base 与本 crate 的其它文本读写路径共用；超过 8MB 由后端直接拒绝（文本读取返回 InvalidInput，git base blob 预览返回 Workspace 错误）」，并保留「搜索与文件树枚举不走此门限（检索不设总大小上限）」。逐句核对：`read_file`（`lib.rs:74`）与变更预览 current（`preview.rs:122,213`）经 `adl_fs_ops::read_text_file` 在超 8MB 时返回 `AppError::InvalidInput`（`crates/fs-ops/src/lib.rs:122-134`）；变更预览 base 经 `git::git_show_file` 在超 8MB 时返回 `AppError::Workspace`（`git/git_helpers.rs:340-343`），快/全两路均原样透传（`preview.rs:131-134,218`）；本 crate 写路径 `update_file` 也以该常量拒写并返回 `InvalidInput`（`fs.rs:57-61`）；「本 crate」限定排除了跨 crate `patch_apply` 以 `u64::MAX` 调 `read_text_file` 的反例。注释与实现相符。
- rev3 F1（low，`lib.rs` 8MB 注释阈值漂移 + outline 旧术语）：保持关闭。rev4 已把 8MB 注释与 `DEFAULT_MAX_FILE_BYTES`/`DEFAULT_MAX_TEXT_FILE_BYTES` 口径对齐，rev5 在此基础上按上轮 F1/F2 收紧措辞，未回退。
- rev2 F1（medium，watch 与 tree 重复 `debug-logs*.txt` 清单）：保持关闭。`watch.rs:18-23` 仅保留 `EXTRA_IGNORED_SUFFIXES`，`:42,49` 调用 `tree::is_builtin_search_ignored_dir` / `is_builtin_search_ignored_file`；快照与 rev4 逐字节相同。
- rev2 F2（medium，`search_text_in_files` 冗余过滤参数与重复守卫）：保持关闭。`search.rs:231-237` 签名为 `(files, root, query, window, is_cancelled)`，函数体内无重复 `is_filtered_out`；过滤仅在 `search.rs:81-91,129-132,165-167,360-366` 的遍历/预过滤阶段完成。
- rev2 F3（medium，`collect_text_files` 死参数分支与无消费 pub 导出）：保持关闭。`tree.rs:775-782` 仅 `(root, allow)`，`tree.rs:823` 固定 `u64::MAX`；`lib.rs:38-41` 的 re-export 不含 `remove_tree_cache_row` / `tree_cache_dir`。
- rev2 F4（low，`gitignore.rs` / `search.rs` 注释漂移）：保持关闭。相关文件 rev5 快照与 rev4 逐字节一致；`gitignore.rs:14-15,344-345` 与 `search.rs:326-327,369` 的注释与实现一致。
- rev2 F5（low，`tree.rs` 逐条 node_modules 符号链接 debug 噪声）：保持关闭。`tree.rs:464-465` 分支仅置空 `children`，无逐条目日志。
- rev2 F6（low，`read_capped_line` 死返回值）：保持关闭。`search.rs:192-199` 返回 `(bool, bool)` 并文档化为 `(eof, saw_nul)`，`:268` 按 `(eof, saw_nul)` 解构。

## 新增发现

- 无。

### 本轮 rev5 注释新增/改动核对（无 finding）

- `lib.rs:48-49`「read_file 走 8MB 面向主动打开/预览；outline 走 1MB 后台批量门限」：与 `lib.rs:50`（`DEFAULT_MAX_FILE_BYTES`）及 `lib.rs:74`（`DEFAULT_MAX_TEXT_FILE_BYTES`）一致。
- `lib.rs:58-61`「大纲解析与 retrieval snapshot 共用的后台批量门限（1MB）……搜索与文件树枚举不走此门限（检索不设总大小上限，仅做扩展名/NUL/单行护栏）；变更预览与主动开文件走下面的 8MB 常量」：retrieval snapshot 在 `tree.rs:572,718` 传入 `DEFAULT_MAX_FILE_BYTES`；检索在 `tree.rs:823` / `search.rs:369` 传 `u64::MAX` 并只做扩展名预过滤、扫描期 NUL 中止与单行上限（`search.rs:255-281`），无总大小上限；文件树 `list_tree` 不套用该门限；变更预览/开文件的 8MB 走 `preview.rs:122,213`、`lib.rs:74`。绝对措辞均可由代码证明，无断言漂移。
- `lib.rs:67`「搜索与文件树枚举不走此门限（检索不设总大小上限）」：同上，成立。

## 记录不修

- `tree_cache_store.rs:8-20` 的 64MB 上限注释、`oversized_row_is_refused_silently` 断言与 `TREE_CACHE_TTL_RANGE` 可选收窄等，rev5 快照与 rev4 逐字节相同，沿用 r2 rev1/rev4 记录。
- `docs/root-cause-to-close/2026-12/progress-2026-12-20-150030.md` 属文档，不在 R1/R2 范围，留 P5 同步。
- 测试执行说明：本报告未运行任何测试（含单测），全部依赖读取快照、源代码与删除性推演；最终门禁与受影响测试由主代理执行。本子代理未启动任何 dev server / 浏览器 / 后台进程，无端口占用。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
