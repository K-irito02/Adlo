## 范围

- scope：plugin-backend
- phase：r2
- rev：2
- 只读审查 rev2 快照（plugin-backend 11 个 owner 文件）。未运行测试套件/门禁（不跑 `check:changed` / vitest / `cargo test`），未执行 `git diff/log/show`，未启动 dev server / 浏览器 / headless Chrome，未占用任何端口，未留下后台进程。测试有效性只用删除性推演判断（未实跑）。
- 变更面核对：`panel/index.html` 的 `include_str!` 内嵌由主代理重跑 sidecar 构建，本审查不跑构建。10 个 owner 文件中，本轮修复只落在 `adlo/packages/builtin-plugins/translate/panel/index.html` 与 `adlo/crates/server/tests/plugin.rs`；其余 9 个 owner 文件（`content.rs` / `registry.rs` / `handlers/app.rs` / `handlers/plugin.rs` / `router.rs` / `translate/content.js` / `translate/content.test.mjs` / `src-tauri/commands/app.rs` / `src-tauri/commands/plugin_content.rs`）经逐一核对仍是上一轮结论所依据的实现，未夹带新的清理类改动。
- 只审清理类问题（死代码 / 冗余守卫 / 应删或应降级的诊断日志），不重复正确性项，不标正当错误处理与系统边界校验。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 [low] `panel/index.html` 的 `.status` 规则零消费 —— **已关闭**。
  - 依据：`:284-290` 现只剩 `.hint`，原有的 `/* ---------- 文本 ---------- */` 段头与 `.status { margin: 0; color: var(--text-secondary); }` 整块均已删除（`grep '\.status'` 在本文件零命中，仅剩脚本里的 `call('translate.status', …)` 方法名，`:506`）。
  - 无残留：删除时未留下空段头——`:136` `/* ---------- 分组 ---------- */`、`:208` `/* ---------- 按钮… ---------- */`、`:284` `/* 提示文字… */` 三条分组注释与各自规则一一对应，中间无孤立的「文本」段。
  - 前提仍成立：全文件静态 `class="…"` 只有 `group` / `group__title` / `card` / `pair` / `pair__lang` / `pair__lang--target` / `pair__arrow` / `hint` / `row` / `row__label` / `row__size` / `primary` / `action-icon`（`:304-331`），脚本 `classList` / `className` 只写 `is-loading` / `action-icon--success` / `primary` / `secondary` / `spin`（`:451-483`），不存在运行时补 `status` 类的路径，删除后不会误伤。
  - 回归风险：`check-css-vars.mjs` 的 `SRC_DIR` 为 `frontend/src`，不扫描 `packages/`，删除该 token/规则不会被「未消费 token」门禁反查；`plugin-panel-*.test.ts` 断言的是宿主侧 `.adl-plugin-archive__status` / `.adl-plugin-list__status`（`files-panel-core.css`），与本面板 `.status` 无关。

- F2 [low] `panel/index.html` 的 `--space-6` 无读取点 —— **已关闭**。
  - 依据：`:25-28` 的刻度现为 `--space-1/2/3/5`，`--space-6: 24px;` 已删除；`grep 'space-6'` 在本文件零命中。
  - 其余刻度仍被消费，未连带误删：`--space-5` → `:100`（`body gap`）；`--space-3` → `:156-157`（`.card` gap/padding）、`:211`（button padding）；`--space-2` → `:140` / `:167` / `:191`；`--space-1` → `:211`。删除后没有「设计了刻度却没有消费者」的反向问题。
  - `--space-4` 从未定义也从未引用，本次删除未造成刻度空洞（现有 1/2/3/5 是既有真实消费集合）。

- F3 [low] `server/tests/plugin.rs` 用例名指向已删路由 —— **已关闭**。
  - 依据：`:285` 现为 `async fn grants_reject_unknown_capability()`，与断言体 `:296-305` 实际请求的 `"/plugin/grants"` 一致，标题承诺的入口与请求 URI 对齐。
  - 全仓无旧名残留：`grep 'consent_rejects_unknown_capability'` 零命中（只在快照 diff 的 `-` 侧出现）；`grep '/plugin/consent'`、`reconsent`、`reset_consent` 在全仓零命中，说明改名同时没有遗漏其它指向已删端点的用例/注释。
  - 同文件其它以 `consent` 命名的用例均描述真实存在的语义而非已删端点（`:223` `imported_plugin_can_be_enabled_without_a_consent_step` 断言 `enabled` 无需二次确认；`:935` `seed_registers_builtin_as_consented_and_enabled` 断言 `consented` 字段），不属本轮清理范围。

