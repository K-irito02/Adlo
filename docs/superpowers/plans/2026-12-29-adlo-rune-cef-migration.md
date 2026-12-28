# Adlo Rune + CEF 迁移与 CEF 环境基础依赖 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 在 Adlo 当前工作树内按依赖顺序落地 Rune 壳 + CEF 158.1.0 OSR 浏览器迁移（立即移除桌面 WebView2 浏览器路径与旧数据）与 CEF 环境基础依赖（首启运行准备 + 设置只读行 + 后端 provider）。

**Architecture:** 保留 `adl-server`/Rust 业务后端；Rune 以共享源码同时编桌面与 Web（wasm32），桌面浏览器使用从 OpenCode MIT 源码裁剪移植的 CEF OSR sidecar（Adlo 自建发布索引/签名/校验）。CEF 作为 descriptor-manifest 驱动的环境基础依赖，在首启顺序 `node → git → bash → cef → dsh → opencode` 中宿主托管安装；设置行只读展示 + 刷新/诊断/runbook。

**Tech Stack:** Rust（Tauri 现有过渡壳 + `adl-server`/`adl-env`/`adl-hosted`/axum + 新增 Rune 桌面/Web + CEF OSR sidecar）、React/TypeScript/Zustand/Vitest（过渡期交互面，Slice 1–2 仍生效）、Rune `dev` rev、CEF `158.1.0`（`158.0.7`, engine rev 77）、MIT 许可移植（保留声明）。

**Spec:** `docs/superpowers/specs/2026-12-29-adlo-rune-cef-migration-design.md`

## Global Constraints

- 分支固定 `slot-1`（用户已批准复用）；不新建/切换分支；不 `push`。
- 版本基线：CEF `158.1.0`（`158.0.7`），`ENGINE_REVISION = 77`；参考 `anomalyco/opencode` `dev@71b3473c`，`anomalyco/rune` `dev@5696bba4`（后续升级需记录新 rev）。
- 平台：Windows x64 先做；其它平台结构预留并明确 `unsupported` 状态。
- 首启顺序：`node → git → bash → cef → dsh → opencode`；CEF 始终宿主托管，4 次尝试（退避 1s/3s/8s），失败跳过不阻塞；环境组续接横幅可重试。
- 设置 CEF 行：**只读**（状态/版本/路径、刷新、复制诊断、runbook）；无来源下拉/自定义路径/安装/卸载/重装；缺失时安装只在首启向导与续接横幅。
- WebView2：**第一批移除桌面浏览器 WebView2 路径与该浏览器旧数据**（不迁移旧标签/书签/历史/下载/Profile/Cookies）；保留 Tauri 过渡壳自身运行所需的 WebView2 环境依赖，直到 Rune 壳替换 Tauri（Slice 4/6）；Web 端浏览器保留 iframe/受限降级。
- 复用 OpenCode/Rune MIT 源码必须保留版权与许可声明并登记 notices；`anomalyco/cef-builds` 许可/编解码责任写入实现记录。
- 测试：新用例先红后绿（RED 原因真实断言失败）；每个回归用例做删除性推演（`review:red-proof`）；定向测试用 `test:one` / `cargo test -p <crate>`；门禁 `check:fast` → `lint:changed:fix` → 最终 `check:changed`。
- 所有文案走 i18n（`zh-CN`/`en-US`），新增/修改 key 需通过 key 测试；规则遵循 `AGENTS.md`、`.agents/rules/`。

## Review Focus

- CEF 安装归档被截断/哈希不匹配/磁盘不足/中断时，旧版本与 `selected.txt` 不被破坏、暂存被清理、`task.error` 可被前端轮询消费（不 panic、不静默成功）。
- 首启向导中 CEF 失败后继续 `dsh`/`opencode`，续接横幅能重跑失败项；已安装但仅系统/缺文件时必须重装宿主托管。
- 设置只读 CEF 行在浏览器模式、断网、缺失态、安装进行中都不暴露安装/卸载/路径控件，同时刷新/复制诊断/runbook 仍可用。
- `/env/recheck() with ['cef']` 只刷新 CEF 不触发其它块探测，且旧缓存畸形（无 `cef` 字段）被判为版本错配而非崩溃。
- 移除 WebView2 浏览器代码后全仓无残留引用/死代码/旧命令注册，Web 端 iframe 路径不受影响；旧 profile/UDF 清理不会误删非 Adlo 数据。

