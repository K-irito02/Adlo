# 会话证据来源（Retro / 收尾排查）

> 供 `retro`、`root-cause-to-close` 与 `architecture-deepening` 使用。本机 harness 不保证保留可检索的消息转录，结论必须能由磁盘证据复核；**找不到转录不是阻塞项**。

## 可用来源（按可信度）

| 来源 | 路径 | 内容 | 生命周期 |
| --- | --- | --- | --- |
| 进度文件 | `docs/root-cause-to-close/YYYY-MM/progress-*.md`（根因排查 / 收尾）或 `docs/architecture/deepening/YYYY-MM/progress-*.md`（架构加深） | 决策、根因、命令与验证计数、P5/P6 结论 | 永久（入库） |
| 审查报告 | 进度文件同目录 `reviews/<progress-stem>/`（`docs/root-cause-to-close/...` 或 `docs/architecture/deepening/...`） | R1/R2 最终轮结论与「需修复项」 | 永久（入库） |
| Shell 工具输出 | `<OpenCode 数据根>/shell/<project-hash>/*.out`（本机实测实际路径 `%USERPROFILE%\.local\share\opencode\shell\<project-hash>\*.out`；旧托管 CLI 路径 `<Adlo 数据根>\harnesses\opencode\managed\<大版本>\data\opencode\shell\...` 可能是另一安装/旧会话） | 每次命令的原样输出（门禁计数、失败堆栈、探针 JSON）。该目录是项目级跨会话共享；`retro:summary` 把导出里的 shell tool 调用时间（完成 / 运行 / 创建）与 `.out` 一对一匹配（默认容差 1s，并受会话 `time.created` / `time.updated` 窗口约束），输出 `shellDir` 与 `shellMatch`（模式 / 命中数 / 候选数）；匹配不到时退化为 `mtime-since-fallback`，同 project-hash 并发会话很多时仍可能有极小概率按 mtime 混入 | 本机；被杀掉/中止的命令可能不落盘 |
| 门禁日志 | `$env:TEMP\adl-logs/<name>.log` + `<name>.json` | `check:all:log` / `release:build:log` 的完整输出与退出码；用 `wait:logged -- --name <name>` 读尾部，固定名重跑会归档上一轮到 `<name>.previous-<timestamp>/` | 临时 |
| 应用日志 | `<repo>/.adl-logs/`、`adlo/.adl-logs/`、`adlo/.run-logs/` | 运行时 ERROR / WARN（见日志协议） | 7 天内 |
| 发布态日志（安装版） | `<data-dir>/logs/`（如 `D:\Adlo-data\logs`：`debug-logs.txt` / `terminal-logs.txt` / `adl-server-logs.txt` / 按需性能遥测 `perf-logs-*.jsonl`） | 用户实际运行的应用；`<data-dir>` 从运行中的 sidecar 读：`Get-CimInstance Win32_Process -Filter "Name='adl-server.exe'"` 的 `CommandLine` 里 `--data-dir <root>`。`%APPDATA%\com.adlo.app` 只放 WebView2 profile 与配置，不是日志根（2026-12-13 实测） | 7 天内（`perf-logs` 在本地测试构建默认写入、dev 显式 opt-in 或手动 start 时写入 2h 滚动、保留约 24h；正式发布默认不新增；v0.1.7 旧文件不自动删除） |
| OpenCode server 日志 | `C:\Users\31432\.local\share\opencode\log\opencode.log`（本机实测；托管版从运行中 `opencode.exe` 的数据根确认） | OpenCode TUI 断连、server 重启、技能重扫；关键字：`event stream disconnected`、`event stream connected`、`skills rescanned`、`watcher stopped` / `watcher started`、`cli starting`。日志为 UTC 时间，单行可能含很长的 `sources=[...]`；用 `log:tail --grep <regex> --tail <n> --max-line-chars <n>`，不要整文件 read | 当前会话持续写入（本机 2026-12-15 实测约 52 MB） |
| 审查快照 | `.review-diffs/` | 当轮 diff / manifest / claims（文件名带 `r1` / `r2` 阶段） | P6 删除（报告已归档）；若目录在生成后消失，改用 `review-snapshot --out $env:TEMP\opencode\review-diffs-<phase>-rev<N>` 并在 gate/archive 传 `--dir`，记录现象，不重复覆盖证据 |

## 工作方式

