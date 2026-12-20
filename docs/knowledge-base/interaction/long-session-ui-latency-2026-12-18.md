# 长时使用后 UI 卡顿与 hover 反馈延迟：多路径累积审结（2026-12-18）

> 状态：已完成修复并本地同版本构建 v0.1.7（未发布）；P0–P6 见
> [进度文件](../../root-cause-to-close/2026-12/progress-2026-12-18-202344.md)；
> 自动遥测与排查手册见 [auto-perf-telemetry-handoff.md](../../performance/auto-perf-telemetry-handoff.md)；
> 决策见 [ADR 0055](../../adr/0055-auto-perf-telemetry-rolling-log.md) / [ADR 0056](../../adr/0056-perf-telemetry-off-by-default-local-opt-in.md)（2026-12-20 起默认关闭，仅本地测试构建/dev 显式 opt-in）。

## 症状

- 应用连续使用数小时后整体变慢：鼠标悬停在带反馈动效的元素上，动效落位慢于鼠标移动（鼠标已在第二个元素，界面反馈仍停在第一个），需要停留一会才跟上；
- 其它应用仍流畅；
- 不一定伴随终端大输出（终端合批/背压已于 v0.1.6 上线，见 [terminal-output-backpressure-2026-12-13.md](./terminal/terminal-output-backpressure-2026-12-13.md)）。

## 根因结论

不是单点泄漏，而是**多路径主线程/后台/内存/磁盘压力随使用时长累积放大**：

- 前端：hover tooltip 触发 OverlayManager 全文档 18 选择器查询 + 多订阅者强制布局；隐藏着陆页常驻 rAF 与视频解码；隐藏 TUI 保留 WebGL 上下文；隐藏/折叠面板轮询与宽选择器唤醒 store；搜索重算与树/git 刷新重复；`siteMetaCache`、favicon 与通知等模块级缓存无界；生产终端输出走高频 `console.debug` 进入 `debugLogCollector` 整表 IPC；
- 后端：每事件同步日志写盘/flush + 完整事件 Debug 格式化；browser/download/storage 同步 Tauri 命令在主线程做 SQLite/FS/等待；silent WebView 全局表泄漏；下载监控线程累积与全表扫描；git watcher 递归整个 `.git` 触发 objects 事件风暴；`/ws/workspace` 半开连接无空闲/写超时。

## 修复要点（P4 审查后）

1. **hover/浮层**：`OverlayManager` 先过滤无关 DOM 变更（忽略 tooltip 子树），每批只查一次并共享浮层矩形；工具提示不再随 DOM 规模线性变慢。
2. **隐藏负载**：着陆页视频/帧循环仅在有可见 surface 时运行；WebView 挂起调度器常驻并按闲置销毁（面板隐藏也生效）；TUI 宿主不可见/文档隐藏时释放 WebGL，恢复可见重建并延迟 refit（含 `visibilitychange` 路径）。
3. **有界缓存与清理**：`siteMetaCache` 值/条目双上限 + origin 索引；favicon 缓存与自愈表有界；通知列表与活动弹窗一致性；页面元数据/标签 URL/准备态在标签关闭时清理。
4. **隐藏/折叠面板降载**：系统监控、剪贴板、文件树/搜索按可见性与折叠态暂停重算或轮询；浏览器媒体状态改 diff 订阅避免 App 随标签更新重渲染。
5. **重复刷新收敛**：搜索重算不再重复拉 git/树；hover 变更预取 in-flight 去重、只缓存轻量预览。
6. **日志热路径**：前端生产 `output.chunk` 仅 DEV、慢 `output.flush` 才记录；后端 EventBus 不再 Debug 完整事件、终端日志按时间窗批量 flush。
7. **主线程与后台线程**：browser 命令（含 site_meta 与重下载导航）统一 FIFO 异步锁 + `spawn_blocking`，download/storage 查询转异步；browser 缓存/冷却表设上限；下载监控按 id 单行查询、DB 错误告警重试、记录不存在才退出、paused 降频；watcher 回调前过滤 + git 元数据分路径递归；WS 90s 空闲/10s 写超时。
8. **性能遥测**：2026-12-20 起默认关闭（正式发布编译期无自动遥测能力）；仅本地测试构建/dev 显式请求 `ADL_PERF_TELEMETRY=1` / `--perf-telemetry` 时按每 10 秒采样（2h 环形缓冲），异步写有界滚动 JSONL（2h 窗、16MiB 分片、保留 12 个文件）；`window.__adlPerf` 手动入口保留。

## 复用的经验

- **先证明再修**：本轮先对每条路径建红测/真实现场日志（发布版 `adl-server-logs.txt` 里 328 条完整 `FilesChanged` Debug 落盘就是 B-H1 的直接证据），多组件并发路径不可只靠手感或单条日志归因。
- **修根因后审视同类模式**：同一类问题（同步 Tauri 命令、无界 Map、轮询未随可见性暂停、hover 时全文档布局）经常跨多个模块重复；P4 R1 审查又发现 browser 命令并发乱序、冷却表/robots 缓存无界等同类缺口，一并收敛。
- **测试接缝要锁调用点**：恢复可见 refit 首次用例只锁了 prop 变化路径，`visibilitychange` 分支删掉仍绿；按审查意见改为先落实立即 fit、清空 spy 后再推进定时器断言第二次测量，才有删除性保护；遥测写失败用例同理锁住「只告警一次且后续采样继续」。
- **有界遥测不是调试日志**：自动遥测只写度量与计数，不含地址/文件内容/标题/凭据；失败只告警一次不阻塞界面；滚动上限保证长期运行不会撑爆磁盘。

## 下次怎么复现与取证

- 读 `<数据根>/logs/perf-logs-*.jsonl`（本地测试构建/dev 显式 opt-in 时写入，2h 滚动最近 12 个文件；旧版遗留文件不自动删除）或浏览器预览 `<app dir>/.adl-logs/`；字段判读与时间线对齐步骤见 [auto-perf-telemetry-handoff.md](../../performance/auto-perf-telemetry-handoff.md)。
- 若需深度实时取证，按 [session-evidence.md](../../agents/session-evidence.md) 使用 `ui-probe --attach` / `cdp-eval.mjs`；自动遥测不需要调试端口。
- 新怀疑点先对照进度文件「记录未修」清单与本文已修项，避免重复调查；再用 `root-cause-to-close` 走 P0（先紧反馈环）。
