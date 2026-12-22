## 范围

- scope：release-telemetry
- phase：r1
- rev：3
- 审查文件（9）：`adlo/crates/adl-logging/src/perf_telemetry.rs`、`adlo/frontend/src/app/hooks/useAppStartup.ts`、`adlo/frontend/src/app/utils/__tests__/appPerfMetrics.test.ts`、`adlo/frontend/src/app/utils/appPerfMetrics.ts`、`adlo/frontend/src/main.tsx`、`adlo/frontend/src/vite-env.d.ts`、`adlo/scripts/check-release-guards.test.mjs`、`adlo/scripts/release.mjs`、`adlo/scripts/release/build-env.mjs`
- 只读审查（源码 + 测试静态推演），未运行测试套件、未启动 dev server（无端口占用）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

1. 已关闭（rev2 F1）—— `appPerfMetrics.ts:365-366` 的 `resolveAutoPerfTelemetryEnabled` 注释已补上 `autoDefault` 条件：现为“自动遥测启动决策（独立真源）：测试环境恒关；正式发布无能力恒关；dev 需本次显式请求；非 dev 且能力允许时按本次显式请求或构建期默认开关（autoDefault）启动。”，与实现 `:372-381`（先 `test` 恒关，再 `dev` 只看 `runtimeRequested`，再 `!buildAllowed` 关，最后 `runtimeRequested || env.autoDefault`）及测试注释 `appPerfMetrics.test.ts:121-130` 逐句一致。
2. 仍关闭（rev1 F1）—— 旧口径已清除：`appPerfMetrics.ts:2,7-12,444-453`、`perf_telemetry.rs:1`、`useAppStartup.ts:26-27`、`main.tsx:10`、`vite-env.d.ts:7-17`、`release.mjs:198-204,266-268`、`build-env.mjs:4-6`、`check-release-guards.test.mjs:175-264` 均写“本地测试构建默认开启 / dev 显式 opt-in / 正式发布编译期关闭”；全 scope 回扫无残留旧口径（`check-release-guards.test.mjs:137` 的 `opt-in` 属 E2E feature，无关）。
3. 仍关闭（rev1 F2）—— `appPerfMetrics.test.ts:121-126` 保留负向断言 `resolveAutoPerfTelemetryEnabled(false, env({ buildAllowed: true })).toBe(false)` 与正向 `buildAllowed+autoDefault` 断言，并覆盖正式发布 fail-closed（`:128-130`）、dev 忽略 default（`:132-134`）、test 恒关（`:135-140`）；`startAutoPerfTelemetry` 默认启动断言 `:189-197` 保留。删除性推演：删除实现 `:381` 的 `|| env.autoDefault` 或改为 `return true`，对应断言立即变红。

## 新增发现

- 无。本轮未引入新回归：`appPerfMetrics.ts` 实现与调用链（`useAppStartup.ts:24-29` → `startAutoPerfTelemetry` → `resolveAutoPerfTelemetryEnabled`）、构建通道 `build-env.mjs:11-15` 写入两个开关、`release.mjs:198-205` 在 `cargo tauri build` 前调用、`check-release-guards.test.mjs:175-264` 断言均自洽。

## 记录不修

- 未运行任何自动化测试套件；上述删改推演仅基于读取源码与用例断言。
- `docs/**`（ADR 0060、性能手册等）不在 R1/R2 审查范围，本轮未产出 finding。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
