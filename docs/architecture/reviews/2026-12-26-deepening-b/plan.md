# 执行计划 · 2026-12-26 晚 加深候选

> 状态真源：本文件 + [README.md](./README.md) 的状态表 + 进度文件 `docs/architecture/deepening/2026-12/progress-2026-12-26-230650.md`。按用户选定顺序推进，每完成一项跑该层验收并单独提交。
>
> 执行状态：已全部落地（C3 `281eb5f06` + `411388c63`；C1 `2eabbd5eb`；C2 `789833e78` + `e0c5707f1`），R1/R2 双轴审查收口并完成 P5/P6。

## 顺序与理由（若全选或按推荐顺序）

| 序 | 候选 | 理由 |
| --- | --- | --- |
| 1 | 03 `first_commit_year` 取根提交年 + 统一 git 封装 + 浏览器预览补路由（B-43） | 唯一已有实测的正确性缺陷（返回最新提交年而非根提交年）且浏览器预览缺路由导致双端不一致；修复面小，可用真实多提交仓库与预览路由测试锁住，先建立回归基线 |
| 2 | 01 `/env/status` 活动任务轮询复用依赖快照（B-29） | 独立于 03；活动任务期间每次轮询全量探测（5 个 provider + keyring）可测计数归零，改动集中在 `handlers/env.rs` 的 `status_inner` |
| 3 | 02 安装归档流式写盘 + 校验（B-31） | 独立于前两项；去掉无上限 `Vec<u8>` 与 async 线程同步写盘，流式改造需覆盖失败 / 取消 / 残留清理路径，放最后 |

> 用户选定子集时按其选择顺序执行；上表顺序只作建议，不强制。

## 每项完成定义

1. 行为变化有红绿测试（或删除类改动有门禁 / 引用检查兜底）；性能候选记录改前 / 改后测量（命令、环境、数字），无实测不宣称提升。
2. 受影响测试绿：Rust 改动 `cargo test -p adl-server` / `cargo test -p adl-env`（按候选）；前端改动 `pnpm --dir adlo/frontend run test:one -- <file>`。
3. 类型与格式：`pnpm --dir adlo/frontend run check:slice`（未提交小改动）或 `check:round`；完整 `check:changed` 只在 P4 退出前与 P6 提交前跑。
4. 文档同步：行为 / 契约 / 术语变化更新 `CONTEXT.md`、`GLOSSARY.md`、`docs/architecture/**`、ADR（按需，P5 统一表态）。
5. 提交：`type(scope): <summary>`，一项一提交（修复与文档分开）；不绕过 pre-commit、不自动 push。
6. 涉及桌面路径时按每项卡片「after 之后，请这样验」走桌面与浏览器模式。

## 各候选落地要点

### 03 `first_commit_year` 取根提交年 + 统一 git 封装 + 浏览器预览补路由（B-43）

- `crates/server/src/git_vis_cache.rs::get_first_commit_year` 改用根提交查询（如 `git log --max-parents=0 --format=%aI` 取最早年份，兼容多根 / 空仓库返回 `null`）；不再使用 `--reverse --max-count=1`。
- 复用工作区 git 封装的 `GIT_DIR` / `GIT_WORK_TREE` 等环境剥离与超时策略（参照 `crates/workspace/src/git/git_helpers.rs:9-62`），避免裸 `Command::new("git")` 在 hook 继承环境下认错仓库。
- `frontend/dev/previewWorkspaceService` 补 `GET /workspace/git-vis-first-commit-year`（与 `preview-git.ts:303-308` 请求路径一致），桌面 POST `/workspace/git-vis/first-commit-year` 语义保持一致；浏览器预览不再得到 `null`。
- 测试：真实临时仓库（root 2020 / HEAD 2026）断言返回 2020；单提交仓库返回当年；无提交目录返回 `null`；`workspace_git_all.rs` 既有接口测试保留；预览服务路由测试补年份断言。
- 验证：`cargo test -p adl-server`、`pnpm --dir adlo/frontend run test:one -- dev/previewWorkspaceService/gitVisualization.test.ts`（按实际落点调整）；桌面 / 浏览器各按卡片步骤验一次。
- 注意事项：不改 Git 可视化缓存键与时间范围契约；P5 同步 `docs/architecture/features/workspace-and-retrieval.md` 的 Git 可视化查询说明（如有）。

### 01 `/env/status` 活动任务轮询复用依赖快照（B-29）

- `handlers/env.rs::status_inner` 在 `running`（活动任务）分支不再全量调用 `collect_states` + keyring：读取最近缓存快照，仅用 `state.env_task.snapshot()` 覆盖 `task` 字段；冷缓存（无快照）才做一次全量探测并返回，但不依赖 2s TTL。
- 任务结束 `RunGuard::drop` 已 `invalidate_status_cache` → 下一次请求走空闲分支全量探测并写缓存；`recheck` / `select-source` 合并口径不变。
- 测试：可计数注入探测调用（`#[cfg(test)]` 计数）断言 running 状态重复请求 0 次新探测、`task` 每次新鲜、冷缓存兜底、任务结束后的下一次请求恢复全量探测；既有 env handler 测试保持绿。
- 测量：改前 / 改后在 running 状态发起 N 次 `/env/status`，记录探测计数与（可选）墙钟；计不到就如实写「测试计数」。
- 注意事项：不缓存 `task`；运行期间依赖字段是最近已知快照，不得改动 `/env/status` 响应结构。

### 02 安装归档流式写盘 + 校验（B-31）

- `crates/adl-env/src/providers.rs`：下载分块直接写临时文件（同步写入走 `spawn_blocking` 或异步文件写，不占 async worker），同时增量 `Sha256`；下载完校验摘要与 Content-Length（若提供），不匹配 `abort(staging + archive)`。
- zip：从文件解压（`ZipArchive::new(File)`）替代 `Cursor::new(Vec<u8>)`；SFX：直接运行已落盘的 `adl-env-sfx-*.7z.exe`（先校验再执行），去掉 `download_artifact_bytes` 返回整份 `Vec<u8>` 的路径及作用域持有。
- 保留既有语义：进度 1..=89% / Finalizing 90 / 95%、候选源测速排序、`checksum mismatch` 归类、隐藏窗口 `STARTF_USESHOWWINDOW`、SFX `-y -o<staging>`、无 `-gm2`、成功 `adopt_staging`、取消检查。
- 测试：现有 `fetch_and_stage*` / 进度测试保留并迁移；新增流式写入断言（下载过程中临时文件持续增长 / 不存在整份内存缓冲）、校验失败清理临时归档、取消清理；本地 chunked HTTP stub 复用。
- 验证：`cargo test -p adl-env`、`cargo test -p adl-server env`（相关调用路径）；桌面按卡片步骤实际安装一次并检查 `%TEMP%` 残留。
- 注意事项：ADR-0063 口径保持；P5 同步 `docs/architecture/features/env-dependency-management.md` 的下载 / staging 说明。