---

## Slice 0：决策落盘（已完成）

- [x] 规格 `docs/superpowers/specs/2026-12-29-adlo-rune-cef-migration-design.md`
- [x] ADR 0071 / 0072 / 0073 + `docs/adr/README.md` 索引
- [x] 进度文件 `docs/root-cause-to-close/2026-12/progress-2026-12-29-023639.md`
- [x] `GLOSSARY.md` 增加「浏览器引擎」「Rune 壳」

## Slice 1：立即移除桌面 WebView2 浏览器路径与旧浏览器数据

> 保留 Tauri 过渡壳自身的 WebView2 运行时（`webview2` 环境依赖、主窗口 WebView2）直到 Slice 4/6；本切片只移除**浏览器功能**的窗口式 WebView2 池/子 WebView/桥/命令/数据与桌面浏览器入口。

**Files（实施前先做清单核对，以下为起点）:**
- 后端：`adlo/crates/adl-browser/**`（若存在，整个 crate 移除或清空浏览器 WebView 管理）、`adlo/src-tauri/src/commands/browser*.rs`、`capabilities/*.json` 中浏览器命令白名单、`adlo/crates/kernel/src/storage/**` 中 browser profile/UDF 路径与清理。
- 前端：`adlo/frontend/src/app/features/browser/**` 中 WebView 池桥接、`shared/ipc/browser*.ts`、`tauri-bridge`、`preview-bridge`、`mock-bridge`、`stores/slices/browser*.ts` 中桌面 WebView 命令、`overlayManager`/隐藏避让逻辑、相关测试与 i18n。
- 数据：旧 WebView2 Profile/UDF 目录（Windows `%APPDATA%/com.adlo.app/**webview**` 与数据根 `webview/` 命名；实现时以代码路径清单为准），提供明确清单与只删 Adlo 自身数据的守卫。
- 文档：`docs/architecture/current/builtin-browser.md` 标记/改写桌面路径。

**Interfaces:**
- 保留：Web 端 iframe/受限浏览器路径、书签/历史/下载存储模型（后续 CEF 对等要复用数据形状，但旧数据不迁移）；移除桌面 WebView2 browser bridge 方法（`BrowserBridge` 桌面实现）与对应 IPC 命令。
- 产出：`crates/browser`（若需保留非 WebView 的共享策略）或等价纯策略模块；`browser` 领域后端路由只保留与渲染无关的数据 API（站点元数据/书签/历史/下载记录），删除 WebView 句柄/导航/脚本注入/CDP 主题等窗口式 API。

- [ ] **Step 1: 盘点残留面** — 用 `codegraph_explore`/`grep` 列全 browser WebView2 依赖点（Rust 命令、capability、前端 bridge、store、overlay 避让、测试、i18n、文档），写入进度文件「Slice 1 清单」。
- [ ] **Step 2: 写失败测试** — 例如 `adlo/crates/server/src/handlers/browser.rs`（或现有测试）断言桌面 WebView 管理接口不再存在/返回 410/未注册；前端 `overlayManager` 不再依赖 `useWebViewVisibility`（若存在则删除对应测试并新增不引用测试）。先看 RED。
- [ ] **Step 3: 删除/摘除桌面 WebView2 浏览器实现** — 移除 crate/命令/capability/前端桥接与 UI 入口（浏览器标签在 Rune+CEF 对等前显示不可用占位或隐藏，按现有产品入口最小降级）；清理旧 profile/UDF 目录的安全路径函数与测试（不触碰非 Adlo 路径）。
- [ ] **Step 4: 全仓残留检查** — `grep` 确认无 `add_child`/`WebViewBuilder`/`adl-browser-view-` 等浏览器 WebView 创建残留；`pnpm --dir adlo/frontend run typecheck` 与受影响测试通过；`cargo clippy -p adl-server -p adl-browser --all-targets`（按实际 crate）通过。
- [ ] **Step 5: 提交** — `refactor(browser): remove desktop WebView2 browser path and legacy data`（使用 `git commit -F <file>` 若有 CJK）。