- 本轮修复未引入新的死代码或失效注释（见「新增发现」：无）。

## 新增发现

- 无。

### 复扫记录（逐项核对，未凑 finding）

1. **死代码（零消费 CSS / 常量 / 字段）**：`panel/index.html` 的其余 CSS 类（`.group` / `.group__title` / `.card` / `.row` / `.row__label` / `.row__size` / `.pair` / `.pair__lang` / `.pair__lang--target` / `.pair__arrow` / `button` / `.primary` / `.secondary` / `button:disabled` / `button.is-loading` / `.action-icon` / `.action-icon--success` / `.spin` / `@keyframes spin` / `.hint` / `[hidden]`）与 `:root` 变量（`--font-sans` / `--font-mono` / `--radius-sm` / `--radius-md` / `--space-1/2/3/5` 及亮暗两套 `--bg` / `--surface` / `--border` / `--text-*` / `--btn-*` / `--scroll-thumb*` / `--success`）全部有静态或脚本侧消费点（`:80-160`、`:451-483`、`:292`）。`COPY` 两套表 15 个键全部有读取方（`modelChecking:552`、`modelInstalled:493`、`modelNotInstalled:497`、`modelDownloading:495`、`modelUnknown:488`、`modelInstallFailed:517`、`downloadModel`/`removeModel:479`、`downloadFailed`/`downloadRetryLater`/`removeFailed:544-545`，其余 6 个经 `data-i18n` 循环 `:392-397` 消费）。
2. **诊断日志**：`content.js:307-329` 的 `trace()`（`[DBG-TR]` 前缀 + `console.log` + `chrome.webview.postMessage` 转发）本轮未改动；它是该内置插件唯一的页面侧排障通道（页面 console 只在 DevTools 可见，转发后日志文件可查），有 `dl-log` 消费方（`crates/browser/src/webview2_postmessage.rs:76-87`），不属「应删或应降级的诊断日志」。`plugin_content.rs` 的 `debug!`（`:193`、`:202`、`:226`）均在 skip/未就绪路径上，是低频分支的可观测性，非噪声。
3. **冗余守卫**：`registry.rs` 的 `set_status` 同意门 + 副本存在门、`validate_grants` 声明校验、`restore_builtin` 的源目录 id 比对、`install_from_dir_inner` 的 `allow_same_version` 与指纹早退均为有效功能分支，非「根因修复后多余防御」。`handlers/app.rs` 的 `sync_host_env` 空补丁早退（`:288-290`）是「两个字段都可空」的正当边界处理。
4. **测试文件**：`server/tests/plugin.rs` 的辅助函数（`write_plugin_dir` / `write_plugin_dir_with` / `write_content_plugin_dir` / `install_ready` / `install_ready_with` / `storage_set` / `storage_get` / `send_raw` / `write_plugin_asset` / `seed_builtins`）与常量（`STORAGE_CAPS` / `TINY_CAPS`）全部有调用方；无未使用导入（`use adl_server::engine::init_server_state` / `app_router` / `axum::body::Body` / `Method, Request, StatusCode` / `Value, json` / `tower::ServiceExt` 均被 `state()` / `send` / `send_raw` 等使用）。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0

## 记录不修

- `handlers/app.rs` 的请求体解析 + 错误包（`update_preferences:120-131`、`apply_log_settings:217-228`、`sync_host_env:276-287`）三段形状相同：三者语义分支不同（落盘+回滚 / 仅运行时 / 只改 `state.config`），抽公共 helper 会牵动两个未改动 handler，收益低，按「保持周边风格」保留（上一轮同结论，本轮无变化）。
- `plugin_content.rs` 的 `host_env_from_payload:441-443` 与 `config_from_payload:479-481` 各有一份 2 行 `ok` 判定，重复量极小且后续取值路径不同（`/data/config` vs `/data`），不抽。
- `registry.rs:454-460` 的 `register_builtin(manifest, id, …)` 中 `id` 可由 `manifest.id` 派生，属 base 既有形状；删除需同步改 3 处调用点与函数内 9 处引用，收益仅在可读性。
- `content.rs:64` `is_injected()` / `:69` `skip_reason()` 在生产代码零调用（仅本 crate 测试使用），但 `adl-plugin` 明确要能脱离主仓独立复用（`check-plugin-kernel-standalone.mjs` 以第三方宿主视角编译），无法证明外部无消费方，按 §5.6 保留。
- `panel/index.html:252` `button.is-loading > #model-action-text` 用 id 选择器收窄作用域：面板是单按钮文档，写成 `> span` 也等价，但 id 选择器更精确且不引入新类，属实现风格，不报。
