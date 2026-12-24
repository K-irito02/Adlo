## 范围

- scope：env-provisioning
- phase：r1
- rev：2
- 审查文件：`adlo/crates/adl-env/src/providers.rs`、`adlo/crates/adl-env/src/providers/git.rs`、`adlo/crates/adl-env/src/providers/node.rs`（base `3d3bb38e`，r1 rev2 最新完整快照）
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-24-215944.md` 事项 2（首次运行准备 Git 慢/卡 10%）
- 只读审查：仅读取 `.review-diffs/` 最新快照与工作区源码上下文；未修改源码/配置，未运行 git 命令、测试套件或门禁，未启动服务器/占用端口；测试有效性用读实现 + 删除性推演判断。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，无 Content-Length 时 `percent=None` 与注释 1..89 不符）：**已关闭**。`providers.rs:159-162` 对 `total` 缺失（或为 0）保底 `percent = Some(1)`，同时 `done` 仍取 `bytes.len()` 传入 `reporter.update`（`providers.rs:164`），注释 `providers.rs:124-128` 已同步为「unknown Content-Length stays at 1% while `done` bytes keep advancing」，并说明 90% 先于校验/解压/落位、成功后由 `fetch_from_best_source` 推进 95%。新增 `download_artifact_bytes_keeps_installing_progress_without_content_length`（`providers.rs:916-953`）用无 `Content-Length` 分块 stub 断言下载期 `Installing + Some(1) + done > 0`、最终 `Finalizing 90`，并校验字节完整。删除性推演：把 `_ => 1` 恢复为 rev1 的 `None` 保底，`snapshot.percent == Some(1)` 与 `saw_installing_fallback` 断言变红；删除 `reporter.update` 调用同样变红。消费端 `FirstRunProvisioningWizard.tsx:354` 的 `percent ?? 0` 不再因未知总长整段显示 0%。
- F2（low，Git/Node install 的测速重排 / reporter 透传 / 95% 阶段接线无测试）：**已关闭**。新增共享 `fetch_from_best_source`（`providers.rs:187-220`）集中承担测速排序（`196`）、逐源尝试与错误聚合（`199-218`）、reporter 透传（`204` 传入 `reporter.clone()`）与成功后 `Finalizing 95`（`206`）；`git::install`（`git.rs:255-286`）与 `node::install`（`node.rs:260-336`）均改为委托该 helper，各自仅保留 URL 构造、校验和解析与 `fetch_and_stage[_sfx]` 调用闭包。新增 `fetch_from_best_source_ranks_sources_and_advances_progress`（`providers.rs:956-1006`）用本地快 / 慢 stub 断言排序后调用顺序为 `[fast, slow]`、快源失败后回退成功、closure 收到的 reporter 有快照、最终快照为 `Finalizing 95`。删除性推演：让 `rank_download_urls` 原序返回 → `calls` 断言变红；改为透传新 `ProgressTask` → `saw_task` 变红；删除 95% 更新 → 最终快照断言变红。旧问题痛点（两处复制的循环逻辑各自演化）已通过提取消除。

## 新增发现

- 无（Spec 轴与 Standards 轴均未发现需修复项）。

## 记录不修

- 文档事实漂移（P5）：进度文件写「解压/落位阶段 95%」，代码实际为下载结束 `Finalizing 90`（覆盖校验 + 解压阶段），`fetch_from_best_source` 成功返回 staging 后写 95（仅覆盖 adopt 落位阶段）；`providers.rs:126-128` 的代码注释已按真实顺序描述。进度文件属 `docs/**`，留 P5 同步。
- F2 残余覆盖边界（可选加固，非需修复）：`fetch_from_best_source` 与 `download_artifact_bytes` 的行为已在 helper 层由本地 stub 覆盖，但 `git::install` / `node::install` 闭包内把 helper 传入的 `report` 转发给 `fetch_and_stage[_sfx]` 的那一行、以及真实 `git::install` / `node::install` 端到端进度序列，仍未被入口级用例直接触达（编译约束下只能退化为一句转发）。如需更强保护，可另用 `node::install` + 本地 zip stub + pinned `sha256` 做离线集成用例（git 的 SFX 需真实 7z 可执行文件，不适合离线 stub）。
- 取消路径（既有边界，非本次回归）：env 安装任务以 `begin_with(..., false)` 标记不可取消且服务端无 cancel 路由；`fetch_from_best_source` 在测速探测前不检查 `is_cancelled()`，且成功时先写 95% 再由调用方检查取消，与 rev1 的「排序先于取消检查」一致，生产不可达。
- `probe_download_url` 仅以 HTTP success + `read > 0` 判定成功，未校验 206 / `Content-Range` 或读满 128 KiB；后续校验和与按序回退可自愈，视为可接受探测启发式边界（沿用 rev1 判断）。
- `order_urls_by_probe` 为 `pub(crate)`，仅本模块与子模块测试使用，可收窄为私有函数；纯风格项，可选。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
