## 范围

- scope：rust-workspace
- phase：r1
- rev：2
- owner 文件（5）：
  - adlo/crates/workspace/src/search.rs
  - adlo/crates/workspace/src/tree.rs
  - adlo/crates/workspace/src/tree_cache_store.rs
  - adlo/crates/workspace/src/watch.rs
  - adlo/crates/workspace/src/gitignore.rs
- 核对方式：完整读取 r1 rev2 快照 diff 与最终源码（含 tree.rs 全部新增测试）；对照进度真源 Q1–Q4 核对 Spec，按仓库规约/判断项/气味基线核对 Standards。未运行测试套件；测试有效性用删除性推演判定（未实跑单个测试文件）。rev2 变更集中在 `tree.rs`（F1/F2/F3 修复与注释）和 `gitignore.rs`（排序口径注释同步），其余 owner 文件与 rev1 一致，已一并复核最终源码。
- Spec 轴结论：Q1 文件树全展示、Q2 symlink/junction 展示与循环防护、Q3 检索移除通用目录硬编码忽略、Q4 仅保留 `.git`/Adl 日志缓存内置保护均满足；无 Spec finding。
- Standards 轴结论：rev2 修复未引入新的回归或契约错误；无 Standards finding。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（Windows junction 缺自动用例）：已关闭。`tree.rs:1154-1171` 新增 `#[cfg(windows)]` helper `create_junction`（PowerShell `New-Item -ItemType Junction` 创建真实 junction），`tree.rs:1173-1214` 新增 `#[cfg(windows)]` 用例 `list_tree_shows_windows_junctions_with_cycle_guard`，覆盖：指向目录的 junction 节点展示为 directory 且暴露目标子项 `a.txt`；指向祖先 `tmp` 的 `loop` junction 节点保留但 `children.is_empty()`；`node_modules/linked` junction 列出为 directory 且不展开（`children.is_empty()`），并在 cleanup 前先 `remove_dir` 移除 junction 自身。删除性推演：移除祖先 canonical 循环防护后 `loop.children` 非空（递归展开）断言变红；移除 `should_skip_symlink_expansion` 后 `linked.children` 含 `a.txt` 断言变红；恢复旧「跳过 symlink」逻辑后 `link` 节点缺失断言变红。用例名/文档注释与断言一致。
- F2（遍历期剪枝无红测）：已关闭。`tree.rs:942-986` 新增 `search_collection_tests::collect_text_files_prunes_rejected_directories_before_descending`，经 `collect_text_files` 传入记录回调 `allow`，对目录 `skip` 返回拒绝，断言：回调确实收到 `("skip", true)`；回调记录中不存在任何 `starts_with("skip/")` 的子代路径；仅收集到根下 `keep.txt` 1 个文件。删除性推演：删掉 `if !allow(&relative, true) { continue; }` 剪枝后递归进入 `skip/deep`，会记录 `skip/deep` 或 `skip/deep/hit.txt` 并多收集文件，`recorded` 与 `files.len()` 断言变红；改成仅逐文件 `allow`（不向目录询问 `allow`）则第一条断言（回调收到 `skip` 目录本身）变红。注释已注明为内部入口锁定，符合 rev1 建议与仓库既有内部入口用例惯例（对照 `search.rs:971`）。
- F3（tree.rs 注释错位/过度承诺/stat 断言失真）：已关闭。
  1. `Outcome of processing a single directory entry in the workspace tree.` 已移回 `enum TreeEntryOutcome` 上方（`tree.rs:412-420`），枚举 `Skip` 注释同步改为「dangling symlink or neither file nor dir」，与 `process_tree_entry` 仅对悬空链接/非文件非目录返回 `Skip`（`tree.rs:444-458, 506-507`）一致；
  2. `process_tree_entry` 文档（`tree.rs:422-428`）改为「ignore list 不隐藏目录/名称；symlink/junction 按目标类型解析展示；悬空链接跳过；链接目录在祖先循环防护下展开，`node_modules` 内链接目录只列为目录不急切展开（见 `should_skip_symlink_expansion`）」，逐句核对实现（`tree.rs:444-478, 522-534`）相符；
  3. 原 stat 注释改为「普通目录/文件条目复用 readdir d_type 免逐条 stat；symlink/junction 跟随一次 metadata 判断目标类型；pnpm 链接农场仍有逐链接 metadata 但已跳过展开；file_type 取不到时回退 path 判定」（`tree.rs:439-441`），与实现 `let file_type = entry.file_type().ok();`、`followed_metadata = if is_symlink { fs::metadata(&path).ok() } else { None }`、non-symlink 目录由 `dir_canonical.join(&name)` 免 canonicalize（`tree.rs:442-444, 474-478`）相符。`search_collection_tests` 与 `tree_cache_tests` 新增/改写的文档注释与断言逐句相符。
- rev2 附带同步：`gitignore.rs:343` 注释改为「按 baseDir 路径长度排序（祖先路径更短）保证根在前、深层在后（同级顺序无关）」，与 `sets.sort_by_key(|set| set.base_dir.len())`（`gitignore.rs:344`）及前端镜像口径一致；无新问题。

## 新增发现

- 无。rev2 修复（tree.rs 测试/注释、gitignore.rs 注释）未引入新的回归或契约错误；其余 owner 文件与 rev1 相同，先前零 Spec/Standards finding 结论保持。

## 记录不修

- 沿用 rev1 的非阻塞记录：`watch.rs:22` 与 `tree.rs:352-355` 各自维护 `debug-logs*.txt` 文件名清单（当前值/大小写语义一致）；`search.rs:265` 与遍历期 allow 存在重复过滤；`gitignore.rs:313` `load_gitignore_chain` 跳过 `.git`/`node_modules` 属既有双端镜像设计；`watch.rs` 用例的去抖批次时序观察同 rev1。以上均为 pre-existing/可选优化，非 rev2 引入，不进入主表。
- 测试执行说明：本报告未运行任何测试（含单测），全部依赖读取 diff/源码与删除性推演；最终门禁与受影响测试由主代理执行。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