1. 先读进度文件：事项、状态、根因、验证块、P5 台账、清理与提交记录都在那里。
2. 需要复核计数、失败原因或工具行为时，读对应的 shell 输出 / 门禁日志 / 应用日志，**不要凭记忆**。
3. 需要原始会话时，**首选仓库包装** `pnpm --dir adlo run retro:export`（默认读 `OPENCODE_SESSION_ID`，写到 `%TEMP%\opencode\retro-session-<id>.json`；会话 id 作为**位置参数**传 `-- <id>`，不是 `--session <id>`；不要把多个会话写到同一个共享 `--out` 路径，脚本遇另一会话文件会拒绝覆盖，确需覆盖加 `--force`），再跑 `pnpm --dir adlo run retro:summary -- <export-file>`；`opencode session export` 原始命令仅在包装不可用时兜底。**不要把 stdout 重定向到文件**（只会得到状态文本，不是 JSON）；先读脚本打印的实际文件路径，再跑 `pnpm --dir adlo run retro:summary -- <export-file>`。注意导出正文是 `[redacted:…]`，只能拿计数/时序；定性结论仍以进度文件、审查报告与命令输出为准。shell 命令频次与体积用 `pnpm --dir adlo run retro:summary -- <export-file> [--shell-dir "<OpenCode shell 目录>"]` 直接聚合 `.out` 首行（缺省或传入目录无匹配输出时自动回退到 `%USERPROFILE%\.local\share\opencode\shell\<project-hash>` 并输出 `shellDir` + `shellMatch` 的模式/命中数/候选数），不要自己写扫描脚本；该目录是**项目级跨会话共享**，脚本按导出里的 shell tool 调用时间（完成 / 运行 / 创建）一对一匹配 `.out`（默认容差 1s，同时受导出会话 `time.created` / `time.updated` 窗口约束），并行会话的输出不会混入；匹配不到时 `shellMatch.mode=mtime-since-fallback` 会明示退化，不要用未过滤的全量统计推断单会话行为。`codegraph_explore` 已是顶层直接工具，`codegraphCalls` 直接按工具名统计；不再把 `execute` 内不可见调用误报为 gap（旧 `codegraphGap` / `codegraphGapUnverifiable` 字段已移除）。`.opencode/opencode.json` 拒绝 `Out-File` 等写入 cmdlet，不要用它们落盘（`>` 重定向可用）。
3. 消息转录缺失时，用「进度文件 + 审查报告 + 命令输出」重建时间线；只存在于对话里的关键决定，补写进进度文件（唯一真源）。
4. 读真实已运行的 WebView2：先 `pnpm run dev:status` 确认 CDP 端口/owner，再用 `node adlo/scripts/cdp-eval.mjs --port <端口> --file <js>` 执行任意表达式/悬停/拖拽；读计算样式、主题或点击链路用 `node adlo/scripts/ui-probe.mjs --attach <端口>`（可选 `--eval-file` / `--eval-json` / `--eval-json-file`）。注意 `ui-probe --url` 的 spawn 模式每次用 `mkdtempSync("adl-ui-probe-")` 新建临时 profile，点击/存储状态不跨调用保留；交互抽检把点击与断言放进同一个 `--eval-json-file` 异步脚本，桌面用 `--attach` 复用同一脚本（模板见 [adlo-release 双端抽检探针](../../.agents/skills/adlo-release/references/dual-surface-probe.md)）。**浏览器预览冷启动**：先看 `dev:status` 的 `server=` 判断模式 — 需要应用壳完整挂载 / 真实 `app` 域 / `ui-probe` 自动化时用 `dev:preview`（预构建 adl-server）；`dev:browser` 无 adl-server，可能停在空壳 `<div class="adl-shell adl-ide"></div>`，仅适合纯前端静态检查。等应用挂载点要 `--wait-for "#app .adl-shell"` 或更高层的 `.adl-shell__body`，不要用固定 `--settle` 猜时间；固定等待会把空壳页面当成「应用没启动」。**ui-probe 端口**：spawn 模式默认自动挑空闲 CDP 端口（stderr 打印 `[ui-probe] using CDP port=<n>`）；显式 `--port` 被占用会直接报错；并行跑多个探针不要共用固定 9333（2026-12-17 实测并行 `--theme light|dark` 串台返回错误主题/几何；需要显式端口或 `--attach` 时每个进程分配不同端口）。不要为一次取证手写临时 CDP 脚本；需要触屏/媒体特性、截图或未封装的原始 CDP 时用 `--touch` / `--screenshot <path>` / `--cdp-json '<{method,params}>'`（或 `--cdp-file`）。强制 `:hover` / `:active` / `:focus-visible` 等没有真实指针入口的状态用 `--force-pseudo '<选择器>=hover,active'`（可重复，退出前自动恢复），读 `::before` / `::after` 时配合 `--pseudo`。注意 `(hover: none)/(pointer: coarse)` 只认 `Emulation.setTouchEmulationEnabled`，`Emulation.setEmulatedMedia` 的 `features` 对 hover/pointer 不生效（2026-12-11 实测）。
   - 正式构建（用户能复现、dev 复现不出的问题）：让用户设 `ADL_WEBVIEW_DEBUG_ALLOW_RELEASE=1` + `ADL_WEBVIEW_DEBUG_PORT=<port>` 后重启，端口同样固定本机回环，仅本次进程有效（默认关闭）。
   - 桌面壳的 stdout/stderr 由启动器 tee 到 `<仓库根>/.adl-logs/app-*.log`：PTY/渲染等只在 stdout 出现的行用它配合 `log-tail` 检索。
