## 范围

- scope：release-telemetry
- phase：r2
- rev：1
- 审查文件（9）：`adlo/crates/adl-logging/src/perf_telemetry.rs`、`adlo/frontend/src/app/hooks/useAppStartup.ts`、`adlo/frontend/src/app/utils/__tests__/appPerfMetrics.test.ts`、`adlo/frontend/src/app/utils/appPerfMetrics.ts`、`adlo/frontend/src/main.tsx`、`adlo/frontend/src/vite-env.d.ts`、`adlo/scripts/check-release-guards.test.mjs`、`adlo/scripts/release.mjs`、`adlo/scripts/release/build-env.mjs`
- 只读审查（r2-rev1 快照 diff + 当前源码 + 测试静态推演），未改源码/配置，未运行测试套件，未启动 dev server（无端口占用）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（r1-rev3 报告为 0 项；本轮为 r2 首轮，针对 r2-rev1 快照审查）。

## 新增发现

以下 R2 清理轴核对结果（无 finding）：

- 死代码 / 未使用导出：`PERF_TELEMETRY_DEFAULT_ENV` 由 `build-env.mjs:9` 导出、`build-env.mjs:13` 写入并被 `check-release-guards.test.mjs:11,177,186,191,200` 消费；`autoDefault` 在 `PerfTelemetryEnv`、`readPerfTelemetryEnv`、`resolveAutoPerfTelemetryEnabled` 与测试中均有读写；`VITE_ADL_PERF_TELEMETRY_DEFAULT` 在 `vite-env.d.ts:15` 声明并在 `appPerfMetrics.ts:360` 读取。无新增未使用字段/导出/变量。
- 冗余守卫 / 多余防御：`resolveAutoPerfTelemetryEnabled`（`appPerfMetrics.ts:368-382`）的 `test` / `dev` / `!buildAllowed` / `runtimeRequested || autoDefault` 四个分支互斥且各自对应测试断言（`appPerfMetrics.test.ts:112-140`），无重复判断；`startAutoPerfTelemetry`（`:388-399`）仍保留 `sampleTimer === null` 幂等守卫并由 `:171-181` 锁定。`build-env.mjs:11-14` 仅写入两个构建期开关，无多余分支。
- 重复构建通道判断：构建期通道只在 `build-env.mjs` 写入、`appPerfMetrics.ts:356-361` 读取一次、`resolveAutoPerfTelemetryEnabled` 单点决策；`useAppStartup.ts:24-29` 与 `main.tsx:7` 仅转交/注释，无第二处判断。
- 注释 / 日志 / 测试文案一致性：`perf_telemetry.rs:1`、`useAppStartup.ts:26-27`、`appPerfMetrics.ts:2,7-12,349-352,364-366,384-386,444-453`、`main.tsx:7`、`vite-env.d.ts:6-15`、`release.mjs:198-204,266-268`、`build-env.mjs:4-6` 与实现（dev 只看显式请求、非 dev 且能力允许按显式请求或 `autoDefault`、正式发布两开关强制 `"0"`、`--local` 两开关强制 `"1"`）逐句一致；测试标题与新增断言一致（`appPerfMetrics.test.ts:97,143`、`check-release-guards.test.mjs:175`）。
- 测试保持性（删除性推演）：删除 `appPerfMetrics.ts:360` 的 default 读取或 `:381` 的 `|| env.autoDefault`，`appPerfMetrics.test.ts:124-126,190-196` 立即变红；删除 `build-env.mjs:9` 或 `:13` 的 local 赋值，`check-release-guards.test.mjs:185-203` 变红；改回 `release.mjs:203/204` 任一日志文案，`:222-231` 源码断言变红。`appPerfMetrics.ts:375-377` 的 dev 分支与 `:378-380` 的 `!buildAllowed` 分支各有独立断言覆盖。

- 无。

## 记录不修

- 未运行任何自动化测试套件；上述删改推演基于读取源码与用例断言。
- `docs/**`（ADR 0056/0060、性能手册等）不在 R1/R2 审查范围，本轮未产出 finding，留 P5 同步。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
