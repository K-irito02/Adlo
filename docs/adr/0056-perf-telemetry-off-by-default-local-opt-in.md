# 性能遥测默认关闭，仅本地测试构建显式 opt-in

> 状态（2026-12-23）：部分被 [ADR 0060](./0060-local-test-build-autoperf-telemetry-default-on.md) 修订——本地测试构建改为默认自动开启；dev 显式 opt-in 与正式发布编译期关闭规则仍有效。

## 背景

[ADR 0055](./0055-auto-perf-telemetry-rolling-log.md) 将自动性能遥测改为默认随应用运行并滚动落盘，用于真实长时使用取证。但正式发布版长期运行会持续产生本地诊断文件（有界但最坏约 12 × 16 MiB），并常驻 10 秒/1 秒定时器、长任务观察器与周期 IPC/文件写入；用户要求发布版关闭自动遥测，只在本机使用测试构建做真实测试时按需开启。

## 决定

1. **默认关闭**：前端模块加载不再自动启动采样。正式发布构建由 `release.mjs build` 强制在编译期关闭自动遥测能力；本地测试构建（`release:build:local`）允许能力但默认仍不启动；开发预览允许能力；其它构建 fail-closed（未设置能力即关闭）。
2. **显式 opt-in**：只有本次启动显式请求 `ADL_PERF_TELEMETRY=1` 或 `--perf-telemetry`、且当前构建允许能力时，才启动 10 秒采样与有界滚动 JSONL 写入；请求由 shell 与 adl-server 经运行信息上报前端，停止采样时同步释放定时器与观察器。
3. **手动入口与有界写入保留**：`window.__adlPerf` 手动入口在所有构建保留，显式 `start(ms)` 才采样/落盘；有界 `PerfLog` 与浏览器预览写入路由只在显式自动遥测或手动 `start()` 时触发；旧版本已生成的 `perf-logs-*.jsonl` 不自动删除。
4. **只含度量**：沿用 ADR 0055 决定 3。

## 备选

- **维持 0055 的默认自动采样**：长时问题取证更方便，但发布版常驻写入/定时器与磁盘占用不可接受；仅在本地构建显式请求开启时可接受。
- **删除整套自动遥测与滚动写入**：正式版零风险，但失去本地真实长测自动落盘、崩溃后可回看的现场时间线。
- **应用内设置开关**：可持久切换但扩大配置与 UI 契约；本地测试用每次启动显式 opt-in 已足够。

## 后果

- 正式发布默认不创建自动遥测的定时器/观察器、不发起周期 IPC、不写 `perf-logs-*.jsonl`；本地测试需显式开启。
- 显式开启时仍遵守有界滚动：2 小时时间窗、单文件 16 MiB 分片、保留最近 12 个文件。
- 相关性能手册、日志与取证文档、发布技能按默认关闭/显式 opt-in 同步。

## 相关

- 取代：[0055 性能遥测默认自动采样并写有界滚动日志](./0055-auto-perf-telemetry-rolling-log.md) 的默认自动采样与常驻自动写入策略（只含度量仍有效）
- 前置：[0052 终端输出合批与有界背压](./0052-terminal-output-coalescing-and-backpressure.md)（性能计数与手动入口保留）
- 手册：[auto-perf-telemetry-handoff.md](../performance/auto-perf-telemetry-handoff.md)、[terminal.md](../architecture/features/terminal.md#输出合批与背压)、[log-system-manual.md](../development/log-system-manual.md)
- 代码：`adlo/frontend/src/app/utils/appPerfMetrics.ts`、`adlo/crates/adl-logging/src/perf_telemetry.rs`、`adlo/crates/adl-logging/src/perf.rs`、`adlo/src-tauri/src/commands/app.rs`、`adlo/frontend/dev/previewWorkspaceService/logging.ts`、`adlo/scripts/release.mjs`