5. 引用日志/抓包前按脱敏红线处理（密钥、token → `<REDACTED>`），只摘承载信号的行。
6. 终端输出链路/长时性能退化：自动性能遥测在本地测试构建默认开启、dev 显式请求（`ADL_PERF_TELEMETRY=1` / `--perf-telemetry`）或手动 `window.__adlPerf.start()` 后写滚动 `perf-logs-*.jsonl`（正式发布编译期关闭；桌面 release 在 `<数据根>/logs/`、预览在 `<app dir>/.adl-logs/`），按 [auto-perf-telemetry-handoff.md](../performance/auto-perf-telemetry-handoff.md) 对齐时间线；旧版遗留文件不自动删除；手动入口 `window.__adlPerf`（发布版可用）保留，见 [v0.1.6-terminal-perf-test.md](../performance/v0.1.6-terminal-perf-test.md)；不要凭手感描述延迟。
7. OpenCode TUI 断连 / 重载 / 技能更新后异常：先查上表 OpenCode server 日志，按 UTC 时间定位 `event stream disconnected` / `skills rescanned` / `watcher stopped` 序列；`opencode.log` 很大且行内 `sources=[...]` 很长，必须用 `log-tail` 限 tail 与行长。

## 桌面专属问题（Tauri / WebView2）的 P0 取证

只在桌面端出现的症状（WebView2 焦点、可见性、尺寸、布局、原生窗口 / iframe 交互），P0 的紧反馈环先用真实桌面 dev 实例 + CDP 采集现场，再进入 P2：

1. 启动并确认实例：`pnpm --dir adlo run dev:tauri -- --log-mode multi`（或当前 `dev:tauri`）后用 `pnpm --dir adlo run dev:status` 确认前端端口与 CDP 端口归属。
2. 用 `cdp-eval.mjs` / `ui-probe.mjs --attach <端口>` 在触发前后读取并记录实际状态：`document.hidden`、`document.hasFocus()`、`window.innerWidth/innerHeight`、目标容器 `clientWidth/clientHeight` 与 rect、相关原生桥 API（如 `window.digitalLife.window.*`）返回值及真实事件。
3. 拖拽 / 最小化 / 最大化等 OS 级动作也在真实实例复现；jsdom / 单测模拟作为后续回归保护，不单独作为桌面根因证据。

实测反例（2026-12-16）：WebView2 最小化时 `document.hidden=false`、视口 `144×19`，CSS 最小尺寸把终端容器托到 `200×120`；WebView2 持有焦点时原生 `isFocused()` 可返回 `false`（见 [progress 事项 4](../root-cause-to-close/2026-12/progress-2026-12-16-100804.md)）。

**合成指针边界：** `cdp-eval` 的 `--drag-*` 与 `ui-probe` 的 `--hover` 通过 `Input.dispatchMouseEvent` 注入主 WebView，绕过 WebView2 原生子窗口的 OS 级命中；dev 实例上合成指针触发 `setPointerCapture` 后还可能立即 `lostpointercapture`。涉及子 WebView 遮挡 / 命中 / 拖拽（例如中区与右侧面板两侧浏览器 WebView 之间的面板接缝）时，CDP 只能证明布局、bounds、元素命中与计算样式；真实鼠标命中证据用 `pnpm run e2e`（`desktop-e2e-wdio`）或用户当「手」按编号步骤实测，不要用 CDP 拖拽结果宣布命中通过。

**主题取证竞态：** `ui-probe --theme` 已等待 CSS transition 结束，但 `--attach` 桌面窗口仍会与应用自身主题同步抢写 `data-theme`；亮暗 token 取证优先用 `dev:preview` spawn 模式，必要时在 `--attach` 下多次读取确认 computed 值稳定。

## 跨时段诊断的日志保留

默认日志模式会覆盖上一次会话；早间失败、晚间复查这类跨时段问题很容易丢失证据（2026-11-29 实测：早间安装失败，可用服务端日志最早只到 20:15）。需要保留重启前证据时，用 multi 模式启动：

```powershell
pnpm dev:tauri -- --log-mode multi
# 或分别设置：--terminal-log-mode multi --debug-log-mode multi
pnpm dev:preview -- --log-mode multi
```

- multi 会为每次启动生成独立文件；事后按 `LastWriteTime` 取对应时段。
- 只说“复现过”而没有对应日志，不算证据；先确认目标时段有独立日志文件，再开始诊断。
- 长期方案（是否把 dev 默认改为保留最近 N 次）需另行评估磁盘成本，不在本文默认约定内。

## 相关

- [agent-products.md](./agent-products.md) — 各 Agent 产品的 shell 拦截实况与新产品验证流程
- [domain.md](./domain.md) — 领域词表与 ADR 的读取约定
- [commands.md](../../.agents/rules/commands.md#测试命令) — 长门禁的正确执行方式（落盘后读 tail）
- 技能 `retro`、`root-cause-to-close`
