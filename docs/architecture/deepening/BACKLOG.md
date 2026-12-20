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
| 终端 | [features/terminal.md](../features/terminal.md) | 2026-12-19（C1 C2） | 有 open 项（B-01…B-04） | PTY / WebGL 生命周期改动；终端模块 churn > 20% |
| 内置浏览器 | [features/builtin-browser.md](../features/builtin-browser.md) | 2026-12-19（C3–C6、C12） | 有 open 项（B-20…B-23） | WebView2 升级；站点元数据 schema 变更 |
| 存储与设置 | [features/storage-settings.md](../features/storage-settings.md) | 2026-12-19（C7） | 未发现新加深项 | 新增存储分类；迁移 Plan 变更 |
| 剪贴板 | [features/clipboard-history.md](../features/clipboard-history.md) | 2026-12-19（C11） | 未发现新加深项 | ADR-0034 上限调整；大文本路径改动 |
| 环境依赖 | [features/env-dependency-management.md](../features/env-dependency-management.md) | 2026-12-17（D9） | 已落地，未复扫 | 新增依赖类型 |
| 更新 | [features/update.md](../features/update.md) | 未扫描 | — | 发布流程或更新源变更 |
| 工作区与检索 | [features/workspace-and-retrieval.md](../features/workspace-and-retrieval.md) | 2026-12-14（部分） | 未复扫 | 检索索引 / 工作区状态改动 |
| 运行活动 | [features/run-activity-and-run-summary.md](../features/run-activity-and-run-summary.md) | 未扫描 | — | 新增运行态或摘要口径 |
| 编辑器 | （无 features 文档，见 [core/system-overview.md](../core/system-overview.md)） | 未扫描 | — | 编辑器大改 / 新增语言能力 |
| 插件 | [ADR-0044/0045/0046](../../adr/README.md)、`docs/plugin-spec/SPEC.md` | 2026-12-17（D1–D3） | 已落地，未复扫 | 能力表变更；SDK 契约变更 |
| 工具链 / 门禁 | [quality-gates.md](../../../.agents/rules/quality-gates.md) | 2026-12-19（C8 C9） | 有 open 项（B-05…B-11） | 新增门禁脚本；pre-commit 改动 |
| 后端命令层 / crates | [CONTEXT.md](../../../CONTEXT.md) | 2026-12-19（C5 C10） | 有 open 项（B-25） | 新增 IPC 域；阻塞命令调整 |
| harness / dsh 托管 | [docs/analysis/adlo/](../../analysis/adlo/) | 2026-12-17（D10 D11） | 已落地，未复扫 | harness 启动路径或进程托管改动 |
| 发布 / 打包 | [RELEASE-CHECKLIST.md](../../../RELEASE-CHECKLIST.md) | 未扫描 | — | 发布流程变更 |
| E2E / 探针 | [desktop-e2e-wdio](../../../.agents/skills/desktop-e2e-wdio/SKILL.md) | 2026-12-19（C8） | 未发现新加深项 | 新增套件或探针入口 |
| 主题 / 国际化 | [theming.md](../cross-cutting/theming.md)、[internationalization.md](../cross-cutting/internationalization.md) | 未扫描 | — | 新增 token / 语言 / 文案体系变更 |

## 机会台账

> 2026-12-20 建立；下表补的是 **2026-12-19 轮「其它已核查」**（锚点仍有效）。12-17 的延后项未追溯，按 90 天 `stale` 规则不补；需要时回该轮进度文件重扫。

