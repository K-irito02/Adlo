## 范围

- scope：backend-rust（`adlo/crates/**`、`adlo/browser-engine/**`、`adlo/resources/**`）
- phase：r1
- rev：5
- 审查对象：相对 rev4 有变化的 scope 文件（`adlo/crates/browser/src/download_manager.rs`、`adlo/crates/browser/src/download_range_resume.rs`，经逐字节比对 rev5 仅这两个文件变化），定向复核 rev4 F1/F2/F3 是否关闭及修复是否引入回归；对照当前源码绝对值复核。
- 运行环境：未启动任何 dev server / 浏览器 / 后台进程，未占用端口；未运行测试套件（仅读源码与 diff 做删除性推演）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（restart/Range worker 先释放 claim 再清理的竞态与注释不符）：**已关闭**。`spawn_non_resumable_restart_claimed` 的 `release_non_resumable_restart` 已从 `rt.block_on` 内的 transfer 结束处移到 block_on 之后、线程闭包退出前的唯一收尾点（`download_manager.rs:459-462`），async 块内的两个提前 `return`（`:377`、`:410`）只返回 async 块，之后仍经过 release；正常完成/失败/取消清理均在释放前执行。Range worker 同构调整为在关闭 `block_on` 之后释放 `range_resume_inflight`（`:1261-1265`），提前 `return`（`:1171`、`:1206`）同样不会跳过 release。spawn 失败路径仍通过 `map_err` 释放 restart claim（`:464-467`）与 range guard（`:1267-1271`）；resume 前置失败路径（DB 连接/执行失败、metadata 读取失败、claim 被占用）均不持有或显式释放 claim（`:1036-1051`、`:1130-1136`）。注释已改为“清理完成后才释放 claim”（`:264-265`、`:330-332`、`:460-461`、`:1019-1025`、`:1263-1264`），与实现顺序一致。
- F2（零调用 pub 死方法 + 仅模块内使用的 pub claim + 失效 progress-monitor 注释）：**已关闭**。无调用方的 `spawn_non_resumable_restart` 已删除，`resume_download` 只直接调用 `spawn_non_resumable_restart_claimed`（`:1054`）；`try_claim_non_resumable_restart` / `release_non_resumable_restart` 已降为私有 `fn`（`:260`、`:266`），全仓 `*.rs` 检索无跨模块调用方。全仓检索 “progress monitor / progress-monitor” 已无命中；相关注释与日志已改为当前实际机制（`:135-143`、`:302-307` 附近、`:432`、`:1233`，以及 `download_range_resume.rs:55-59`）。
- F3（manager 级清理用例未能锁住 worker 清理块，缺 Range 覆盖）：**已关闭**。新增 `worker_cleanup_hook` + `wait_at_worker_cleanup_gate`（`download_manager.rs:157-162`、`:195-215`），字段与方法体均以 `#[cfg(test)]` 隔离，生产编译下 gate 为空函数体、字段不存在，不改变生产行为。删除性推演：`non_resumable_restart_fast_resume_is_rejected_until_paused_worker_exits`（`:3253-3316`）在 pause 删除 temp 后、worker 退出清理前经 gate 重建同名 `.crdownload`，再断言 claim 释放且重建 temp 被删除；若删掉 restart worker 的 `should_remove_temp_after_cancel`+`remove_file` 块，worker 会落入 Err(Canceled) 分支保留重建 temp，`wait_for` 在 5s 后超时变红。`manager_cancel_removes_temp_and_keeps_record_canceled`（`:3318-3361`）删掉清理块后 temp 残留断言 `:3353-3356` 变红（`complete_download` 对 Canceled 记录直接跳过，不会代为删 temp）。新增 `range_resume_worker_cleanup_removes_recreated_temp_after_cancel`（`:3363-3414`）走公共 `resume_download`→`cancel_download` 入口，经 gate 重建 temp；删掉 Range worker 清理块后 `:3403-3406` 断言变红。`should_remove_temp_after_cancel_matches_canceled_and_non_resumable_paused`（`:3238-3251`）覆盖谓词本身，与 manager 级调用点测试互补。未见测试标题与断言不一致。

## 新增发现

- 无。修复未引入回归：rev5 仅调整 worker 释放顺序、删除死方法/收窄可见性、清理注释并新增 `#[cfg(test)]` 测试钩子与用例；`download_range_resume.rs` 相对 rev4 仅有注释更新。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
