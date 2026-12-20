## 范围

- scope：frontend-perf-telemetry
- phase：r2
- rev：2
- 审查文件：manifest r2 rev2 Scope ownership 归属本 scope 的 19 个 `adlo/frontend/src/**` 文件（`appPerfMetrics.ts`、`useAppStartup.ts`、`kernel/types.ts`、`main.tsx`、`mock/mock-shared-workspace.ts`、`vite-env.d.ts`、`test-fixtures/appInfo.ts` 及 11 个新增/调整用例与夹具，其余为 `perfTelemetryEnabled: false` 夹具补全）。`frontend/dev/logFlags.mjs`、`adlo/scripts/**`、Rust 侧文件只作契约上下文核对，未在其它 scope 产出 finding。
- 实跑记录：本轮为静态清理复审，未实跑测试（主代理自报已跑 `appPerfMetrics.test.ts` / `appPerfMetrics.lifecycle.test.ts` / `log-flags-core.test.ts` 共 3 files / 20 tests passed 与静态 `check:review` 通过）；未启动 dev server。结论不依赖运行时判定。
- 清理核对（概要）：
  - `appPerfMetrics.ts`：`createObservers` 现仅保留 `typeof PerformanceObserver !== 'undefined'` 平台能力守卫与 `observe` 的跨浏览器 longtask 不支持 catch（正当边界处理），无恒真 null 守卫；唯一的 `createObservers()` 调用在 `startPerfSampling` 的 `stopPerfSampling()` 之后（:278-279）。`teardownObservers` 无 try/catch 空块，`disconnect()` 直接释放并置空；`longTaskObserver !== null` / `lagTimer !== null` 守卫承载重复 `stopPerfSampling` 幂等语义，由 `lifecycle.test.ts:55-56` 断言保护（删掉守卫会让 `disconnectCount` 变 2）。
  - 导出与字段消费：`resolveAutoPerfTelemetryEnabled` 被 `startAutoPerfTelemetry` 与决策用例消费；`startAutoPerfTelemetry` 被 `useAppStartup` 注册到启动 effect 并用例验证；`PerfTelemetryEnv` / `readPerfTelemetryEnv` 为默认参数所需；`RuntimeInfo.perfTelemetryEnabled` 被 `useAppStartup` 读取，mock/夹具均显式补 `false`；`help` 对象仅新增/替换为展示文案（`enableInRelease` → `enableAuto`），全仓零外部读取该键，无残留引用。
  - 诊断日志：本轮无新增 `console.*`；`persistPerfSample` 的单次 `console.warn` 为既有失败告警（非本轮新增），保留合理。
  - `useAppStartup.ts`：`perfTelemetryRequested` 由 `appInfo?.runtime?.perfTelemetryEnabled === true` 派生并作为 effect 依赖，无冗余守卫或不可达分支；`useAppStartup.test.ts` 用例有真实断言（删掉 effect 调用会因 `toHaveBeenLastCalledWith(false)` 变红）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，死代码；`teardownObservers` 的 `disconnect()` try/catch 空块）：**已关闭**。`appPerfMetrics.ts:116-127` `teardownObservers` 已改为直接 `longTaskObserver.disconnect(); longTaskObserver = null;`，无 try/catch 空块；`lagTimer` 清理与 lag 计数归零保留，注释与最终行为相符。
- F2（low，死代码；`ensureObservers` 两个恒真 null 守卫）：**已关闭**。`appPerfMetrics.ts:79-113` 已重命名为 `createObservers` 并删除 `longTaskObserver === null` / `lagTimer === null` 条件，直接创建 observer 与 lag interval；全仓仅 `startPerfSampling` 一处调用（:279），其首行先 `stopPerfSampling()` → `teardownObservers()` 置空槽位，前置注释已说明该唯一调用约定。`teardownObservers` 内的 null 守卫为重复 `stopPerfSampling` 幂等所需，非死分支。未引入新的死分支或多余防御。

## 新增发现

- 无。

## 记录不修

- 重复用例（可选，沿用 rev1）：`appPerfMetrics.test.ts:140-160` 的「stopPerfSampling 释放采样与 lag 定时器，snapshotPerf 不创建定时器」与 `appPerfMetrics.lifecycle.test.ts:28-61` 的定时器/快照部分重叠，两处标题与断言均真实，冗余覆盖无害。
- `RuntimeInfo.perfTelemetryEnabled?: boolean` 可选字段（可选，沿用 rev1）：与 Rust `#[serde(default)]` 及 `=== true` 防御一致，夹具均已显式补 `false`；收紧为必填属类型层可选优化。
- help / 注释精度（可选，沿用 rev1）：`appPerfMetrics.ts:375` snapshot 文案未写未启动采样时 longtask/lag 不累积；`snapshotPerf` 注释未提同步重置窗口计数；不影响默认关闭语义，可按需澄清。
- 文档 / ADR / GLOSSARY / 技能与进度文件中旧「默认自动采样」及测试接缝措辞，按简报 §2/§5.2.1 留 P5 统一同步，不列为代码 finding。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
