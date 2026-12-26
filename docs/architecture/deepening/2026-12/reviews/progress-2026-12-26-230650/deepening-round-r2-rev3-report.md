## 范围

- scope：deepening-round
- phase：r2
- rev：3
- 合并来源：Standards `.review-diffs/standards-r2-rev3-findings.md`；Spec `.review-diffs/spec-r2-rev3-findings.md`（原始 findings 留在快照目录）
- 由 `review-report merge` 合并；跨轴重复项由主代理通过 `--count` 确认

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

### Standards

- 无上一轮 Standards finding（R2 rev2 结论为零问题）；本轮 delta 仅改写 Spec rev2 指出的 `env_status_cache` 注释，已按上节逐句核对与最终实现相符。

### Spec

- F1 [low]（`state.rs:94-95` `env_status_cache` 字段注释仍描述旧流程）：已关闭。`88149ddfc` 已将该注释改写为「`/env/status` 序列化快照缓存：空闲路径按 2s TTL 复用；活动任务期间忽略 TTL 复用最近依赖快照并覆盖最新 `task`（见 `env_status::resolve`）；任务结束由 `RunGuard::drop` 失效。」逐句核对与最终实现一致：
  - 「空闲路径按 2s TTL 复用」：`env_status::resolve`（`env_status.rs:86-90`）在非运行中走 `cache_get(cache, ttl)`，生产 TTL 为 `STATUS_CACHE_TTL = 2s`（`env.rs:180-181,273-276`）；TTL 内命中不探测、过期重探（`idle_ttl_hit_and_expiry_keep_existing_semantics` 用例）。
  - 「活动任务期间忽略 TTL 复用最近依赖快照并覆盖最新 `task`」：运行中走忽略 TTL 的 `cache_peek`（`env_status.rs:89`；`env.rs:333-339` 明确说明忽略 TTL），命中后 `overlay_task` 只覆盖 `task` 字段并直接返回，不调用 `probe.detect`、不写回（`env_status.rs:90-95`；`running_warm_cache_reuses_deps_without_probe_and_overlays_fresh_task` / `running_warm_reuse_leaves_cache_timestamp_unchanged` 用例）。细节（冷缓存探测一次并写「已过期」时间戳）在该注释指向的 `env_status::resolve` 及 `env.rs:169-174` 处记载；注释为概述并指向定义处，不构成与实现不符。
  - 「任务结束由 `RunGuard::drop` 失效」：`impl Drop for RunGuard`（`env.rs:390-397`）调用 `invalidate_status_cache(&self.state)` 清空 `env_status_cache`（`env.rs:362-375`）；`run_guard_drop_invalidates_cache_and_next_request_probes_again` 用例锁定。全部三个 env 后台任务均以 `RunGuard::new` 收尾（`env.rs:853,887,987`），无绕过路径。
  - 旧流程术语回扫：被删除的「安装期间前端每 3s 轮询」「`/env/recheck` 显式失效」及 2s TTL 与安装轮询绑定的表述已不在 `state.rs`；`adlo/crates/server/src` 中已无「3s 轮询 / 显式失效」残留（仅剩 `env.rs:1066,1537` 描述 registry 探测 2–3 秒延迟，与缓存无关）。

## 新增发现

### Standards

- 无。

### Spec

- 无。

## 记录不修

### Standards

- 无。

### Spec

- optional：`adlo/crates/adl-env/src/providers.rs` 的 `download_to_sink` 读取 `content_length()` 用于进度但未在结束时显式校验 `done == total`；截断响应由 hyper/reqwest premature EOF 报错兜底且 SHA-256 必校验，自动解压时 Content-Length 语义亦不等同解码字节数；R1/R2 rev1 已记录，沿用不修。
- optional：`adlo/crates/server/src/handlers/env_status.rs:55-61` `stamp_probed` 在 `Instant::checked_sub(ttl)` 失败时回退 `now`（空闲会视作 TTL 新鲜），与注释「运行中写成已过期」仅在该不可达边缘不一致；R1/R2 rev1 已记录，沿用不修。
- P5 台账：docs/architecture/deepening/2026-12/progress-2026-12-26-230650.md 与轮次 README → C3 候选卡/进度写有「实施时测 wall time」且 C1/C2 性能项要求改前/改后测量，但本轮只记录了 C1/C2 的测试计数证据边界与 C3 正确性证据，缺根提交查询 `git log --max-parents=0 --format=%aI HEAD`（全历史扫描）相对旧命令的 wall time 与「多扫描提交元数据」权衡记录；请在 P5 如实补测或标注为假设/权衡，勿把「已测」表述扩展到未测的性能。
- P5 台账：docs/architecture/features/workspace-and-retrieval.md → 同步 Git 可视化首提交年改为根提交年（`git log --max-parents=0 --format=%aI HEAD`，多根取最早、空仓库/非仓库 null）、预览补 `GET /workspace/git-vis-first-commit-year` 路由，以及预览 git 子进程统一剥离 `GIT_*` 仓库定位环境变量（`git.ts`）。
- P5 台账：docs/architecture/features/env-dependency-management.md → 同步安装归档流式写盘 + 增量 SHA-256、临时归档命名（`adl-env-zip-*` / `adl-env-sfx-*`）、失败/取消清理（含 `StagingSession::commit` 取消检查）与 `/env/status` 运行中复用依赖快照（冷缓存“已过期”时间戳）；强杀/崩溃残留清扫仍属 open 的 B-34，不要写成已覆盖；另可同步 env 状态缓存字段语义（空闲 2s TTL / 运行中忽略 TTL 复用最近依赖快照）。
- P5 台账：docs/architecture/deepening/2026-12/progress-2026-12-26-230650.md 与轮次 README → 回填 Phase 4 审查轮次、C1/C2/C3 状态与 P5 同步项（docs 不入 R2 主表）。

## 结论

- 需修复项：0
- 各轴原始计数：Standards 0；Spec 0（合并后计数 0）