## Slice 2：CEF 环境基础依赖

### Task 2.1：描述符 manifest 与基线

**Files:**
- Modify: `adlo/frontend/src/shared/env-deps.json`
- Modify: `adlo/src-tauri/resources/env-baseline.json`
- Modify: `adlo/crates/adl-env/src/baseline.rs`（新增 `CefBaseline` 并校验）
- Modify: `adlo/crates/adl-env/src/config.rs`（`EnvSourcesConfig.cef: DepSource` 与 `slot_mut`）
- Test: `adlo/crates/adl-env/src/baseline.rs` tests、`deps.rs` tests、`config.rs` tests；前端 `adlo/frontend/src/shared/__tests__/envDeps.test.ts`（或现有 `envDeps` 测试）

**Interfaces:**
- `env-deps.json` 新增对象：`key/uiKey = "cef"`、`wireShape = "dependency"`、`block = "runtime"`、`labelKey = "environmentDepCef"`、`descKey = "environmentDepCefDesc"`、`hintKey = "environmentDepCefHint"`、`missingStatusKey = "environmentStatusNeedInstall"`、`officialUrl` 成对 `officialLinkKey`、`sourceModes = ["host"]`、`installable = true`、`versionless = false`、`baselineField = "cef.version"`、`hosted = { name: "env-hosted/cef", marker: "Adlo Browser Engine/adlo-browser-engine.exe" }`、`runbook = "env-cef"`、`detectable = true`、`recheckable = true`。
- `pub struct CefBaseline { pub version: String, pub engine_revision: u32, pub source: String, pub trust: String, #[serde(default)] pub sha256: Option<String> }`（字段名与 JSON 对齐；`version` 形如 `"158.0.7"`；完整版本 helper `pub fn full_version(&self) -> String` 产出 `"158.0.7.77"`；校验 `sha256` 存在时必须是 64 位 hex，校验 `engine_revision>0`）。
- `EnvBaseline { node, git, webview2, cef }`；旧测试 fixture 必须补 `cef` 段或反序列化失败要显式报错（按 ADR 不静默）。

- [ ] **Step 1: 写失败测试**
  - Rust `baseline::load_from_parses_baseline` 断言 `base.cef.version == "158.0.7"`、`full_version() == "158.0.7.77"`；非法 `sha256` 返回 `Config` 错误。
  - `adl-env` descriptor 测试断言 `deps::require("cef")` 存在、`installable`、`supports_host`、`recheckable`、`!supports_custom_path()`。
  - 前端 `envDeps.test` 断言 `ENV_DEPENDENCY_KEYS` 含 `cef` 且 `envDepKeysInBlock('runtime')` 顺序为 `['node','git','bash','cef']`。
  - RED：当前 manifest/结构缺 `cef` 导致断言失败。
- [ ] **Step 2: 修改 manifest 与 baseline/config 结构**（包含 i18n key 占位由 Task 2.4 补全前先让测试聚焦结构；若 key 测试要求先补可一并加）。
- [ ] **Step 3: 运行** — `cargo test -p adl-env` 与 `pnpm --dir adlo/frontend run test:one -- src/shared`（按仓库实际测试路径）GREEN。

### Task 2.2：CEF provider（检测/安装/信任/校验）

**Files:**
- Create: `adlo/crates/adl-env/src/providers/cef.rs`
- Modify: `adlo/crates/adl-env/src/providers.rs`（`pub mod cef;`）
- Test: `adlo/crates/adl-env/src/providers/cef.rs`（或 crate tests 同目录）

