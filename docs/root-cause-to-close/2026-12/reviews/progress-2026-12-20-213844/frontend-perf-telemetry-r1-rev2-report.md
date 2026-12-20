## 范围

- scope：frontend-perf-telemetry
- phase：r1
- rev：2
- 审查文件：manifest r1 rev2 Scope ownership 归属本 scope 的 19 个 `adlo/frontend/src/**` 文件（`appPerfMetrics.ts`、`useAppStartup.ts`、`kernel/types.ts`、`main.tsx`、`mock/mock-shared-workspace.ts`、`vite-env.d.ts`、`test-fixtures/appInfo.ts` 及 11 个新增/调整用例与夹具）。`frontend/dev/logFlags.mjs`、`adlo/scripts/**`、Rust 侧文件只作契约上下文核对，未在其它 scope 产出 finding。
- 实跑记录（仅单文件定向测试，无 dev server、无全量门禁）：
  - `pnpm --dir adlo/frontend run test:one -- src/app/utils/__tests__/appPerfMetrics.lifecycle.test.ts` → 1 file / 1 test passed。
  - `pnpm --dir adlo/frontend run test:one -- src/app/utils/__tests__/appPerfMetrics.test.ts` → 1 file / 8 tests passed。
- 契约核对（概要）：
  - `appPerfMetrics.ts` 顶层仅 `installGlobalPerfApi()`，无自动采样；`resolveAutoPerfTelemetryEnabled` 在 `!runtimeRequested || env.test` 时恒 false，否则 `env.dev || env.buildAllowed`；`startPerfSampling` 调 `ensureObservers()`、`snapshotPerf` 不再调；`stopPerfSampling` 清 `sampleTimer` 并调 `teardownObservers()`（disconnect + 清 lagTimer + 归零 lag 窗口）。
  - 注释与代码逐句核对：`appPerfMetrics.ts` 头部/`startAutoPerfTelemetry`/`window.__adlPerf.help`、`vite-env.d.ts`、`main.tsx`、`kernel/types.ts` 的说明与 `release.mjs:199`（正式强制 `0`、`--local` 强制 `1`，`release:build:local` 经 `release-local.mjs` 转调 `release.mjs build --local`）、`logFlags.mjs` 的 `--perf-telemetry` 映射、Rust `perf_telemetry_enabled`（serde default false）一致。
  - rev2 相对 rev1 仅修订 F1/F2 对应断言与用例标题；未发现新引入回归或契约错误。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，观察器生命周期用例只断言 timer）：**已关闭**。`appPerfMetrics.lifecycle.test.ts` 现以 `vi.stubGlobal('PerformanceObserver', FakePerformanceObserver)` 注入记录 `observe/disconnect` 的桩类：断言 fresh import 后定时器 0 且 observer 未创建、`snapshotPerf()` 后定时器与 observer 仍为 0、`startPerfSampling(1000)` 创建 1 个 observer 且 `observe([{ entryTypes: ['longtask'] }])`、`stopPerfSampling()` 后定时器 0 且 `disconnectCount === 1`、重复 stop 不重复断开（仍为 1）、再推进 5s 不新增采样。删除性推演：删 `teardownObservers()` 中 `longTaskObserver.disconnect()` → `disconnectCount 0 != 1` 红；删 `teardownObservers()` 调用 → lagTimer 未清、timer 计数非 0 红；删 `ensureObservers()`（start 内）→ instances 为 0 红；删 `longTaskObserver = null` → 重复 stop `disconnectCount 2 != 1` 红；若顶层恢复自动启动或 `snapshotPerf` 恢复 `ensureObservers()` → 定时器/instances 断言红。主 `appPerfMetrics.test.ts` 对应用例标题已收窄为「stopPerfSampling 释放采样与 lag 定时器，snapshotPerf 不创建定时器」，与其定时器断言一致（简报 §5.9）。实跑该用例文件通过。
- F2（low，`startAutoPerfTelemetry` 幂等注释无回归保护）：**已关闭**。`appPerfMetrics.test.ts` 的 `startAutoPerfTelemetry 按能力与请求启动，默认不启动也不留后台定时器` 用例在首次允许启动并推进 10s（samples 2）后，再次同参调用并断言：返回 true、`perfSamples()` 仍为 2、定时器计数不变、再推进 10s 后恰为 3。删除性推演：把 `sampleTimer === null` 守卫改为 `true` 后，二次调用会先 `stopPerfSampling()` 再 `startPerfSampling()` 立即多采一条，`perfSamples()` 为 3 != 2 红；删掉 `startPerfSampling(DEFAULT_PERF_SAMPLE_INTERVAL_MS)` 则首次调用后 samples 0 != 1 红。JSDoc「重复调用不重置已有采样」现由断言约束。实跑该用例文件通过（8/8）。

## 新增发现

- 无。

## 记录不修

- help 文案精度（可选，沿用 rev1）：`appPerfMetrics.ts:380` 仍为 `window.__adlPerf.snapshot() - current metrics (sync)`；未 `start()` 时 longtask/lag 不再累积，注释已写明采样由 `startPerfSampling` 启动，不影响默认关闭语义。
- 夹具对齐（可选，沿用 rev1）：各测试夹具显式补 `perfTelemetryEnabled: false`，而类型字段为可选；与 Rust 序列化形状对齐，无害。
- 文档/ADR/GLOSSARY/技能中「默认自动采样」旧表述（ADR-0055、ADR-0052 引用、GLOSSARY、performance 手册、进度文件测试接缝措辞等）按简报 §2/§5.2.1 留 P5 统一同步，不列为代码 finding。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0。
