## 范围

- scope：backend
- phase：r1
- rev：3
- 覆盖文件：manifest `## Scope ownership` 中 `backend` 的 21 个文件（`adlo/crates/**`、`adlo/src-tauri/**`）；本回复审 rev3 相对 rev2 有变化的 `adlo/src-tauri/src/commands/browser.rs`、`browser_webview_setup.rs`、`download_commands.rs`、新增的 `commands/mod.rs` 与 `adlo/crates/browser/src/download_handler.rs`，其余文件与 rev2 快照字节相同，沿用 rev2 已关闭结论。
- 对照需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-18-202344.md`（P4 rev2/rev3 修复记录与测试缺口理由）。
- 未运行测试套件；按只读快照 + 源码阅读 + 删除性推演核对。仅写入本报告文件。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- rev2 F1（下载监控 fallback 吞 DB 错误）：已关闭——`browser_webview_setup.rs:490-509` fallback 改为 `match download_manager.list_downloads()`：`Err(error)` 记 warn 并 `continue` 重试，`Ok(records)` 才按路径查找；`:511-522` 仅 `None`（确认无行/无匹配）才 `break`。`download_handler.rs:64-67` 重复 InProgress 下载分支将 `existing.id` 写入 `last_record_id`，`browser_webview_setup.rs:366-370` 取到非空记录 id 后走 `get_record_optional` 单行查询，不再依赖空 id 全表 fallback。`:475-476` 注释“查询错误（id 分支与 fallback）告警后继续轮询；只有确认无记录才结束线程”与当前两分支行为一致。
- rev2 F2（site_meta/redownload 未纳入串行队列）：已关闭——`browser.rs:1383-1390` `serial_browser_cmd` 提升为 `pub(crate)`；`browser_site_meta_clear`（`:1488-1503`）、`browser_site_meta_upsert`（`:1506-1519`）、`browser_site_meta_remove`（`:1523-1537`）均改经 `serial_browser_cmd` 执行 `PageMetaService` 写操作；`download_commands.rs:478-488` 的 `download_redownload` navigate 也改经 `crate::commands::browser::serial_browser_cmd`，与 `browser_navigate_tab`/`browser_destroy_tab` 共享同一 FIFO 锁；navigate 失败仍清理 pending 并返回错误。全仓 `navigate_tab(` 调用点仅剩这两处，均已串行化。
- rev2 F3（测试缺口）：已关闭（主缺口）——`commands/mod.rs:50-67` 新增 `serial_browser_cmd_preserves_arrival_order`：两任务并发经 `serial_browser_cmd` 派发，第一个 sleep 30ms 后写 1、第二个立即写 2，断言最终顺序 `[1,2]`；删除 `BROWSER_CMD_LOCK`/`serial_browser_cmd` 的互斥串行（改为各自 `spawn_blocking`）时第二个闭包会在第一个 30ms 睡眠期间先写入 → 断言 `[2,1]` 变红，具备回归保护。其余测试缺口理由已记录在进度文件 P4“记录不修（rev2/rev3 测试缺口理由）”5 条，逐条核对无具体技术异议，接受：进程级 `OnceLock` 表无注入点/易污染并行用例、git watcher 运行期目录依赖 OS notify 递归语义易 flaky、LogManager 无时钟/writer 注入口、`cleanup_audio_handler` 依赖真实 WebView2 COM 回调、下载监控 fallback 循环依赖固定 500ms sleep + 阻塞 reqwest client；`get_record_optional` 语义由 `download_manager` 既有获取记录单测路径间接覆盖，warn/retry 分支代码核对与注释一致。调用点接线（site_meta/redownload 使用 `serial_browser_cmd`）仅由代码核对，见记录不修。

## 新增发现

- 无。rev3 将 `download_redownload` 的 navigate 并入全局串行队列后，挂起/取消/错误清理路径与 rev2 一致；`serial_browser_cmd` 返回的 `CommandError` 仅用于 `spawn_blocking` join 失败并被转为 `AppError::Internal`，navigate 自身错误仍按原 `AppError` 保留并触发 pending 清理。site_meta 命令改经串行队列后错误仍通过 `ipc(result)` 返回，与 rev2 已确立的返回通道一致。未发现 rev3 引入的回归或契约错误。

## 记录不修

- 测试缺口已接受理由（补充）：`serial_browser_cmd_preserves_arrival_order` 只验证串行队列原语本身，未覆盖三个 site_meta 命令与 `download_redownload` 调用点的接线；删除调用点包装仍无测试变红，但命令入口需要 `State`/`AppHandle`/WebView2，构造成本高，接受以代码核对 + 原语单测覆盖。
- `download_commands.rs:485-488`：`serial_browser_cmd` 的 `Err(CommandError)` 转 `AppError::Internal(e.to_string())` 会把 `CommandError` 的展示前缀带入导航失败文案（仅 join 失败路径，错误文本细节，不影响行为/清理逻辑）。
- 失败测试缺口理由留档：进度 `P4 记录不修` 第 (1)-(5) 条（robots/cooldown 进程级静态表、git watcher 运行期目录、LogManager 节流无时钟注入、cleanup_audio_handler 依赖 WebView2 COM、下载监控 fallback 循环结构）——已核实与代码现状相符并接受。
- 文档/进度措辞漂移（如 `progress-2026-12-18-202344.md:143,147` 与 `docs/performance/auto-perf-telemetry-handoff.md`）留 P5 同步，不在 R1 需修复项。
- 沿用 rev2「记录不修」中与本次改动无关的纯风格项（`watch.rs` `_git_meta` 死参、`lib.rs` `pub mod perf`、`get_record` 文档注释、async 命令中单行 SQLite 等）。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0。