| ID | 域 | 机会 | 证据锚点（12-19 记录） | 强度 | 状态 | 首次 | 最近核验 | 来源 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| B-01 | 终端 | 会话清理缺口：`terminated` 未清 `oscCarry`；建 PTY 期间关窗丢 `pendingOutput`（≤256 KiB）与 perf 计数 | `terminalPtyRuntime.ts:127-138,465-474` | Worth exploring | open | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-02 | 终端 | 残留生产 `console.debug`：仅 `!TEST` 门控，发布版仍进 `debugLogCollector` | `XtermTerminal.tsx:129-137`、`terminalPtyRuntime.ts:289-291,526-533`、`terminalXtermPool.ts:26-33,130,358,420,494` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-03 | 终端 | `attemptedPanesRef` 按当前 activeTab 键裁剪，切走再切回会重试已失败窗格（与注释矛盾） | `useTerminalPtyLifecycle.ts:37-42` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-04 | 终端 | profile 解析规则在 runtime 与 slice 各一份 | `terminalPtyRuntime.ts:661-669`、`terminalSlice.ts:166-174` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-05 | 工具链 | `dev-status.mjs` 重复 TCP 探活 / token 抓取，每端口 `spawnSync("netstat")`（实测 54.4 ms/次），`pidFor` 用 `includes(':port')` 可误匹配 `:51730`；`prototype-instance` / `stop-*` 各有副本 | `dev-status.mjs:31-43,45-57,68-78,99-115,157-175` | Worth exploring | open | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-06 | 工具链 | `--base` 解析仍在 4 个脚本手写，`check-gate-composition.test.mjs` 模块清单未覆盖它们（12-17 D6 未收干净） | `check-no-new-any.mjs:26-41`、`check-bridge-parity.mjs:207-220`、`check-ui-evidence.mjs:69-83`、`check-comment-claims.mjs:39-56`、`check-gate-composition.test.mjs:366-376` | Strong | open | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-07 | 工具链 | pre-commit `LINTABLE` / `FORMATTABLE` 与 `changed-gate-plan.mjs` 的 lintable / prettierable 口径漂移 | `.husky/pre-commit`、`changed-gate-plan.mjs` | Worth exploring | open | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-08 | 工具链 | `worktree-session.mjs` 未设 `quotepath=false`，非 ASCII 路径可绕过 code-commit 守卫 | `worktree-session.mjs:22-25` | Worth exploring | open | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-09 | 工具链 | `check-css-guard-tests.mjs` import 期无谓遍历全源目录 | `check-css-guard-tests.mjs:87` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-10 | 工具链 | `check-docs-links.mjs` 仍用裸 `execFileSync` git（未走 `git-scope`） | `check-docs-links.mjs:139-155` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-11 | 工具链 | `changedFiles` 默认 `ACMR` 不含删除，`check-rust-changed` 用 `diffFilter:null` 例外，其他门禁看不到被删源文件 | `git-scope.mjs:160-164`、`check-rust-changed.mjs` | Worth exploring | open | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-12 | 前端 · 性能遥测 | `stopPerfSampling` 只清 10s 采样定时器，1s lag interval 与 longtask observer 仍存活 | `appPerfMetrics.ts:99-110,274-279` | Worth exploring | landed（2026-12-20 progress-2026-12-20-213844） | 2026-12-19 | 2026-12-20 | 12-19 其它已核查 |
| B-13 | 前端 · 菜单面 | `overlayManager` 同一元素两次 `getBoundingClientRect`，首订阅双扫描 | `overlayManager.ts:52-55,112-130` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-14 | 前端 · 设置 | `SettingsSelect` 监听器 effect 依赖 `activeIndex/options/commit`，悬停切换每次重挂 4 个监听器 | `SettingsSelect.tsx:190-255` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-15 | 前端 · 图标 | `faviconSelfHeal` 两套并行 10 分钟节流表 + 两套队列 | `faviconSelfHeal.ts:19-53,68-79` | Worth exploring | open | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-16 | 前端 · 着陆页 | `backgroundVideoStage` 每帧 `getContext` / `getBoundingClientRect`（假设，未实测） | `backgroundVideoStage.ts:209-216,256-260` | Worth exploring | open | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-17 | 前端 · 插件 | `pluginTreeModel` O(P·C+C²) 分配（典型插件数无实测瓶颈） | `pluginTreeModel.ts:104-119,154,211-214` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-18 | 前端 · 编辑器 | `editorActions` 模块级 `externalFollowTimers` 随文件 / 工作区删除未清 | `editorActions.ts:130-146` | Worth exploring | open | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-19 | 后端 · 日志 | Rust `PerfLog` 仅启动 + 轮转 prune，预览 TS `appendPerfLog` 每次 append 都 readdir + prune（频率漂移；分桶口径已核实一致） | `perf.rs:79,97-99`、`previewWorkspaceService/logging.ts:50-65` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-20 | 后端 · WebView2 | 启动参数缺 `--allow-file-access-from-files`（`tauri.conf.json` 与 `browser_webview_setup.rs` 有，ADR-0022 要求一致） | `main.rs:84-86`、`tauri.conf.json:31`、`browser_webview_setup.rs:51` | Strong | open | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-21 | 后端 · 音频 | 非 Windows `imp` 缺 `cleanup_audio_handler` 且签名与 Windows 不同（跨平台编译脆弱） | `webview2_audio.rs:167-180` | Worth exploring | open | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-22 | 后端 · 浏览器事件 | `LAST_EMIT` 是全局去重而非按 tab | `browser_events.rs:17-23,84-109` | Worth exploring | open | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-23 | 后端 · 插件内容 | 激活门控之前就发 HTTP fetch | `plugin_content.rs:192-228` | Worth exploring | open | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-24 | 后端 · 浏览器池 | `BrowserPool::register` 的 `Option<String>` 淘汰提示恒 `None`（注释声明是未来有界池的扩展点，需判断是否属投机泛化） | `crates/browser/src/browser_pool.rs:21-32` | micro | micro | 2026-12-19 | 2026-12-20（已核：注释明确为扩展点） | 12-19 其它已核查 |
| B-25 | 后端 · harness | `refresh_managed_bins` 同步 IO / `detect_system_bin` 阻塞仍在 async handler | `server/src/handlers/harness.rs:709-813,1063-1077` | Strong | open | 2026-12-17 | 2026-12-19 | 12-17 + 12-19 各记一次 |
| B-26 | 后端 · harness 版本 | 重复 100 ms TCP 探针 | `harness-version/src/lib.rs:1015-1025` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |
| B-27 | 后端 · 调试日志 | `commands/app.rs` 两段写调试日志包装近似重复 | `commands/app.rs:355-395` | micro | micro | 2026-12-19 | 2026-12-19 | 12-19 其它已核查 |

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