**Interfaces:**
- `pub const HOSTED_NAME: &str = "env-hosted/cef";`、`pub const MARKER_REL: &str = "Adlo Browser Engine/adlo-browser-engine.exe";`（与 manifest 的 hosted 字段逐字一致；测试断言两者一致）。
- `pub struct Detection { pub available: bool, pub version: Option<String>, pub path: Option<String> }`
- `pub fn detect(root: &Path) -> Detection`：检查 `HostedVersions` 选中版本目录 marker 与必要文件（`adlo-browser-engine.exe`、`libcef.dll`、`chrome_elf.dll` 等实现时按引擎包清单钉死），返回 version。
- `pub fn meets_baseline(installed: Option<&str>, baseline: &CefBaseline) -> bool`：完整版本比较（三段 + revision 必须等于/不低于基线，且 revision 必须匹配 `engine_revision`）。
- `pub async fn install(root: &Path, baseline: &CefBaseline, download: &DownloadSourceConfig, task: &ProgressTask) -> Result<Installed, AppError>`：读取索引（`file:`/http(s)）、校验版本/大小/SHA-256（+ trust 规则解析，最小实现支持 `sha256:` 与 `publisher:`/`local` 的拒绝/接受语义）、下载到 `<root>/env-hosted/cef/.tmp-*`、解包（zip 或 tar.zst 按发布格式，先实现首期发布格式并写清）、原子换入 `<root>/env-hosted/cef/<full_version>/`、写 `selected.txt`/`trust` marker；失败清理暂存并保留既有 selected。
- `pub fn uninstall(root: &Path, version: Option<&str>) -> Result<UninstallOutcome, AppError>`（回落剩余最高版本，复用 `adl-hosted`）。
- 测试使用本地 `file:` 索引 + 小 fixture 归档（不下载真实 130MB 包）：成功安装、SHA 不匹配失败且旧版保留、索引缺 windows-x64 报错、信任规则拒绝不落盘、幂等检测/离线下 `detect()`。

- [ ] **Step 1: 先写失败测试**（至少：`detect_missing_is_unavailable`、`install_rejects_sha_mismatch_and_keeps_selected`、`install_from_local_fixture_index_selects_version`、`manifest_hosted_matches_provider_marker`）。运行 `cargo test -p adl-env cef` 确认 RED。
- [ ] **Step 2: 实现 cef provider**（复用 `staging`/`download_to_sink`/`adl_hosted` 能力；不要复制粘贴未使用逻辑）。
- [ ] **Step 3: 运行测试 GREEN**。

### Task 2.3：server `/env/*` 接线（status/install/uninstall/select-source/set-custom-path/recheck）

**Files:**
- Modify: `adlo/crates/server/src/handlers/env.rs`
- Modify: `adlo/crates/server/src/handlers/env_status.rs`
- Modify: `adlo/frontend/src/shared/ipc/env.ts`（`EnvStatus` 增 `cef: EnvDependencyState`）
- Test: `adlo/crates/server/src/handlers/env.rs` tests + `env_status.rs` tests

**Interfaces:**
- `EnvStatus` Rust + TS 增 `cef: adl_env::DependencyState` / `cef: EnvDependencyState`；`StatusSections`/`DetectedStates`/`collect_states`/`probe_deps` 增 `"cef" => cef_state(&root, &baseline)`。
- `cef_state(root, baseline) -> DependencyState`：mode 取 `sources.cef.mode`（load 时因仅 `host` 支持，非 host 被 normalize 到默认；默认 = `Host` 或 `Auto` 解析 host）；`effective=host` 当 detect available，否则 none；`origin=Bundled`；`baseline_version = baseline.cef.full_version()`；`installed_version` 完整版本；`meets_baseline = cef::meets_baseline(...)`；`path` 为 marker exe 路径。
- `install_inner` 增 `"cef"` 分支：`try_begin_env_task(state, "env-cef-install", "cef <full_version>")` + `spawn_cef_install`（tokio spawn + `env_install_lock` + `RunGuard`，与 node/git 相同）。
- `validate_uninstall("cef")` 返回 `Ok("cef")`；`uninstall_inner` 增 `"cef"` 分支调用 provider；`select_source_inner` 对 `cef` 仅接受 `host`（其余 `InvalidInput("no-system-source")` 或 `validate_hosted_source` 扩展）；`set_custom_path_inner` 对 `cef` 返回 `custom path is not supported for cef`（由 descriptor 自动拒绝）；`parse_recheck_deps` 因 `recheckable=true` 自动允许。

