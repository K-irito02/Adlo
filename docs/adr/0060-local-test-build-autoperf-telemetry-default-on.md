# 本地测试构建默认开启性能遥测，正式发布仍编译期关闭

## 背景

[ADR 0056](./0056-perf-telemetry-off-by-default-local-opt-in.md) 将自动性能遥测改为默认关闭，本地测试构建与开发预览都需要每次启动显式请求 `ADL_PERF_TELEMETRY=1` 或 `--perf-telemetry`。本地真实测试时用户希望直接双击应用快捷方式或用其它常规方式启动本地测试包即默认开启采样，不再依赖每次手动传参；正式发布包仍必须保持零自动遥测能力。

## 决定

1. **本地测试构建默认开启**：`release:build:local` 由构建期 `VITE_ADL_PERF_TELEMETRY_DEFAULT=1` 写入默认开启标记；本地测试包每次启动自动启用 10 秒采样与有界滚动 JSONL 写入，无需启动参数。显式 `ADL_PERF_TELEMETRY=1` / `--perf-telemetry` 仍兼容，不写入任何持久设置。
2. **dev 预览保持显式 opt-in**：开发预览仍默认关闭，仅在本次启动显式请求且构建允许能力时启动；正式发布构建由 `release.mjs build` 强制 `VITE_ADL_PERF_TELEMETRY_ALLOWED=0` 与 `VITE_ADL_PERF_TELEMETRY_DEFAULT=0`，编译期关闭自动遥测能力。
3. **边界保留**：测试环境恒关；能力未允许的构建 fail-closed；`window.__adlPerf` 手动入口与有界滚动写入保留；旧版 `perf-logs-*.jsonl` 不自动删除。

## 备选

- **继续要求每次显式传参（ADR 0056 原策略）**：正式发布零风险，但本地真实测试从快捷方式或常规方式启动时不会开启采样，容易漏取证。
- **把 `ADL_PERF_TELEMETRY=1` 写入用户环境变量或配置**：能实现默认开启但污染持久环境/配置，并让正式发布依赖运行期环境判断；改为构建期显式标记并由正式发布强制覆盖更可控。

## 后果

- 本地测试包默认每 10 秒采样并写 `<数据根>/logs/perf-logs-*.jsonl`（2 小时时间窗、单文件 16 MiB 分片、保留最近 12 个文件）；用户可按需 `window.__adlPerf.stop()`。
- 正式发布包仍无自动遥测能力，不启动采样定时器/observer，不写 `perf-logs-*.jsonl`。
- 性能手册、日志说明与发布技能中的“本地测试构建默认关闭”描述需按本地默认开启、dev/正式发布边界同步。

## 相关

- 修订：[0056 性能遥测默认关闭，仅本地测试构建显式 opt-in](./0056-perf-telemetry-off-by-default-local-opt-in.md)（本地测试构建默认值改为开启；dev opt-in 与正式发布编译期关闭保留）
- 前置：[0055 性能遥测默认自动采样并写有界滚动日志](./0055-auto-perf-telemetry-rolling-log.md)（只含度量、有界滚动策略仍有效）
- 手册：[auto-perf-telemetry-handoff.md](../performance/auto-perf-telemetry-handoff.md)、[log-system-manual.md](../development/log-system-manual.md)
- 代码：`adlo/scripts/release/build-env.mjs`、`adlo/scripts/release.mjs`、`adlo/frontend/src/app/utils/appPerfMetrics.ts`、`adlo/frontend/src/vite-env.d.ts`
