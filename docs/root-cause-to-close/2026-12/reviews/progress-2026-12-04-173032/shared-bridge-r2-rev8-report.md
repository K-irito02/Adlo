## 范围

- scope：shared-bridge
- phase：r2
- rev：8（定向复核 rev6 唯一的 R2 finding 的「不修」裁定 + 顺带核对本域新增回归）
- 快照：`.review-diffs/manifest-rev8.md` + `*-rev8.diff`（全量快照，未看增量）
- 审查文件（本 scope 归属）：
  - `adlo/frontend/src/shared/ipc/plugin.ts`
  - `adlo/frontend/src/shared/ipc/__tests__/plugin-parity.test.ts`
  - `adlo/frontend/src/httpBridge.ts`（plugin 域，`:1331-1375`）
  - `adlo/frontend/src/tauri-bridge/index.ts`（plugin 域，`:60-77`）
  - `adlo/frontend/src/mock/mock-plugin.ts`
  - `adlo/frontend/src/preview-bridge/index.ts`（plugin 域，`:279-284`）
- 只读核对上下文：`adlo/crates/plugin/src/registry.rs:34-73,145-169`（`installed_at` 列与 `InstalledPlugin`）、
  `adlo/crates/server/src/handlers/plugin.rs:20-77`（`PluginSummary` DTO 与 `summarize`）、
  `adlo/src-tauri/src/commands/plugin_content.rs:29-46,221-261`（`InjectionReport` 构造）、
  `adlo/frontend/src/shared/ipc/plugin-bus.ts:225-235`（`browser.inject` 投影）、
  `adlo/frontend/src/app/features/plugins/{PluginsPanel,PluginSandbox}.tsx`（读取点）、
  `docs/plugin-spec/SPEC.md:166-169`（总线结果契约）。
- 未运行测试套件（简报 §1）；测试有效性用删除性推演。未启动 dev server / 浏览器，无端口占用、无后台进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

上一轮（rev6）本 scope 唯一 finding：**F1 low「`PluginSummary.installedAt` 与 `InjectionReport.tabId` 零前端读取点」**。主代理判「不修」，本轮独立裁定如下。

- **裁定：同意「不修」，该 finding 关闭（有据保留）。** 核心理由来自简报 §7 与派发规则——两个字段**均非本轮引入**，且属「服务端权威结构 + 前端暂未展示」：

  1. **非本轮引入（已核实）**：`plugin.ts` 在 rev1 与 rev8 的快照 diff 完全一致，都只 `@@ -210,4 +210,17 @@` 新增 `PluginBridge.localSpecDoc`；`installedAt`（`:40`）与 `InjectionReport.tabId`（`:51`）不在任何本轮 hunk 内，属 base 提交 `5a7070a` 既有字段。按简报 §7「若不是本轮引入、且属服务端权威结构，可以『有据保留』」成立。

  2. **`installedAt` 是登记表持久化事实（已核实）**：
     - `crates/plugin/src/registry.rs:46` 确有 `installed_at TEXT NOT NULL` 列，`:58-70` 的 `EXPECTED_COLUMNS`/`:72-73` 的 `COLUMNS` 含该列，`:168` 的 `InstalledPlugin.installed_at` 是登记表一行的语义字段；
     - `crates/plugin/src/registry/rows.rs:29,45,84` 从 DB 读出并装配，`crates/server/src/handlers/plugin.rs:36,74` 序列化进 `PluginSummary`。
     ——是登记表本身的列，不是为界面派生的一次性字段。保留它 = 保留服务端权威结构的前端镜像。

  3. **`InjectionReport.tabId` 是服务端自描述字段（已核实）**：
     - `src-tauri/src/commands/plugin_content.rs:33` 定义 `pub tab_id: String`，`:261` `Ok(InjectionReport { tab_id, url, dispatched, skipped })` 如实回填实际标签页；
     - 前端 `plugin-bus.ts:230-234` 投影只取 `dispatched/skipped/url`，`tabId` 无读取点——但同响应里 `url` 也服务于「报告属于哪个页面」的定位语义，删掉 `tabId` 会让 Rust 侧无法自证报告归属。
     ——是「服务端权威结构 + 前端暂未展示」，不是本轮新增死代码。

  结论：**「不修」成立**。按简报 §7，理由已写入进度文件（`progress-2026-12-04-173032.md:186-188`）并由主代理转写，本轮结束该 finding。