- [ ] **Step 1: 先写失败测试**（`env_status` fixture 增 `cef`；`parse_dep("cef") == Ok("cef")`；`parse_recheck_deps({"deps":["cef"]})` 成功；`install_inner` 对 cef 的非法/正常编排可用 fake download/本地 fixture；`select-source` cef 非 host 4xx；`EnvStatus` JSON 含 `cef`）。先 RED。
- [ ] **Step 2: 实现接线并修正旧数字注释**。
- [ ] **Step 3: 运行** `cargo test -p adl-server env`（实际包名按仓库）与 `cargo clippy -p adl-server -p adl-env --all-targets` GREEN。

### Task 2.4：首启运行准备向导（CEF 项）

**Files:**
- Modify: `adlo/frontend/src/app/features/environment/FirstRunProvisioningWizard.tsx`
- Modify: `adlo/frontend/src/app/features/environment/FirstRunProvisioningWizard.test.tsx`
- Modify: `adlo/frontend/src/app/i18n/zh-CN/environment.ts`、`adlo/frontend/src/app/i18n/en-US/environment.ts`

**Interfaces:**
- `type ItemId = 'node' | 'git' | 'bash' | 'cef' | 'dsh' | 'opencode'`；`ITEM_IDS` 顺序固定为上述。
- `waitEnvTask(dep: 'node' | 'git' | 'cef', ...)`、`markEnvDone(id: 'node' | 'git' | 'cef')`、`installEnvItem(id: 'node' | 'git' | 'cef')`；`labelFor` 增 `cef: t.environmentDepCef`。
- `runProvisioning` 首检：`env.data.cef.effective === 'host' && env.data.cef.meetsBaseline` → done + hosted note；`stillPending` 分支把 `cef` 走 `installEnvItem`；`finish()` 来源钉定列表 `['node','git','bash','cef']`。
- 新增测试：顺序含 cef 且位于 bash 与 dsh 之间；已安装宿主 CEF 直接 done；缺失时调用 `env.install('cef')` 轮询 `env-cef-install` 至 done；CEF 4 次失败后转为 error 但继续 dsh/opencode 且最终 `failed` 包含 cef；`previewOnly`/所有 done 态含 6 项；不调用 `selectSource('cef','system')`。

- [ ] **Step 1: 先写失败测试**（按上面断言；RED 因 ITEM_IDS 无 cef/未调用 install）。
- [ ] **Step 2: 实现向导扩展**（复用现有 4 次尝试/退避/进度/跳过逻辑，不复制第二套循环）。
- [ ] **Step 3: 运行** `pnpm --dir adlo/frontend run test:one -- src/app/features/environment/FirstRunProvisioningWizard.test.tsx` GREEN。

### Task 2.5：设置只读 CEF 行 + i18n + runbook + 诊断

**Files:**
- Modify: `adlo/frontend/src/app/features/environment/EnvDepRow.tsx`
- Modify: `adlo/frontend/src/app/features/environment/EnvironmentSettings.tsx`
- Modify: `adlo/frontend/src/app/features/environment/runbooks/index.ts`、新增 `runbooks/env-cef.md`、`docs/runbooks/README.md`
- Modify: `adlo/frontend/src/app/i18n/zh-CN/environment.ts`、`en-US/environment.ts`（以及 `environmentDepWebview2*` 文案若需不动）
- Modify/Test: `EnvironmentSettings.test.tsx`、`descriptorConsumers.test.tsx`、`diagnostic.test.ts`、`runbooks.test.ts`、`envStatusCache.test.ts`、`frontend/src/app/components/settings/settingsSearchAnchors.test.tsx`（若 anchor 受影响）

