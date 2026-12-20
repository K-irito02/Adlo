## 范围

- scope：tooling-release-guard
- phase：r2
- rev：3
- 归属文件（3 个）：`adlo/frontend/dev/logFlags.mjs`、`adlo/scripts/release.mjs`、`adlo/scripts/check-release-guards.test.mjs`。
- 审查依据：`review-brief.md`、`manifest-r2-rev3.md`（仅看 r2 rev3 快照：3 个 scope 文件 diff）、上轮报告 `tooling-release-guard-r2-rev2-report.md`、需求真源进度文件 `docs/root-cause-to-close/2026-12/progress-2026-12-20-213844.md`、`tests-ack-r2-rev3.md`；规约读 `review-judgements.md`、`dev-rules.md`、`mandatory-testing.md`、`shell-encoding.md`。
- 只读上下文：`adlo/frontend/src/app/utils/appPerfMetrics.ts`（核实守卫断言引用的符号存在：`VITE_ADL_PERF_TELEMETRY_ALLOWED === '1'`、`installGlobalPerfApi()`、顶层 `if (typeof window !== 'undefined')`、`startAutoPerfTelemetry`）、`adlo/scripts/release/notes.mjs`、`adlo/scripts/check-release-notes.mjs`（核实 `prerelease` 参数接口形状与引用点）。unchanged scopes `frontend-perf-telemetry` / `rust-perf-telemetry` 沿用其 r2 最新零问题报告。
- 实跑：仅单个测试文件 `node --test scripts/check-release-guards.test.mjs`（cwd `adlo/`）→ `tests 7 / pass 7 / fail 0`（284.3ms）；未运行其它测试文件 / 完整测试套件 / `check:changed` 门禁，未修改源码/配置/其它报告，未启动 dev server，未占用端口、无后台进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，死代码，`adlo/scripts/release.mjs:453-457`）— **已关闭**。
  - 实读当前源码确认：原 `if (prerelease) { ... ghArgs.push("--prerelease"); }` 整块（含已重复的「不要给最新版打 prerelease 标记」注释）已删除，`ghArgs` 数组定义（`:436-452`）后直接是 `gh(ghArgs);`（`:453`），中间无残留分支/注释。
  - `:393-397` 的早退守卫保留原样：`if (prerelease) { ... fail("--prerelease is not supported: this project only ships the stable channel"); }`，`fail` 仍为 `:57-60` 写 stderr 后 `process.exit(1)`。
  - 参数签名与调用未变：`:388` 仍为 `async function publish({ tag, notesFile, prerelease })`，`:591-595` 仍传 `prerelease: flag("--prerelease")`；`validateNotes(notes, { prerelease })`（`:421`）与 Gitee 请求体 `prerelease`（`:472`）形状未动。
  - 正常发布路径（未传 `--prerelease`，即 `prerelease === false`）行为不变：删除前后 `ghArgs` 内容完全相同（该分支原本就因守卫恒不在运行期执行）；`--prerelease` 仍以同一错误信息在 `:393-397` 被拒绝。全 `adlo/` 检索 `--prerelease` 仅剩 `release.mjs:7`（用法注释）、`:396`（fail 文案）、`:594`（flag 读取）及 `check-release-notes(.test).mjs` 的独立笔记校验入口，无悬空引用。
  - 静态结构未受影响，实跑 `scripts/check-release-guards.test.mjs` 7/7 通过。

## 新增发现

### 无

- 对 rev3 的 3 个归属文件按 R2 清理要求复核：
  - `adlo/frontend/dev/logFlags.mjs`：`PERF_TELEMETRY_FLAG` 为模块私有常量且被 `:42` 使用，无外部消费方（仅与 Rust 私有同名常量无关）；`--perf-telemetry` 分支不消费后续取值、置 `ADL_PERF_TELEMETRY='1'`，与注释「不取值，等价于 `ADL_PERF_TELEMETRY=1`」一致；无死代码、冗余守卫或多余诊断日志。本文件与 rev2 逐字节相同。
  - `adlo/scripts/release.mjs`：除上轮 F1 删除外无其它改动；构建前 capability 赋值 + 阶段日志、stageLocal 单处开启说明均属实且无重复；删除后无遗留死代码/冗余分支/失效注释。
  - `adlo/scripts/check-release-guards.test.mjs`：无新增改动（与 rev2 逐字节相同）；AST 助手（`parseTs` / `isImmediatelyInvokedFunction` / `isInsideDeferredFunction` / `topLevelStartPerfSamplingCalls` / `windowGuardThenTexts`）均有调用方与合成正负对照（`:204-212`），无空转断言；仅存已记录的冗余下标判断（见「记录不修」）。

## 记录不修

- `adlo/scripts/check-release-guards.test.mjs:176-179`：`capabilityIndex >= 0` 在前一行 `assert.match(releaseMjs, capabilityMarker)` 已通过后逻辑上冗余，但保留使顺序断言自带清晰报错信息，无行为/事实偏差；沿用上轮结论，属可选精简。
- `adlo/scripts/release.mjs:388,421,472,594`：`prerelease` 参数在 `:393-397` 守卫后于运行期恒为 `false`，`validateNotes` 选项与 Gitee 请求体中的 `prerelease` 字段因此恒为 `false`；但参数仍被守卫实际使用（拒绝 `--prerelease`），且 `validateNotes` 的 `{ prerelease?: boolean }` 为既有接口形状，为免扩大改动面/影响笔记校验契约，属可选简化，维持不动。
- `adlo/frontend/dev/logFlags.mjs:17-18`：单次使用的命名常量 `PERF_TELEMETRY_FLAG` 避免散布字面量，属可接受的命名常量而非死代码；顶部注释引用的 `adl_logging::LogOverrides::from_cli_args`、`adl_logging::perf_telemetry::apply_cli_args` 均存在且语义相符。
- 删除性推演：删 `adlo/scripts/release.mjs:199` 的 `VITE_ADL_PERF_TELEMETRY_ALLOWED` 赋值 → `check-release-guards.test.mjs:168` 的 `assert.match` 变红（本轮实跑该文件 7/7 绿）；删 `appPerfMetrics.ts:394` 的 `installGlobalPerfApi();` 或恢复模块顶层 `startPerfSampling` → `:188-203` 断言变红；删 `logFlags.mjs:42-45` 分支 → `log-flags-core.test.ts` 用例变红（`tests-ack-r2-rev3.md` 已登记）。
- 文档类留 P5：进度文件事项 2 所列 `@adlo-release` 技能、ADR-0055、GLOSSARY、性能手册与旧 `perf-logs-*.jsonl` 清理说明，均留 P5，R1/R2 不审不修。
- 仓库规约判断项核对：3 个文件均非 UI/IPC/crate 分层/凭据/i18n 路径，不触发 `review-judgements.md` 中的禁止项；无新增兼容/迁移分支、无向后兼容重导出。

## 结论

- 需修复项：0（critical 0 / high 0 / medium 0 / low 0）
- critical/high/medium/low：0 / 0 / 0 / 0
