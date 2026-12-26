# 加深机会台账（BACKLOG）

> 定位：`architecture-deepening` 的**候选来源与记忆**。Phase 1 从这里选，不现场发明；Phase 5 强制回写。
> 为什么有它：2026-12-14 / 12-17 / 12-19 三轮都以 git 热点定范围，而热点被上一轮自己制造（`check-changed.mjs` 最近 6 次触达中 5 次来自深化轮：`d16da77a6`、`d860f3ec4`、`a5db96859`、`d23ff2def`、`27c14620c`，加 1 次审查修复 `ebec300df`）；延后项写在进度文件散文里，下一轮重新发现一遍（`refresh_managed_bins` 同步 IO 在 12-17 与 12-19 各记一次，`--base` 手写解析在 12-19 被标注「2026-12-17 D6 未收干净」）。
> 编号 `B-<n>`，与轮次候选 `C1…Cn` 区分。锚点以记录时为准，**入选前必须重验**（锚点漂移就更新，代码已消失就 `rejected`）。

## 状态取值

| 状态 | 含义 |
| --- | --- |
| `open` | 可入选本轮 |
| `scheduled` | 已排进某轮（进度文件里有对应 `C` 编号） |
| `landed` | 已落地（写提交） |
| `rejected` | 否决（写 ADR 或理由） |
| `stale` | 超过 90 天未核验：重验锚点，或删除 |
| `micro` | 不够格进深化轮（单行 bug / 死变量 / 注释漂移）：走 `root-cause-to-close` 或随手小修 |

## 域覆盖表

> 「最近扫描」只记真正走查过的轮次；「未扫描」是明确空白，默认优先于热区。域清单沿用现有文档，不新造分类。

| 域 | 参考文档 | 最近扫描 | 结论 | 重开条件 |
| --- | --- | --- | --- | --- |
| 终端 | [features/terminal.md](../features/terminal.md) | 2026-12-19（C1 C2）；2026-12-26 复核 B-01 | B-01 锚点随 ADR-0057 迁移消失 → rejected；B-02/03/04 仍 micro | PTY / WebGL 生命周期改动；终端模块 churn > 20% |
| 内置浏览器 | [features/builtin-browser.md](../features/builtin-browser.md) | 2026-12-19（C3–C6、C12）；2026-12-25（C1/B-20） | B-20 已落地；有 open 项（B-21…B-23） | WebView2 升级；站点元数据 schema 变更 |
| 存储与设置 | [features/storage-settings.md](../features/storage-settings.md) | 2026-12-19（C7） | 未发现新加深项 | 新增存储分类；迁移 Plan 变更 |
| 剪贴板 | [features/clipboard-history.md](../features/clipboard-history.md) | 2026-12-19（C11） | 未发现新加深项 | ADR-0034 上限调整；大文本路径改动 |
| 环境依赖 | [features/env-dependency-management.md](../features/env-dependency-management.md) | 2026-12-26（冷区走查）；2026-12-27（本轮 C1/C2 落地复核） | B-29/B-31 已落地（`2eabbd5eb`/`789833e78`）；有 open 项（B-30、B-32…B-34；B-35…B-38 micro）；其余 12-17 落地项未回归 | 新增依赖类型；安装/探测路径改动 |
| 更新 | [features/update.md](../features/update.md) | 2026-12-25（冷区走查） | 未发现新加深项（`crates/update` 纯逻辑 + `commands/update.rs` + `appUpdateSlice` 边界清晰） | 发布流程或更新源变更 |
| 工作区与检索 | [features/workspace-and-retrieval.md](../features/workspace-and-retrieval.md) | 2026-12-26（冷区走查，key modules + preview dev service）；2026-12-27（本轮 C3 落地复核） | B-39/B-43 已落地（`fb6af95d2`/`281eb5f06`）；有 open 项（B-40…B-42、B-44…B-46；B-40/B-41/B-45 冷却；B-47…B-51 micro） | 检索索引 / 工作区状态改动；文件树 / 检索路径改动 |
| 运行活动 | [features/run-activity-and-run-summary.md](../features/run-activity-and-run-summary.md) | 2026-12-25（冷区走查） | 未发现加深项（事件映射 + `run_activity_events` 保留策略已分离；`patch.rs` 已注明 legacy event） | 新增运行态或摘要口径 |
| 编辑器 | （无 features 文档，见 [core/system-overview.md](../core/system-overview.md)） | 2026-12-25（冷区走查） | 未发现进轮候选；`cmScrollSync.ts` 同文件 CSS 变量写入块重复记 B-28（micro） | 编辑器大改 / 新增语言能力 |
| 插件 | [ADR-0044/0045/0046](../../adr/README.md)、`docs/plugin-spec/SPEC.md` | 2026-12-17（D1–D3） | 已落地，未复扫 | 能力表变更；SDK 契约变更 |
| 工具链 / 门禁 | [quality-gates.md](../../../.agents/rules/quality-gates.md) | 2026-12-19（C8 C9）；2026-12-25（C2/B-06、C3/B-05） | B-05/B-06 已落地；有 open 项（B-07、B-08、B-11） | 新增门禁脚本；pre-commit 改动 |
| 后端命令层 / crates | [CONTEXT.md](../../../CONTEXT.md) | 2026-12-19（C5 C10）；2026-12-25（B-25 已核为 landed） | B-25 已落地（`c5b6b9f06`）；open=0（未封存：本轮未复跑该域 after 验证）；B-20 见内置浏览器 | 新增 IPC 域；阻塞命令调整；模块 churn > 20% |
| harness / dsh 托管 | [docs/analysis/adlo/](../../analysis/adlo/) | 2026-12-17（D10 D11） | 已落地，未复扫 | harness 启动路径或进程托管改动 |
| 发布 / 打包 | [RELEASE-CHECKLIST.md](../../../RELEASE-CHECKLIST.md) | 2026-12-25（冷区走查） | 未发现加深项（`release.mjs` 已拆 manifest/notes/fetch/tag-refs/build-env 小模块并各有测试） | 发布流程变更 |
| E2E / 探针 | [desktop-e2e-wdio](../../../.agents/skills/desktop-e2e-wdio/SKILL.md) | 2026-12-19（C8） | 未发现新加深项 | 新增套件或探针入口 |
| 主题 / 国际化 | [theming.md](../cross-cutting/theming.md)、[internationalization.md](../cross-cutting/internationalization.md) | 2026-12-25（冷区走查） | 未发现加深项（`themeController` 单写者与 i18n 25 域契约一致） | 新增 token / 语言 / 文案体系变更 |