**Interfaces:**
- 只读判定：新增 descriptor 能力或行组件派生（建议由 manifest `sourceModes = ["host"]` 且无 custom 推导现有 `operable` 为真，需区分“只读行” `showControlColumn`/actions）：对 `cef` 隐藏来源下拉/路径输入/安装/卸载/重装按钮；保留行刷新按钮（`recheck(['cef'])`）、复制诊断、runbook 链接、官方外链、状态/版本/路径展示。
- `EnvDepRow` 需确保 `isEnvDepReady`、`taskFor`、`missingStatusKey`、`descKey` 使用 descriptor；只读行文案含缺失安装指引（去首启/环境组重新运行向导）。
- `runbooks/index.ts`：`RunbookKey` 增 `'env-cef'`，`RUNBOOKS['env-cef'] = envCef`；`runbooks.test.ts` 校验 5 段结构与 runbook key 全覆盖；`docs/runbooks/README.md` 登记。
- i18n 新 key：`environmentDepCef`、`environmentDepCefDesc`、`environmentDepCefHint`、`environmentCefOfficialSite`（或复用 `environmentOfficialSite` 如需）及只读/缺失文案；中英文同步；既有依赖计数文案/测试断言更新（如 `environmentReinstallConfirm` 含“五项”等需全量扫）。

- [ ] **Step 1: 先写失败测试**（`EnvironmentSettings.test.tsx`：渲染 6 依赖行、CEF 行存在且为只读——无 combobox/安装/卸载/路径输入，有刷新/复制诊断/runbook；`diagnostic.test.ts`：诊断单包含 `cef` 段；`runbooks.test.ts`：`env-cef` 五段齐全；`descriptorConsumers.test.tsx`：每个 descriptor 的可操作/只读渲染契约）。先 RED。
- [ ] **Step 2: 实现只读行/runbook/i18n/诊断**。
- [ ] **Step 3: 运行**定向测试 GREEN，并跑 `pnpm --dir adlo/frontend run check:slice -- --base HEAD --skip-tests` + 定向 `test:one`（按 AGENTS 收口约定）。

### Task 2.6：Slice 2 验证与提交

- [ ] 跑 `pnpm --dir adlo run check:fast`、`pnpm --dir adlo/frontend run lint:changed:fix`；受影响 Rust crate `cargo test -p adl-env -p adl-server`（实际包名）、`cargo clippy`。
- [ ] 删除性推演：对新增回归用例跑 `pnpm --dir adlo run review:red-proof -- --test <test-file> --revert <source-file>` 并记录输出（首启/只读行/provider 各至少一条）；进度文件记录「回退后：<用例名> 变红」。
- [ ] 证据写入进度文件（命令 + 输出汇总行 + 时间）；提交 `feat(env): add CEF as base environment dependency`。

## Slice 3：Adlo Browser Engine 发布链与源码移植（同批后续）

**Files（起点）:**
- Create: `adlo/browser-engine/**`（移植 `references/opencode/packages/desktop/apps/browser-engine`，MIT 声明保留，改名 `adlo-browser-engine`、数据路径/品牌/协议身份改为 Adlo）
- Create: `adlo/crates/browser-pane/**`（移植 `references/opencode/packages/desktop/crates/browser-pane`，MIT 声明保留）
- Create: `adlo/scripts/package-browser-engine.ps1`、索引模板/校验脚本与发布文档
- Test: 各 crate 单测（协议序列化、索引解析、trust 规则、解包/校验、版本接受逻辑）+ 本地 fixture 索引

**Interfaces:**
- 引擎版本 `Version { cef: [u32; 3], revision: u32 }` 与 `ENGINE_REVISION = 77`、`Version::parse`/`accepted`；发布索引 split 包字段 `windows-x64-cef` / `windows-x64-wrapper`（与 OpenCode `source.rs` 对齐）；`SOURCE`/`TRUST` 构建期注入，默认 Adlo 发布源；引擎安装布局与 `adl-env::providers::cef` 的 `env-hosted/cef/<full_version>/Adlo Browser Engine/...` 共用同一路径与 marker（单一真源模块）。
- 移植时移除 Rune 专属/OpenCode 专属品牌与桌面壳耦合，保留帧传输（Windows D3D11）、协议、输入/IME、ContextPool/Profile、权限/提示门、下载、CDP 账本与 InputGuard/PromptGate。