- **需要主代理知晓的两处「理由事实修正」（不改变裁定，也不计为需修复项）**：
  - 主代理称 `PluginSummary` 与 Rust 结构**逐字段对齐**，依据是「`plugin-parity.test.ts` 的键集契约」。核实：该测试的 `sortedKeys` 只锁定**桥接方法集**（`Object.keys(bridge)`，`:14,25-26`），并无 `PluginSummary` 字段键集断言；带字段键集契约的是 `harness-version-parity.test.ts:11-24`（`DshVersionStatus`，另一个域）。因此「删 `installedAt` 会破键集契约」这一条**不成立**——删前端 TS 字段无需改 DB schema 或 Rust DTO（多余 JSON 字段被 TS 忽略）。不过「保留」的最终裁定仍成立，靠的是第 2 条（服务端持久化事实），不依赖这条被修正的依据。
  - `installedAt` 当前**无任何日志/诊断消费**，严格按简报 §5 第 10 条它仍属「零读取字段」；本裁定放行它是因为「服务端权威结构 + 非本轮引入」这一 §7 例外，而非它已满足第 10 条的「排障字段须被消费」。若将来要展示安装时间/排序，应直接消费该字段，届时自然补齐读取点。

## 新增发现

本 scope 本轮**无新增回归**：`plugin.ts` / `plugin-parity.test.ts` / `httpBridge.ts` / `tauri-bridge/index.ts` / `mock/mock-plugin.ts` / `preview-bridge/index.ts` 的 rev8 diff 与 rev1 基线一致，仍只是 `localSpecDoc` 四端接线，四端齐全且行为一致（tauri → `plugin_local_spec_doc`；http/mock → `NOT_SUPPORTED`；preview → 显式委托 http）。逐条复核未发现新问题：
- 四端方法集一致（`plugin-parity.test.ts:21-27` 的 `sortedKeys` 断言仍覆盖，删 `localSpecDoc` 会变红）。
- `http`/`mock` 的 `NOT_SUPPORTED` 文案各承载不同诊断，非逐字重复。
- `tauri` 的 `invokeIpc<string>('plugin_local_spec_doc')` 与 Rust `plugin_docs.rs:59-65` 签名一致（返回绝对路径字符串）。

- **附带发现（跨 scope，不计入本 scope 需修复项，请主代理转 plugin-panel / rust 侧裁定）**：`PluginSummary.installDir`（`shared/ipc/plugin.ts:34-39`，本 scope 文件）**有前端读取点但无服务端生产方**。
  - 读取点：`PluginsPanel.tsx:444` `revealInFileManager(moreTarget.installDir)`（「打开选中插件目录」）。
  - 生产方：`crates/server/src/handlers/plugin.rs:24-37` 的 `PluginSummary` DTO **没有** `install_dir` 字段，`summarize()`（`:61-76`）也不装配它；全 `crates/server` 无 `install_dir` 引用，`crates/server/tests/plugin.rs` 亦无断言。
  - 后果推演：Tauri 桌面（`tauri-bridge` 的 `plugin.list` 走 `...http.plugin` → `/plugin/list`）拿到的 `installDir` 为 `undefined`；`:444` 调 `revealInFileManager(undefined)` → `tauri-workspace.ts:22` invoke `{ path: undefined }` → Rust `path: String` 反序列化失败 → 静默失败（`void` 掉，无提示）。浏览器模式该类方法本就是 `NOT_SUPPORTED`（`httpBridge.ts:1005-1006`）。
  - 说明：该字段及其读取点均**非本轮 diff 引入**（`PluginsPanel.tsx:444` 在本轮 diff 中为上下文行），生产方文件不在本 scope 归属，故按简报 §1「其他 scope 只读上下文、不产出 finding」不写进主表，只在此登记给 owner scope。它不是简报 §7 所列的「死代码/无效守卫/失效注释」，而是**声明的契约字段缺生产方**，建议按 plugin-panel 或 rust 侧缺陷处理。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