## 机会台账

> 2026-12-20 建立；下表补的是 **2026-12-19 轮「其它已核查」**（锚点仍有效）。12-17 的延后项未追溯，按 90 天 `stale` 规则不补；需要时回该轮进度文件重扫。

| ID | 域 | 机会 | 证据锚点（12-19 记录） | 强度 | 状态 | 首次 | 最近核验 | 来源 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| B-01 | 终端 | 会话清理缺口：`terminated` 未清 `oscCarry`；建 PTY 期间关窗丢 `pendingOutput`（≤256 KiB）与 perf 计数 | `terminalPtyRuntime.ts:127-138,465-474`（锚点已随 ADR-0057 迁移消失） | Worth exploring | rejected（2026-12-26：xterm 路径与 `oscCarry`/`pendingOutput` 已删除，身份/存活由 `terminalSessionRegistry` 单一 owner） | 2026-12-19 | 2026-12-26 | 12-19 其它已核查 |
| B-02 | 终端 | 残留生产 `console.debug`：仅 `!TEST` 门控，发布版仍进 `debugLogCollector` | `XtermTerminal.tsx:129-137`、`terminalPtyRuntime.ts:289-291,526-533`、`terminalXtermPool.ts:26-33,130,358,420,494` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-03 | 终端 | `attemptedPanesRef` 按当前 activeTab 键裁剪，切走再切回会重试已失败窗格（与注释矛盾） | `useTerminalPtyLifecycle.ts:37-42` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-04 | 终端 | profile 解析规则在 runtime 与 slice 各一份 | `terminalPtyRuntime.ts:661-669`、`terminalSlice.ts:166-174` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-05 | 工具链 | `dev-status.mjs` 重复 TCP 探活 / token 抓取，每端口 `spawnSync("netstat")`（2026-12-25 实测 27.4–28.9 ms/次，65 行），`pidFor` 用 `includes(':port')` 可误匹配 `:51730`（已用合成行验证）；`dev-instance` / `prototype-instance` / `run-project-surface` 各有 socket probe / token fetch | `dev-status.mjs:31-57,68-78,99-115,157-175`、`dev-instance.mjs:200-228`、`prototype-instance.mjs:44-57`、`run-project-surface.mjs:30,452` | Worth exploring | landed @`6ac875d02`（progress-2026-12-25-023126 C3） | 2026-12-19 | 2026-12-25 | 12-19 其它已核查 |
| B-06 | 工具链 | `--base` 解析仍在 3 个脚本手写（`check-bridge-parity.mjs` 已由 `020de8e2d` 迁移），行为漂移；`check-gate-composition.test.mjs` 的 `parseBaseArg` 模块清单未覆盖它们（12-17 D6 未收干净） | `check-no-new-any.mjs:26-41`、`check-comment-claims.mjs:39-57`、`check-ui-evidence.mjs:69-83`、`check-gate-composition.test.mjs:367-390` | Strong | landed @`8db3137a7`（progress-2026-12-25-023126 C2） | 2026-12-19 | 2026-12-25 | 12-19 其它已核查 |
| B-07 | 工具链 | pre-commit `LINTABLE` / `FORMATTABLE` 与 `changed-gate-plan.mjs` 的 lintable / prettierable 口径漂移 | `.husky/pre-commit`、`changed-gate-plan.mjs` | Worth exploring | open（2026-12-26 重验仍存在；`changed-gate-plan.mjs` 属 12-19 C9 已落地模块，冷却） | 2026-12-19 | 2026-12-26 | 12-19 其它已核查 |
| B-08 | 工具链 | `worktree-session.mjs` 未设 `quotepath=false`，非 ASCII 路径可绕过 code-commit 守卫 | `worktree-session.mjs:22-25`（现 `:33-36,288-293`） | Worth exploring | micro（2026-12-26：单行/单文件修复级） | 2026-12-19 | 2026-12-26 | 12-19 其它已核查 |
| B-09 | 工具链 | `check-css-guard-tests.mjs` import 期无谓遍历全源目录 | `check-css-guard-tests.mjs:87` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-10 | 工具链 | `check-docs-links.mjs` 仍用裸 `execFileSync` git（未走 `git-scope`） | `check-docs-links.mjs:139-155` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-11 | 工具链 | `changedFiles` 默认 `ACMR` 不含删除，`check-rust-changed` 用 `diffFilter:null` 例外，其他门禁看不到被删源文件 | `git-scope.mjs:160-164`（现 `:226-239`）、`check-rust-changed.mjs:334` | Worth exploring | open（2026-12-26 重验仍存在；`git-scope.mjs` 属 12-25 C2 已落地模块，冷却） | 2026-12-19 | 2026-12-26 | 12-19 其它已核查 |
| B-12 | 前端 · 性能遥测 | `stopPerfSampling` 只清 10s 采样定时器，1s lag interval 与 longtask observer 仍存活 | `appPerfMetrics.ts:99-110,274-279` | Worth exploring | landed（2026-12-20 progress-2026-12-20-213844） | 2026-12-19 | 2026-12-20 | 12-19 其它已核查 |
| B-13 | 前端 · 菜单面 | `overlayManager` 同一元素两次 `getBoundingClientRect`，首订阅双扫描 | `overlayManager.ts:52-55,112-130` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-14 | 前端 · 设置 | `SettingsSelect` 监听器 effect 依赖 `activeIndex/options/commit`，悬停切换每次重挂 4 个监听器 | `SettingsSelect.tsx:190-255` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-15 | 前端 · 图标 | `faviconSelfHeal` 两套并行 10 分钟节流表 + 两套队列 | `faviconSelfHeal.ts:19-53,68-79` | Worth exploring | open（2026-12-26 核：两条路径并发 / 预算语义不同，非重复实现，暂不升卡） | 2026-12-19 | 2026-12-26 | 12-19 其它已核查 |
| B-16 | 前端 · 着陆页 | `backgroundVideoStage` 每帧 `getContext` / `getBoundingClientRect`（假设，未实测；隐藏态已有暂停测试） | `backgroundVideoStage.ts:209-216,256-260` | Worth exploring | open（2026-12-26 核：收益相对 drawImage 小且未测，不升卡） | 2026-12-19 | 2026-12-26 | 12-19 其它已核查 |
| B-17 | 前端 · 插件 | `pluginTreeModel` O(P·C+C²) 分配（典型插件数无实测瓶颈） | `pluginTreeModel.ts:104-119,154,211-214` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-18 | 前端 · 编辑器 | `editorActions` 模块级 `externalFollowTimers` 随文件 / 工作区删除未清 | `editorActions.ts:130-146` | Worth exploring | open（2026-12-26 核：定时器 400ms 回调内自删，非长期泄漏，不升卡） | 2026-12-19 | 2026-12-26 | 12-19 其它已核查 |
| B-19 | 后端 · 日志 | Rust `PerfLog` 仅启动 + 轮转 prune，预览 TS `appendPerfLog` 每次 append 都 readdir + prune（频率漂移；分桶口径已核实一致） | `perf.rs:79,97-99`、`previewWorkspaceService/logging.ts:50-65` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-20 | 后端 · WebView2 | 启动参数缺 `--allow-file-access-from-files`（`tauri.conf.json` 与 `browser_webview_setup.rs` 有，ADR-0022 要求一致）；`main.rs` 的 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` 会压过显式 `AdditionalBrowserArguments`（wry 0.55.1 只设 options），实际所有 WebView 都缺该 flag | `main.rs:73-99`（esp. 85-87）、`tauri.conf.json:31`、`browser_webview_setup.rs:51,1303-1311` | Strong | landed @`3b54e789b`（progress-2026-12-25-023126 C1） | 2026-12-19 | 2026-12-25 | 12-19 其它已核查 |
| B-21 | 后端 · 音频 | 非 Windows `imp` 缺 `cleanup_audio_handler` 且签名与 Windows 不同（跨平台编译脆弱） | `webview2_audio.rs:167-180` | Worth exploring | micro（2026-12-26：单点 cfg 缺口修复） | 2026-12-19 | 2026-12-26 | 12-19 其它已核查 |
| B-22 | 后端 · 浏览器事件 | `LAST_EMIT` 是全局去重而非按 tab；`webview2_message` meta 去重 4 个全局静态 + `FAVICON_CACHE` 无界/不清理 | `browser_events.rs:17-23,33-34,46-72,74-116`、`webview2_message.rs:21-90`、`webview2_postmessage.rs:146`、`webview2_title.rs:77`、`webview2_favicon.rs:68-100`、`browser_webview.rs:212-213`、`browser.rs:754-755` | Strong | landed @`bec6e922e`（progress-2026-12-26-064713 C1） | 2026-12-19 | 2026-12-26 | 12-19 其它已核查 |
| B-23 | 后端 · 插件内容 | 激活门控之前就发 HTTP fetch（服务端 `content_scripts_for_all` 读全部插件清单/脚本，宿主再过滤） | `plugin_content.rs:188-229`、`crates/server/src/handlers/plugin.rs:436-538`、`crates/plugin/src/content.rs:79-171` | Strong | landed @`aea219d4c`（progress-2026-12-26-064713 C2） | 2026-12-19 | 2026-12-26 | 12-19 其它已核查 |
| B-24 | 后端 · 浏览器池 | `BrowserPool::register` 的 `Option<String>` 淘汰提示恒 `None`（注释声明是未来有界池的扩展点，需判断是否属投机泛化） | `crates/browser/src/browser_pool.rs:21-32` | micro | micro | 2026-12-19 | 2026-12-20（已核：注释明确为扩展点） | 12-19 其它已核查 |
| B-25 | 后端 · harness | `refresh_managed_bins` 同步 IO / `detect_system_bin` 阻塞仍在 async handler | `server/src/handlers/harness.rs:716-728,1088-1098`、`engine.rs:246`（仅启动同步入口） | Strong | landed @`c5b6b9f06`（2026-12-25 核：async handler 走 `refresh_managed_bins_async` → `run_blocking`，`source_status_inner` 已在 `run_blocking`） | 2026-12-17 | 2026-12-25 | 12-17 + 12-19 各记一次 |
| B-26 | 后端 · harness 版本 | 重复 100 ms TCP 探针 | `harness-version/src/lib.rs:1015-1025` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-27 | 后端 · 调试日志 | `commands/app.rs` 两段写调试日志包装近似重复 | `commands/app.rs:355-395` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-28 | 前端 · 编辑器 | `cmScrollSync.ts` 的 `syncCssPropsOnly` 与 `sync` 重复写 4 组 CSS 变量，`onDragEnd` / `onPointerUp` / `resetResizeDebounce` 重复读 `getComputedStyle` 算 paddingRight | `frontend/src/app/features/editor/cmScrollSync.ts:40-50,73-83,93-115,155-171,183-206` | micro | micro | 2026-12-25 | 2026-12-25 | 2026-12-25 冷区走查（编辑器） |

| B-29 | 环境依赖 | `/env/status` 活动任务期间每次轮询全量探测（最多 ~9 子进程 + keyring；向导 500ms 轮询 → ~16–18 spawn/s） | `handlers/env.rs:187-269,391-404`、`providers/{node.rs:121-145,git.rs:104-128,bash.rs:96-123,webview2.rs:90-114}`、`FirstRunProvisioningWizard.tsx:326-372`、`envActions.ts:414-446,490-495` | Strong | landed @`2eabbd5eb`（progress-2026-12-26-230650 C1） | 2026-12-26 | 2026-12-27 | 2026-12-26 冷区走查（环境依赖） |
| B-30 | 环境依赖 | node / git hosted provider 生命周期（adopt / uninstall / install 尾部 / 测试）重复 ~1:1 | `providers/node.rs:29-46,147-365`、`providers/git.rs:33-51,130-315` | Strong | open | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（环境依赖） |
| B-31 | 环境依赖 | 安装归档全量下载进无上限 `Vec<u8>`，SFX 在 async 线程同步 `std::fs::write` 且持有缓冲到解压结束 | `adl-env/src/providers.rs:129-170,330-347,386-411` | Strong | landed @`789833e78`（回归锁 `e0c5707f1`；progress-2026-12-26-230650 C2） | 2026-12-26 | 2026-12-27 | 2026-12-26 冷区走查（环境依赖） |
| B-32 | 环境依赖 | 能力校验按 descriptor，执行 dispatch match 硬编码（新依赖可通过校验却 `unreachable!()` panic / probe 静默跳过） | `deps.rs:452-469`、`handlers/env.rs:61-71,397-403,698-741,975-979,1266-1274`、`config.rs:30-37,145-174` | Worth exploring | open | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（环境依赖） |
| B-33 | 环境依赖 | env handler 同步文件 I/O（baseline/config）与 `env_config_lock` 跨 probe `.await` 持有 | `handlers/env.rs:205-206,695,933,1038-1050,1112-1123`、`config.rs:107-142`、`baseline.rs:84-93` | Worth exploring | open | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（环境依赖） |
| B-34 | 环境依赖 | 崩溃 / 强杀安装后 temp 遗留 `adl-env-staging-*` 与 ~60MB SFX 无清扫 | `providers.rs:326,382,391`、`server/src/engine.rs:247-258` | Worth exploring | open | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（环境依赖） |
| B-35 | 环境依赖 | `InstallLock` 浅模块仅包装 `Arc<Mutex<()>>`（~27 行可删） | `adl-hosted/src/lock.rs:1-27` | micro | micro | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（环境依赖） |
| B-36 | 环境依赖 | 点分版本比较在 webview2 provider 与 env handler 各一份（零填充口径不同） | `providers/webview2.rs:84-88`、`handlers/env.rs:82-113` | micro | micro | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（环境依赖） |
| B-37 | 环境依赖 | 跨接缝按英文 prose 匹配错误（wizard regex / `message.contains("checksum mismatch")`） | `FirstRunProvisioningWizard.tsx:64-66,261-296`、`handlers/env.rs:683`、`providers.rs:212` | micro | micro | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（环境依赖） |
| B-38 | 环境依赖 | `node_state` / `git_state` 装配近重复 ~93 行 | `handlers/env.rs:441-533` | micro | micro | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（环境依赖） |
| B-39 | 工作区与检索 | 搜索每次两趟全树遍历（`.gitignore` 收集 + `collect_text_files`）+ 每候选文件一次冗余 `fs::metadata` + 最多 50k `PathBuf` 先具体化 | `search.rs:56-66,116-141,231-375`、`tree.rs:640-669,775-829`、`gitignore.rs:275-347` | Strong | landed @`fb6af95d2`（progress-2026-12-26-064713 C3） | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（工作区与检索） |
| B-40 | 工作区与检索 | 树缓存 `enabled` / `ttl_minutes` 设置无后端消费（原前端校准门已随按目录懒加载移除），backend 仍写 L1/L2；clear 不清 L1 | `tree.rs:100-130,292-341`、`tree_cache_store.rs:159-220`、`handlers/storage.rs:194-238`、`StorageSettings.tsx:921-936` | Strong | open | 2026-12-26 | 2026-12-27 | 2026-12-27 按目录懒加载轮复核（校准门删除） |
| B-41 | 工作区与检索 | `search_text_async` 取消接缝已实现并测试但生产无调用（handler 调同步 `search_text`，旧搜索不取消） | `search.rs:143-187`、`handlers/workspace.rs:719-727`、`tree.rs:706-773` | Strong | open | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（工作区与检索） |
| B-42 | 工作区与检索 | `list_git_branches` 对每个有上游分支各 spawn 一次 `git rev-list`（N+6 串行子进程） | `git_branch.rs:85-107,143-167`、`git_worktree.rs:165-176` | Worth exploring | open | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（工作区与检索） |
| B-43 | 工作区与检索 | `first_commit_year` 的 `git log --reverse --max-count=1` 返回最新年；裸 `Command::new("git")` 无 env 剥离/超时；preview 无该路由 | `git_vis_cache.rs:111-141`、`handlers/workspace_git_vis.rs:67-81`、`useYearBounds.ts:67-68`、`preview-git.ts:300-307`、`previewWorkspaceService/index.ts:1253-1320` | Strong | landed @`281eb5f06`（clippy 修复 `411388c63`；progress-2026-12-26-230650 C3） | 2026-12-26 | 2026-12-27 | 2026-12-26 冷区走查（工作区与检索） |
| B-44 | 工作区与检索 | watcher 空闲时每 400ms `recv_timeout` 唤醒一次（每 watcher 线程；最多 ~96 线程） | `watch.rs:252-313`、`server/src/workspace_watch.rs:18-20,129-229` | Worth exploring | open | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（工作区与检索） |
| B-45 | 工作区与检索 | L1 树缓存持全局锁整树深拷贝（最多 ~29MB/158k 节点），上限只按条数、代际表不清理 | `tree.rs:74-114,294-303` | Worth exploring | open | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（工作区与检索） |
| B-46 | 工作区与检索 | preview dev 服务重写 ~1.4k 行 tree/search/ignore/watch 且漂移（>2000 静默截断、仅词法路径守卫、无文本过滤、未调用 dispose、无界 retrievalCache） | `previewWorkspaceService/{search.ts,files.ts,workspaceWatcher.ts,index.ts}`、`shared/ipc/searchIgnore.ts` | Worth exploring | open | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（工作区与检索） |
| B-47 | 工作区与检索 | `extract_year` 对畸形 `since`/`until` 字节切片可能 panic（未信任请求体；release `panic=abort`） | `server/src/git_vis_cache.rs:111-113`、`handlers/workspace_git_vis.rs:52` | micro | micro | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（工作区与检索） |
| B-48 | 工作区与检索 | `read_change_preview_fast` 与 `read_change_preview_full` 装配重复 ~40 行 | `crates/workspace/src/preview.rs:100-163,202-241` | micro | micro | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（工作区与检索） |
| B-49 | 工作区与检索 | `TreeCacheStore::open` 每次操作（含每次 save 的 `invalidate_tree_cache`）新开 SQLite 连接 + WAL/CREATE；force 做 DELETE+INSERT 两次 open | `tree_cache_store.rs:93-103`、`tree.rs:132-145,337-340`、`fs.rs:31,163` | micro | micro | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（工作区与检索） |
| B-50 | 工作区与检索 | 搜索每行都分配一次 lowercase `String` | `search.rs:296-297`、`previewWorkspaceService/search.ts:173` | micro | micro | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（工作区与检索） |
| B-51 | 工作区与检索 | `FileNavigatorShell` 每次树变化都重读全部 `.gitignore`（未按 files 作用域门控） | `FileNavigatorShell.tsx:287-331` | micro | micro | 2026-12-26 | 2026-12-26 | 2026-12-26 冷区走查（工作区与检索） |

## 怎么用

- **选范围**：默认取台账 `open` 项（按强度 × 域覆盖）× 最冷 2 个域；`git log` 只用于回归核对与给冷区挑入口文件。规则真源见 [SKILL.md](../../../.agents/skills/architecture-deepening/SKILL.md) §1。
- **冷却**：最近 2 轮 `landed` 的模块本轮不出新卡，除非有回归证据（失败测试 / 遥测 / 用户报告）。
- **门槛**：新卡至少满足一条——删 ≥1 个 module 或 ≥80 行；有可测指标；解锁一个点名的用户能力。否则记 `micro`，不进轮。
- **回写**：Phase 5 把 `scheduled` → `landed @<commit>` / `rejected（理由）`；未入选的保持 `open` 并更新「最近核验」。
- **超期**：`open` 超过 90 天未核验 → `stale`；下次扫描要么重验锚点，要么删除（不允许僵尸条目）。

## 变更记录

| 日期 | 变更 |
| --- | --- |
| 2026-12-20 | 建立台账：域覆盖表 + 补 2026-12-19 轮「其它已核查」27 条；引入 `open/scheduled/landed/rejected/stale/micro` 状态与 90 天 stale 规则。 |
| 2026-12-20 | B-12 落地（`root-cause-to-close` 本轮：`stopPerfSampling` 释放 observer/lag timer、`snapshotPerf` 无常驻副作用；同时自动遥测改为默认关闭、仅本地测试构建显式 opt-in，ADR 0056）。 |
| 2026-12-25 | 新一轮（`progress-2026-12-25-023126`）：重验 B-25 为 `landed @c5b6b9f06`；更新 B-05/B-06/B-20 锚点并排入本轮 C3/C2/C1；冷区走查更新/运行活动/编辑器/发布打包/主题国际化并补 B-28（micro）。 |
| 2026-12-25 | 本轮收口：C1/B-20 `landed @3b54e789b`、C2/B-06 `landed @8db3137a7`、C3/B-05 `landed @6ac875d02`；R1（rev1 4 项 → `f51025e5e` → rev2 零）与 R2（rev1 3 项 → `77ddd5333` → rev2 零）双轴收口；R1 修复后实测 `dev-status` 5 次单次快照 27.9–35.8 ms（calls=1/次）并修 `:51730` 误配。 |
| 2026-12-26 | 新一轮（`progress-2026-12-26-064713`）：台账 open 项重验（B-01 → rejected；B-08/B-21 → micro；B-07/B-11 冷却保持 open；B-22/B-23 扩锚点并列为 C1/C2）；冷区走查 2 域新增 B-29…B-51（环境依赖 6 项 + 4 micro；工作区与检索 8 项 + 5 micro），选入 C3 = B-39；B-15/B-16/B-18 核验不升卡。 |
| 2026-12-26 晚 | 新一轮（`progress-2026-12-26-230650`）：重验 18 个 open 项（B-07/B-11 与 B-40/B-41/B-45 因冷却保持 open；B-43 实测返回最新年 2026-12-26 而非根提交年 2026-04-17 且浏览器预览缺路由），候选 C1=B-29、C2=B-31、C3=B-43；用户选择 A 全选（顺序 C3→C1→C2），三项改 `scheduled`；域覆盖表补本轮复核。 |
| 2026-12-27 | 本轮收口：C3/B-43 `landed @281eb5f06`（+clippy 修复 `411388c63`）、C1/B-29 `landed @2eabbd5eb`、C2/B-31 `landed @789833e78`（+取消回归锁 `e0c5707f1`）；R1/R2 双轴审查各 3 rev 收口；P5 同步 feature 文档并登记旧标识符 `get_first_commit_year` / `download_artifact_bytes` 到 `STALE_TERMS`；台账 open 18 → 15。 |