- [ ] 先移植 `browser-policy` + 引擎协议/版本/trust/索引解析层并写失败测试（不依赖真实 CEF 编译即测协议与校验）。
- [ ] 再接入 `cef` crate 与 CEF 158.1.0 归档构建脚本（本地/CI 按 `anomalyco/cef-builds` 钉版下载校验）并产出 Windows x64 归档 + 索引 fixture；登记 THIRD_PARTY_NOTICES 与许可说明。
- [ ] 引擎二进制冒烟：启动 sidecar、握手、打开本地页面、D3D11 共享纹理帧回传（可先用引擎自带/独立 CLI 冒烟，Rune 集成在 Slice 5）。

## Slice 4：Rune 壳骨架（桌面 + Web 同期）

**Files（起点）:**
- Create: `adlo/rune-app/**`（或仓库约定的 Rune workspace 成员；`Cargo.toml` 钉 `rune = { git = "https://github.com/anomalyco/rune", rev = "<pinned dev rev>" }`）
- Create: 壳层布局/主题/窗口/首启/设置/终端等模块与无头测试（`--snap`/`--tree`/`--script`）
- Modify: `adlo/AGENTS.md`/`CONTEXT.md`（新目标入口与边界）、根构建/启动脚本（dev 启动 Rune 壳 + adl-server）

**Interfaces:**
- 通过 HTTP/WS 或同进程服务调用 `adl-server`（复用现有 HTTP bridge 契约）；首启/环境状态可读 `/env/status`；Web 目标 `wasm32` 可编译（`cargo check --target wasm32-unknown-unknown` 或 Rune 官方 web 检查命令）。
- 桌面/Web 共用视图源码，环境差异封装在平台/桥接模块内。

- [ ] 建 Rune 壳骨架：空窗 + 主题 + 单窗口启动 + 接 `adl-server` 健康检查；无头 `--tree`/`--snap` 验证。
- [ ] 迁关键切片：首启向导（含 CEF 项）、设置「环境 → 基础依赖」、终端（中文 IME/选区/快捷键/深浅主题/无障碍）、文件/变更面板骨架；逐项以无头与真机验收（按规格 §5.3/§7）。
- [ ] Web 端同源码编译与浏览器冒烟（首期浏览器 iframe/受限降级）。
- [ ] 全量功能对等后切换默认入口并移除 Tauri 过渡壳（含此时才可移除主 WebView2 环境依赖；见 Slice 6）。

## Slice 5：CEF OSR 浏览器集成与功能对等（Rune pane）

- [ ] Rune browser-pane 元素接 CEF sidecar：帧作为共享纹理合成进 Rune 场景；输入（指针/键盘/滚轮/缩放/拖拽）转发；IME/候选框；菜单/对话框/Tooltip 叠在网页上方（共排 z-order 验收）。
- [ ] 浏览器能力对等逐项：中心/面板标签（池/移动/归属）、Profile/共享配置/静默页、下载/历史/书签、站点元数据、智能体站点规则、默认浏览器接管、系统媒体、菜单/DevTools/清理/缩放。
- [ ] Agent 控制面：标签注册表/事件账本/受控 CDP 账本/InputGuard/PromptGate/隐藏页面截图（沿用 OpenCode 语义并适配 Adlo 数据模型）。
- [ ] 每个能力对应回归测试/无头或真机证据写入进度文件；首启已安装 CEF 直接可用（无二次按需下载）。

## Slice 6：收尾（P3–P6）

- [ ] 文档同步（P5 十类）：`GLOSSARY.md`、`CONTEXT.md`、`docs/architecture/current/builtin-browser.md`、`docs/architecture/current/system-overview.md`、`docs/superpowers/specs`、ADR 索引、runbook 索引、notices/THIRD_PARTY_NOTICES、`adlo/AGENTS.md`、根 `AGENTS.md`（若新增命令/边界）。
- [ ] 最终验证：桌面真机 + Web 冒烟 + 日志无未解 ERROR；`check:changed`（含测试）与 Rust fmt/clippy/lib；P3→P4 用户批准后写进度标记，R1/R2 双轮零问题，`check-review-gate --phase exit`，归档审查报告，清理临时产物并提交。
