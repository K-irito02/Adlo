## 范围

- scope：deepening-round
- phase：r1
- rev：3
- 合并来源：Standards `.review-diffs/standards-r1-rev3-findings.md`；Spec `.review-diffs/spec-r1-rev3-findings.md`（原始 findings 留在快照目录）
- 由 `review-report merge` 合并；跨轴重复项由主代理通过 `--count` 确认

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

### Standards

- rev2 F1 [low，env_status.rs:18]：**已关闭**。当前注释为“由 `env.rs` 持有，经本 module 与 `env.rs` 的 cache_* 助手读写”，已删除错误的“仅在 `env_status` module 内读写”绝对限定；“由 `env.rs` 持有”与 `ServerState.env_status_cache` 及 `env_status::resolve` 接收 `&StatusCache` 的实现一致；无“仅 / 所有 / 都 / 一律”等不可证明量词。`env.rs` 仍有直接加锁读写点（`last_known_registry` :309、`select_source_inner` :1070、`recheck_inner` :1205、`invalidate_status_cache` :363/:369），可作进一步精确化的 optional，见「记录不修」，不构成需修复项。
- rev2 F2 [low，staging.rs 模块头]：**已关闭**。当前模块头写明“正常失败路径走 `discard`（异步清理并解除 Drop 责任）；未取消时 `commit` 把 staging 移交给调用方并删除已用完的归档；已取消时走 `discard` 清理并返回 `Cancelled`；`Drop` 只是无法 `.await` 时的同步兜底”。与实现逐句相符：`commit` 在 `reporter.is_cancelled()` 时 `discard(AppError::Cancelled(...))`（`staging.rs:92-95`），`discard` 先删归档与 staging 再置 `committed = true`（:83-88），`Drop` 仅清理未 `committed` 的余留（:102-112）；`providers.rs` 的 `stage_zip`（:373-422）与 `stage_sfx`（:456-506）失败路径均走 `discard`。
- rev2 F3 [low，git.ts:100]：**已关闭**。当前注释收窄为“读写仓库的预览 git 子进程走 `gitSpawnOptions`；`resolveGitBinary` 的 `--version` 探测不触仓库，不走该剥离”。核对 `git.ts`：三处 `spawn(gitBin, ...)` 均传 `gitSpawnOptions(rootPath)`（`runGitCapture` :139、`runGitBytes` :356、`gitHeadFileExists` :421-424），唯一未走该剥离的 `spawn(cmd, ['--version'], ...)` 位于 `resolveGitBinary`（:48-53），另 `spawn('taskkill', ...)`（:76）非 git 子进程；`gitVisualization.ts` 经 `runGit` 间接走 `runGitCapture`。同段“本列表与 Rust `git_command` 对齐（另含 `GIT_PREFIX`）”也属实：`git_helpers.rs:20-30` 的 9 个键与 `GIT_REPO_LOCATION_ENV_KEYS` 前 9 项一致，JS 多出 `GIT_PREFIX`（:113）。

### Spec

- 上轮（Spec rev2）结论为需修复项 0，无主表 finding；rev2 已复核并关闭 rev1 F1–F4（预览首提交年路由与缺参用例、`RunGuard::drop` 清缓存与下次全量探测用例、`commit` 取消清理用例、单提交固定 2024 断言）。本轮 delta 仅 3 处注释措辞，未触及 F1–F4 涉及的任何代码/测试行；rev2 的关闭结论与零问题状态维持有效。
- rev2「记录不修」中的 git.ts:100 注释措辞 optional 已由本轮 `efbd7288c` 收窄（`git.ts:97-102`），不再存在。

## 新增发现

### Standards

- 无。

### Spec

- 无。

## 记录不修

### Standards

- optional（Standards / 注释精确化，非缺陷）：`env_status.rs:18` 的“经本 module 与 `env.rs` 的 cache_* 助手读写”为不完全枚举，`env.rs` 另有直接加锁读写点（`last_known_registry` :309、`select_source_inner` :1070、`recheck_inner` :1205、`invalidate_status_cache` :363/:369）；当前措辞无绝对量词、核心事实（由 `env.rs` 持有、非仅在 `env_status` 内）正确，可后续按需补充“及 `env.rs` 直接加锁路径”。
- optional（Standards / 注释措辞，非缺陷）：`staging.rs:5` “`Drop` 只是无法 `.await` 时的同步兜底”同样覆盖 panic / 提前返回等未走 `discard` 的同步清理场景，属措辞可更宽泛，不影响行为与事实判断。

### Spec

- optional（Standards 域观察，不阻塞 Spec）：`adlo/crates/server/src/handlers/env_status.rs:24` 注释写「由 `env.rs` 持有」；实际字段声明在 `adlo/crates/server/src/state.rs:96`（`ServerState.env_status_cache`，`engine.rs:199` / `test_util.rs:94` 构造），`env.rs` 经 `state.env_status_cache` 读写并管理失效；另 `env.rs` 在 `last_known_registry`（:309）、`select_source_inner`（:1070）、`recheck_inner`（:1205）与 `invalidate_status_cache`（:363）直接加锁，不只经 `cache_*` 助手。注释已纠正 rev2 的「仅在 `env_status` module 内读写」错误，行为/规格语义无误；如 Standards 轴要求逐字精确到字段声明处，可顺手改为「由 `ServerState` 持有，经本 module 与 `env.rs` 的 `cache_*` 助手读写」。
- optional：`adlo/crates/adl-env/src/providers.rs` 的 `download_to_sink` 每块循环取消检查与 flush 后取消检查功能重叠；单独删掉循环检查一行时，中途取消用例仍会由 flush 后检查返回 `Cancelled` 并清理（仅取消响应延迟到下载结束才生效，未触发断言失败）。取消结果/清理契约已由 commit 与 zip/sfx 用例锁定，不要求再补用例；如后续想锁「中途即时终止」可再断言耗时或 stub 分块读取次数。
- P5 台账：docs/architecture/features/workspace-and-retrieval.md → 同步 Git 可视化首提交年改为根提交年（`git log --max-parents=0 --format=%aI HEAD`，多根取最早、空仓库/非仓库 null）、预览补 `GET /workspace/git-vis-first-commit-year` 路由，以及预览 git 子进程统一剥离 `GIT_*` 仓库定位环境变量（`git.ts`）。
- P5 台账：docs/architecture/features/env-dependency-management.md → 同步安装归档流式写盘 + 增量 SHA-256、临时归档命名（`adl-env-zip-*` / `adl-env-sfx-*`）、失败/取消清理（含 `StagingSession::commit` 取消检查）与 `/env/status` 运行中复用依赖快照（冷缓存“已过期”时间戳）。
- P5 台账：docs/architecture/deepening/2026-12/progress-2026-12-26-230650.md 与轮次 README → 回填 Phase 4 审查轮次、C1/C2/C3 状态与 P5 同步项（docs 不入 R1/R2 主表）。

## 结论

- 需修复项：0
- 各轴原始计数：Standards 0；Spec 0（合并后计数 0）
