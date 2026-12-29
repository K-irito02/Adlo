---
description: Common commands quick reference, scripts entry points
globs: adlo/**
alwaysApply: false
---

# 常用命令

> 本文件命令默认在 `adlo/` 执行（`frontend/` 相对 `adlo/`）。在仓库根执行时改用 `pnpm --dir adlo/frontend ...` / `pnpm --dir adlo run ...`；**不确定 cwd 时**用根包装 `pnpm run adlo -- <adlo-script>`（或 `pnpm run adlo -- cargo ...`），它自动切到 `adlo/`。**执行基准按当前目录定死**：在 `adlo/` 内不再写 `pnpm --dir adlo` / `node adlo/scripts/...`，在仓库根不写 `pnpm --dir frontend`（两处叠加会解析成 `adlo/adlo` 或 `<root>/frontend` 而失败）。

## 开发命令（`adlo/`）

| 命令 | 用途 |
|------|------|
| `pnpm run dev` | 启动 Tauri 开发模式 |
| `pnpm run dev:browser` | 浏览器预览模式（只起 Vite、无 adl-server；仅适合不依赖后端 app 域的纯前端静态迭代，可能停在空壳） |
| `pnpm run dev:preview` | 浏览器预览 + 预构建 `adl-server`（应用壳可完整挂载；Agent `ui-probe` / 真实 `app` 域验证首选）；并行/临时验证加 `-- --ephemeral`：复制预构建 sidecar 到临时目录并使用临时 data dir，不占 `target/debug/adl-server.exe`、不污染持久 dev 数据 |
| `pnpm run dev:tauri` | Tauri 桌面应用 |
| `pnpm run dev:both` | 同时启动 Tauri + 浏览器 Vite 页（浏览器侧无 `VITE_ADL_SERVER_URL`，仅 preview/mock 回退；真实双端验证用 `dev:tauri` 与 `dev:preview` 分开跑） |
| `pnpm run dev:status` | 列出本机各工作树实例（端口 / 令牌 / PID / 后端）与 CDP 归属；本实例按 marker 的 cdpPort/port/instanceSuffix 识别（自定义 `ADL_INSTANCE_ID` 实例也能正确标注） |
| `pnpm run dev:stop` | 停止本工作树的 dev 实例，释放 `target/debug` 构建产物锁 |
| `pnpm run demo:heavy:start\|refresh\|stop` | 重型差异演示：`start` 从 HEAD 生成演示 lockfile，`refresh` 在 pnpm 自动修复后重新应用，`stop` 还原；只改 `adlo/pnpm-lock.yaml`，非演示改动时拒绝覆盖 |
| `pnpm run prototype:serve` / `prototype:stop` | 起/停原型静态服务（根目录 `adlo/frontend/`；端口按工作树派生：主工作树 5200，`slot-N` → 5200+N，被占硬失败不放宽，`ADL_PROTOTYPE_PORT` 可覆盖）；运行登记写 `adlo/.adl-instance/prototype-server.json`，`dev:status` 显示、`dev:stop` 一并停止 |
| `pnpm run worktree:env` | 输出并行开发所需的 `[ENV]` 快照（分支 / base / dirty / instance / hooks / graph / 会话占用）；他人**非 stale** 的 active claim 阻塞（退出码 2），stale claim（注册表 mtime ≥ 24h）只打印 NOTE 不阻塞；加 `-- --all` 追加 `[WORKTREES]` 全仓对照表（含 `skills` 对齐状态列，漂移时提示 `skills:worktrees:sync`） |
| `pnpm run local-worktrees:sync -- [--check] [--only <id,…>]` | 按显式清单在本地工作树间对齐 `docs/roadmap`、`docs/maoxiong-vpn`、`references/ghostty`、`references/bklit-ui` 及有必要对齐的既有日期记忆；参考资料保持忽略。已对齐的工作树不覆写；`--check` 只读，新目录的策略先由用户决定，见 [local-worktrees.md](../../docs/development/local-worktrees.md) |
| `pnpm run worktree:align -- main slot-1 slot-2 [--verify]` | 串行 `merge --ff-only` 对齐分支并同步技能副本；成功后自动收口各对齐分支的活动会话（slot → `merged`、main → `done`）；`--verify` 在主工作树跑 `check:repo`，完整输出落盘到 `%TEMP%/adl-logs/worktree-align-verify.log`，失败时只回显末 40 行与日志路径 |
| `pnpm run worktree:merge -- main slot-1 slot-2 --message-file <file>` | 把分叉槽位分支按参数顺序合并进主工作树分支：可快进用 `--ff-only`，分叉用 `--no-ff --no-commit` + `docs:index`/`check:repo` 预提交门禁再提交，合并提交上先同步本地技能/规划副本（`skills:worktrees:sync` / `local-docs:sync`）再跑 `check:all`（`-- --skip-check-all` 跳过），最后调用 `worktree:align` 对齐并同步技能副本；长门禁日志落盘 `%TEMP%/adl-logs/worktree-merge-*.log` 并只回显末 30 行；冲突时停在未提交状态并打印处置命令 |
| `pnpm run worktree:disk` | 跨工作树磁盘报告（target / debug / release / `.adl-instance` / node_modules / 上次清理时间 / 会话占用）；报告默认只扫描 `target/`，`node_modules` / `.adl-instance` 仅在 `-- --include-node-modules` / `-- --include-instance-state` 时测量（未测量显示 `—`）；`-- --only <branch,…> --clean` 点名清产物（默认只删 `target/`，依赖与 dev 状态为 opt-in；locked dev image 或他人非 stale active claim 跳过，stale claim 只打印 NOTE 并被忽略；`-- --force` 仅在用户明确批准后使用）；`-- --dry-run` 不扫描大小、只打印待删目录名；其余开关与跳过规则见 `-- --help` |
| `pnpm run scripts:format:files -- <files…>` | 定向 Prettier 格式化 `adlo/scripts` / `frontend` 下的脚本路径（全量用 `scripts:format`；`check:repo` 走 `scripts:format:check`） |
| `pnpm run worktree:sessions` | 会话注册表巡检；`-- --reap` 把 stale `active`（默认阈值 24h，与注册表 stale 一致）改为 `paused`，并顺带 `--purge` 删除 30 天前的已关闭条目（`--older-than` / `--purge-after` 调阈值，`--dry-run` 预览；人类运行） |
| `pnpm run worktree:session -- claim <name>` | 在 slot 提交代码前登记会话；`claim` / `check` 只把非 stale 的 active claim 视为阻塞，stale 只打印 NOTE；pre-commit 的 `check` 会拒绝「有代码改动但无登记」的提交（main 与 docs-only 豁免）；`auto-close` 自动收口当前工作树分支的活动会话（post-commit / 对齐 / 推送后自动触发） |
| `pnpm run push:both -- <branch…>` | 一次推 `origin` + `gitee`；第二个远程跳过重复 pre-push（同一批 SHA 已过门禁），结束用 `ls-remote` 校验两端 SHA；成功后自动收口已推送目标分支的活动会话；默认等 main 的 GitHub CI 结束（`--no-watch-ci` 跳过） |
| `pnpm run build` | 构建所有包 |
| `pnpm run start` | 启动已构建应用 |
| `pnpm run notices:generate` | 重新生成「关于 → 第三方声明」的全量依赖许可清单（离线加 `-- --offline`；缺元数据默认拒绝写盘，`-- --allow-partial` 显式放行） |
| `pnpm run notices:check` | 离线校验生成物与锁文件是否一致（`release:build` 前、`check:changed` 检测到依赖清单 / 锁文件变化时自动执行） |
| `pnpm run notices:inspect` | 第三方声明体检：同包重复正文、未覆盖的声明 id、`textSource` 分布；加 `-- --package <name>` 看单包明细（只读，不写盘） |

> **升级 pnpm / 包管理器版本**：按 [toolchain-upgrades.md](../../docs/development/toolchain-upgrades.md) 清单同步两处 `packageManager`、锁文件、第三方声明、规则镜像与 worktree deps 兼容测试；查版本变更走官方 blog（该文档列了可用 URL）。

> `cargo check/build/clippy` 报 `PermissionDenied` 时，先 `pnpm run dev:stop`：桌面实例会锁住 `target/debug/adlo.exe` 与 `adl-server.exe`。

> **文件枚举与输出**：列文件用 `glob` / `git ls-files`，列**一个目录**用 `read <dir>`（一层，`.release/` 这类 gitignored 目录也看得到——`glob` 只覆盖未忽略路径）；不要在仓库根做无界 `Get-ChildItem -Recurse`，必须递归时加 `-Depth` 或限定目录。不要用 `Get-ChildItem | Format-Table` / `Select-Object Name,Length,LastWriteTime` 打印大目录（35 次可累计输出 ~2 MB）；需要计数只打印总数，需要清单用 `Get-ChildItem -Name`、`read <dir>` 或 `glob`。受跟踪文本用 `read`，不要用 `Get-Content`（GBK 控制台会把 UTF-8 中文打乱）；长命令输出按上方「长门禁」落盘后读 tail。

> **临时服务 / 测试夹具**：在 OpenCode shell 下，detached `Start-Process` 派生的子进程会在调用结束后被回收（长驻 dev 服务请用 shell 后台模式，见下方长驻条目）；其它 harness 用 `Start-Process -PassThru` 记录 PID 并确认存活，结束显式 `Stop-Process -Id <pid>`；不要用没有停止路径的长 background 等待超时。端口固定、数据目录用临时目录，结束前确认端口已释放。**只停自己启动的 PID**：禁止按进程名 / 参数（如 `CommandLine -like '*--port*'`）过滤 `Stop-Process`——同机的同名进程可能是用户正在使用的应用后端（2026-12-13 实测误杀了 `D:\Adlo\adl-server.exe`，用户端出现 `Network error: Failed to fetch`）。`serve:server` 启动后把 PID 写入 `<data-dir>/adl-server.pid`，停止用 `--stop --data-dir <dir>`。

## 双端验证命令

| 命令 | 用途 |
|------|------|
| `pnpm run dev:tauri` + `pnpm run dev:preview`（分开执行） | 真实双端一致性验证：桌面用 `dev:tauri`，浏览器用 `dev:preview`（完整 `app` 域）；先停一个再起另一个以免抢占 5173 端口 |
| `pnpm run dev:both` | 同时起 Tauri 与浏览器 Vite 页方便并排看样式；浏览器页只有 preview/mock 回退，不能代替真实双端验证 |

**推荐工作流：**
1. 开发阶段：先用 `pnpm run dev:browser` 做不依赖后端 `app` 域的纯前端静态迭代；需要应用壳完整挂载、真实 `app` 域或 `ui-probe` 自动化取证时用 `pnpm run dev:preview`（先起预构建 `adl-server`；`dev:browser` 无 `adl-server` 时可能只剩空壳 `<div class="adl-shell adl-ide"></div>`）
2. 验证阶段：Tauri 桌面用 `dev:tauri` 验，浏览器用 `dev:preview` 验（`dev:stop` 后切换，或浏览器换空闲 `--port`）；`dev:both` 只适合看两窗口样式，浏览器侧不是完整应用

> **启动前先查实例（Agent 自动化验证 P3 必做）**：跑 `dev:preview` / `dev:browser` / `playwright-cli` 前先执行 `pnpm run dev:status`。
> 本工作树已有运行实例（含用户手动启动的 `dev:tauri`）时：优先复用其 URL；需要重启先征得用户同意。
> **禁止并行起第二个 adl-server**——同一数据目录会 `database is locked`。
> `pnpm run dev:stop` 会按工作树路径终止 `adlo.exe` / `adl-server.exe`，用户正在测试的窗口会被一并关闭；执行前先确认实例归属。
> **长驻 dev server 的启动方式**：`dev:tauri` / `dev:preview` 会持续运行；用 OpenCode shell 启动时用 shell 工具的后台模式（`background`）或给足够长 timeout，不要用 detached `Start-Process`（OpenCode shell 在前台命令退出后会回收派生子进程，2026-12-17 实测 `Start-Process pnpm.cmd run dev:browser` 打印 ready 后进程随即消失）；其它 harness 若用 `Start-Process` 后由 `dev:stop` 收尾，先用 `dev:status` 确认进程存活。别让默认 2 分钟超时把启动器与已构建的 app 一起杀掉（2026-12-11 实测 Exit 143 后窗口消失）。非交互 Agent 调用时把 stdout 重定向到 `$env:TEMP` 日志或后台运行，只读关键启动行（`[adl-run] url=` / 端口 / token），不要实时打印长驻 dev 输出。
> **OpenCode 后台超时硬事实（2026-12-19 实测）**：`background: true` 若同时传显式 `timeout`，到点仍会终止子进程（Exit 143，窗口/启动器被一并回收）；长驻服务不要传显式 timeout（或走统一 log+PID 脚本并显式 stop），不要用 `timeout=600000` 等大值赌用户会在超时前完成。
> **目录基准（防 `ENOENT adlo/adlo`）**：在 `adlo/` 内直接 `pnpm run dev:stop` / `pnpm run dev:status` / `pnpm run prototype:stop`，不要在 `adlo/` 里重复 `--dir adlo`；在仓库根才写 `pnpm --dir adlo run dev:stop`。误用会报 `adlo/adlo` ENOENT 并遗留占用 `target/debug` 的实例；先按 pid 清理并 `dev:status` 确认归属。
> **sidecar 瞬时锁**：`build-stage-sidecar.ps1` 会对 `target\debug\adl-server.exe` 的占用做短退避重试；连试仍失败才按「实例占用」处理（`dev:stop` 前先确认归属）。

## 开发阶段日志 CLI 覆盖（session-only）

在启动命令后用 `--` 透传日志 flag，可在本次运行中覆盖「日志级别 / 终端日志模式 / 调试日志模式」，**不写回 `config.json`**：

```powershell
pnpm dev:tauri   -- --log-level trace --terminal-log-mode multi --debug-log-mode append
pnpm dev:browser -- --log-level debug
pnpm dev:preview -- --log-mode multi          # 兼容简写：同时设两个模式
```

| flag | 环境变量 | 取值 |
|------|----------|------|
| `--log-level` | `ADL_LOG_LEVEL` | `error` / `warn` / `info` / `debug` / `trace` |
| `--terminal-log-mode` | `ADL_TERMINAL_LOG_MODE` | `overwrite` / `append` / `multi` |
| `--debug-log-mode` | `ADL_DEBUG_LOG_MODE` | `overwrite` / `append` / `multi` |
| `--log-mode` | `ADL_CLI_LOG_MODE` | 同时设终端与调试 |
| `--perf-telemetry`（无值） | `ADL_PERF_TELEMETRY=1` | 本地测试构建默认开启自动性能遥测；dev 显式开启（正式发布无能力；不取值） |

- 优先级：CLI flag > `ADL_*` env > `config.json` > 默认；另有 `RUST_LOG` 为**硬顶**（设了就掐住两层，CLI 也顶不开；调高前先 unset）
- **传递通道只有 env**：flag 由启动脚本转成 `ADL_*` 环境变量（`cargo tauri dev` 会把 `--` 之后的参数当成 cargo 参数而报错，不依赖 argv 透传）
- `--perf-telemetry` 对应 Rust `adl_logging::perf_telemetry::apply_cli_args`（与带值日志 flag 的 `LogOverrides::from_cli_args` 分开定义）；自动性能遥测在本地测试构建默认开启、dev 默认关闭需显式请求，正式发布构建编译期无能力（ADR 0056 / ADR 0060）
- 运行期同步：桌面 UI 改设置 → 壳生效并落盘 + 推送 adl-server `/app/log-settings`（仅运行时）；浏览器模式经 `/app/preferences`（含落盘）
- 会话覆盖锁定：CLI/env 锁定的字段，UI 改后运行期保持 CLI 值、仅落盘（下次启动生效），前端弹"下次启动生效"提示；落盘失败回滚运行期
- `--log-level` 控制 stdout；**文件层下限恒为 `debug`**（可调高到 trace，不会低于 debug）
- 启动自证行：`[ADL-LOG] logger ready level=… prefix=…` / `[ADL-CLI] … (session override, not persisted)`
- 日志文件按进程分离：shell → `terminal-logs*.txt`，adl-server → `adl-server-logs*.txt`
- 浏览器模式（`dev:browser`，无 adl-server）下 `--log-level` / `--terminal-log-mode` 无后端可作用；应用壳可能无法完整挂载，需真实 `app` 域 / 完整后端日志请用 `dev:preview` / `dev:tauri`；`dev:both` 的浏览器页同样没有注入 backend URL，只适合看桌面日志
- adl-server 不可达时 `app` 域**失败即失败**（不再回退 mock，以错误卡呈现）；若页面日志出现兜底地址 `127.0.0.1:61234`，说明该页面来自**未注入 `VITE_ADL_SERVER_URL` 的 Vite 实例**（请打开启动脚本打印的那个地址）

### 日志检索（`log:tail`）

`pnpm run log:tail -- --file <abs> [--grep <regex>] [--tail <n>] [--max-line-chars <n>]`

- 适用于 `.adl-logs/`、`%TEMP%` 下的重定向日志以及任意 UTF-8 文本日志；读取末尾或按关键词过滤一律用它或 `read` / `grep` 工具，不要用 `Get-Content` / `Select-String`（会被拦截且可能乱码）。
- `--grep` 支持**前导** `(?i)` 表示大小写不敏感（只识别最前面的 `(?i)`，其它内联 flag 不支持）；其余按 JS 正则字面量书写，圆括号直接写，不要按 shell 习惯转义成 `\\(`（会报 `Invalid group`/`Unterminated group`），字面括号用 `[(]`。
- 输出每行带 `行号: ` 前缀（如 `3676: 2026-12-01T…`），按裸行做 `grep -o | paste` 聚合会错位；聚合统计先 `--tail <n>` 限窗，再用**同一行内**的锚点字段（`session_id=`、`bytes=`）配对。
- 被 `--grep` 过滤后仍然很长时加 `--max-line-chars`（超长行默认只留头尾），别把整段 PTY 输出灌进上下文。
- `.adl-logs/` 虽在 `.gitignore` 里，**给绝对路径时 `grep` / `read` 都能读**（实测）：纯关键词 + 要行号上下文时直接用 `grep`，比串管道快；需要按时间窗切片或单行原样（含 `session_id=`/`bytes=` 这类字段）时再用 `log:tail`。

## 调试与取证入口

以下命令在 `adlo/` 下执行（原先列在 `adlo/AGENTS.md`，移到这里保持单一真源）。

| 功能       | 说明                                                                                             |
| ---------- | ------------------------------------------------------------------------------------------------ |
| 日志收起器 | `frontend/src/app/utils/debugLogCollector.ts`，拦截所有 console 输出，自动收起存储               |
| 导出 API   | 控制台 / Agent 读取 `window.__dlDebugLogs` / `window.__exportDebugLogs`（界面不提供复制按钮）    |
| 自动写入   | `.adl-logs/`（debug 构建）；Tauri 桌面壳 `debug-logs*.txt`、浏览器模式 `debug-logs-browser*.txt` |
| 后端命令   | `src-tauri/src/commands/app.rs` → `write_debug_logs_to_project`                                  |
| 日志检索   | `pnpm run log:tail -- --file <path> --grep <regex> [--tail 80] [--max-line-chars 800]`（UTF-8 安全；适用于 `.adl-logs/` 与 `%TEMP%` 重定向日志；`--grep` 支持前导 `(?i)`，只识别最前面的该前缀；超长行默认保留头尾并截断，替代被禁的 `Select-String` / `Get-Content`） |
| 持久化状态 | `node scripts/read-webview-state.mjs --identifier <id> --key <localStorage 键>`（只读解码 WebView2 localStorage；落点见 [storage-locations.md](../../docs/architecture/current/storage.md)） |
| 渲染取证   | `ADL_WEBVIEW_DEBUG_PORT=9333 pnpm dev:tauri` → CDP（`/json/list`、`Page.captureScreenshot`、`Runtime.evaluate`；外部 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` 会被覆盖）。正式版默认关；让用户复现时加 `ADL_WEBVIEW_DEBUG_ALLOW_RELEASE=1` 并设同端口后重启。终端专题见 [terminal.md](../../docs/architecture/current/terminal.md#调试与性能) |
| 驱动已运行窗口 | `node scripts/cdp-eval.mjs --port <cdp> --file <js>`（支持 async IIFE/await，可在同一文件里做完「改尺寸 → 等 → 读状态」；另有 `--expr` / `--hover` / `--drag-*`）。复现或驱动已运行实例时用它，不要自建 CDP 客户端；脚本会校验页面归属，连到别的工作树页面默认拒绝（确需跨工作树用 `--allow-foreign`） |
| 计算样式/主题 | `node scripts/ui-probe.mjs --url <预览地址> --selector <css> --props <属性>`（亮暗两套；见 `.agents/rules/desktop-ui-verification.md`） |
| CDP 归属   | **连 CDP 前先跑 `pnpm run dev:status`**：它列出每个 CDP 端口的 `owner`（`(main)` / `slot-N` / 自定义实例 suffix）与页面 URL。端口按工作树派生（主工作树 9333，slot-N → 9333+N），显式设 `ADL_WEBVIEW_DEBUG_PORT` 会原样透传并写入实例 marker（不再被派生值覆盖）；探到别的工作树会表现为「插件清单为空」「标签页不存在」这类假象。主工作树与运行中的安装版共用 `%APPDATA%\com.adlo.app` WebView2 profile 时 CDP 可能不监听：桌面验证请成对设 `ADL_INSTANCE_ID=<临时名>` + `ADL_WEBVIEW_DEBUG_PORT=<空闲端口>` 隔离（自定义实例未显式设 CDP 端口时启动器会自动从 9333 起挑空闲端口） |
| 网络预检   | `pnpm run probe:net`（长操作前确认 Gitee/GitHub 的 API 与 git 端点可达） |
| 剪贴板 E2E | `pnpm run test:clipboard-e2e`（会写系统剪贴板，手工触发；断言 `clip.exe` ×N 全部入库） |
| 浏览器后端 | `frontend/dev/previewWorkspaceService/`（`logging.ts` → `writeDebugLogs`）                       |

**优先级**：调试日志收起器是最高优先级的调试手段，遇到 UI/交互问题时优先使用。详见 [仓库根 AGENTS.md](../../AGENTS.md#问题排查与调试)。

## 测试命令

| 命令 | 用途 |
|------|------|
| `pnpm --dir frontend run test` | 前端单元/组件测试（Vitest，jsdom 环境） |
| `pnpm --dir frontend run test:watch` | 前端测试 watch 模式（开发时使用） |
| `pnpm --dir frontend run test:one -- <文件…>` | 定向跑指定测试文件；固定 `--reporter=dot --silent=passed-only`，避免刷屏与 ANSI 噪声 |
| `pnpm --dir frontend run test:mutation -- --file <源码> --find <原文本> --with <替换文本> --test <用例文件> [--test-name <标题>] [--expect-green]` | **删除性推演自动化**：施加变更 → 跑该用例 → 断言变红 → 源码在 finally 中还原。退出码 0 表示符合预期；`--expect-green` 反向验证「该变更不应影响此用例」。参数用 `--with` 而非 `--replace`：后者会被 OpenCode 的 `*-replace*` shell deny 规则拦截 |
| `pnpm --dir frontend run coverage` | 前端覆盖率收集 |
| `pnpm --dir frontend run typecheck` | 前端类型检查 |
| `pnpm --dir frontend run typecheck:dev` | 前端 dev 工具链类型检查（CI 门禁） |
| `pnpm --dir frontend run lint` | 前端 Lint 检查（**修复用 `lint:changed:fix`，只改本轮改动文件，同步跑 eslint --fix + prettier --write + 注释断言门禁**；仓库级 `lint:fix` 仅用于显式全量清理，会改写无关配置） |
| `pnpm --dir frontend run format:check` | 前端格式检查（修复用 `format`；`format` 带 `--log-level warn`，只报异常不逐文件刷屏） |
| `pnpm --dir frontend run check:i18n` | 前端 i18n 覆盖检查（CI 门禁） |
| `pnpm --dir frontend run check:changed` | 受影响范围门禁：按 `changed-gate-plan.mjs` 的类别门控只跑与 ts/css/docs/rust/mjs 改动相关的检查（与 pre-commit 同一分类器）；前端 + 自动带 Rust 受影响 crate 的 fmt/clippy/test，`--base` 透传全部 diff 门禁 |
| `pnpm --dir frontend run check:changed -- --tests-only` | 仅零问题候选轮（准备进 R2 / 退出 P4）使用；中间 rev 只跑定向 `test:one -- <files>`，不要每轮跑全量 related 测试 |
| `pnpm run check:review` | 审查修复轮：静态项 + Rust fmt/clippy + 新 Rust pub 文档（不跑 vitest / cargo test），默认 `--base merge-base`，提交后也能覆盖（等价于 `pnpm --dir frontend run check:review`） |
| `pnpm run check:round` | 审查循环的每轮入口（`check:review` 的语义别名）：修完只跑静态项 + 定向 `test:one`；完整 `check:changed` 留到两轴零问题后的最终确认 |
| `pnpm run check:review:since -- --since-state <state.json>`（或 `-- --base <sha>`） | 审查后续 rev 的增量静态门禁：只覆盖上一快照以来的改动；`state-<phase>-rev<N>.json` 由上一份 `review:snapshot` 生成并打印命令（未提交 P4 推荐 `--since-state`；已提交迭代可用 `--base <last-rev-sha>`）；退出 P4 前仍跑完整 `check:changed` |
| `pnpm run check:source-assertions` | 源码字符串断言必须命中调用/消费位置；只命中 `import` / `interface` 或 `toMatch` 使用跨行通配（`[\s\S]` / `s`）时视为失效风险（`check:changed` / pre-commit / `check:repo` 自动执行） |
| `pnpm run check:static` | 前端静态门禁全套（lint / typecheck / i18n / glossary / dead-code / gen:check；等价于 `pnpm --dir frontend run check:static`） |
| `pnpm run check:fast` | 秒级前置（changed-scope）：注释断言 + Rune 动态 `text()`（`check-rune-i18n`）+ Rust `allow(dead_code)` 理由（`check-rust-dead-code`）+ vendored 源码补丁登记（`check-vendored-pristine`）+ 死代码（含类型重导出/测试文件/既有死导出）+ 新 Rust `pub` 文档 + 脚本 lint；写完注释/新导出先跑它，再跑 `check:review` / 定向测试 |
| `pnpm --dir frontend run check:slice` | 未提交的修复循环只查本轮改动（= `check:changed --base HEAD --skip-tests`）；已提交/checkpoint 后用 `check:review` 或 `check:changed --base merge-base`（base=HEAD 且工作区无改动会直接失败） |
| `pnpm run check:comment-claims` | 新增代码注释里的绝对/计数断言（`唯一`/`总是`/`只此一处`/`完全一致`/`同尺寸`/`最多 N 行`…）；测试文件软词、hedge 前缀与普通「统一格式」搭配不误报；行尾 `claim-allow: <证据>` 放行，`check:changed` 与 `lint:changed:fix` 自动执行 |
| `pnpm run check:rune-i18n -- --base <ref>` | Rune UI 新增的 `text(...)` 只接受字符串字面量；动态数据/错误/路径/模板用 `raw_text` + `i18n::tr*` 前缀，纯静态模板在调用行或上一行加 `// i18n-allow: <理由>`；`check:fast` / `check:changed` / pre-commit 自动执行 |
| `pnpm run check:rust-dead-code -- --base <ref>` | 新增/修改的 Rust 无条件 `#[allow(dead_code)]` / `#![allow(dead_code)]` 必须带 `// dead-code-allow: <理由>`；条件编译 `#[cfg_attr(..., allow(dead_code))]` 豁免；`check:fast` / `check:changed` / pre-commit 自动执行 |
| `pnpm run check:ui-manual` | `docs/operations/ui-manual/**` 里的 CSS 选择器必须仍存在于样式表（29 个手册文件，`check:repo` 自动执行）。脚本真名 `adlo/scripts/check-ui-manual-selectors.mjs` |
| `pnpm run check:ui-evidence -- --base merge-base` | CSS 改动证据门禁：diff 含 `frontend/src/**/*.css`（排除 generated vendor）时，变更的进度文件必须含 `ui-probe` / `getComputedStyle` 证据，或有 `ui-evidence-allow: <理由>`；`check:changed` 在 CSS 改动时自动执行。脚本真名 `adlo/scripts/check-ui-evidence.mjs` |
| `pnpm run check:css-guard-tests` | CSS 守卫测试静态约束：读 `.css` 的 `styles/**/*.test.ts` 与 `*.css.test.ts` 必须声明 `@vitest-environment`、引用 `styles/testing/cssRules.ts` 且不得本地重定义其导出的提取器；`check:repo` / pre-commit / `check:changed` 自动执行 |
| `pnpm run check:rust-platform-cfg` | 私有顶层 Rust helper 只被 `#[cfg(windows)]` / `#[cfg(test)]`（或等价 cfg）区域调用时必须自带匹配的 `#[cfg(...)]`；跟踪任意缩进层级的嵌套 cfg 块（如函数体内的 `#[cfg(windows)] { ... }`）；`check:repo` / pre-commit / `check:changed` 自动执行 |
| `pnpm run check:rust-pub-docs -- --base <ref>` | 本次新增的 Rust `pub` 条目必须带 `///` 文档说明领域/消费方；pre-commit、`check:review`、`check:changed` 与 `check:repo` 自动执行 |
| `pnpm run check:glossary` | `GLOSSARY.md` 结构 + 术语定义里不得出现实现细节/路径 token/强调记号（`check:repo` 自动执行） |
| `pnpm run review:snapshot -- --rev <N> [--scopes <json>]` | P4 审查快照：每文件 diff + manifest + claims + `state-<phase>-rev<N>.json`；省略 `--base` 时工作区有未提交改动自动按 HEAD（只审本轮未提交差异，提交后/需含分支提交时显式传 `--base`），干净工作区才回落 merge-base；`--scopes` 生成 scope 归属；省略时若有既有 scopes 文件复用，否则使用内置默认 scope 预设 |
| `pnpm run review:red-proof -- --test <test-file> (--revert <source-file> \| --revert-hunk <file>:<hunk\|start-end>)` 或 `-- --from-tests-ack <tests-ack-r1-revN.md>` | 删除性推演：在隔离临时副本中回退选中源文件/差异 hunk 后跑单用例（前端 vitest / `adlo/scripts` Node 测试 / Rust `adlo/crates`、`adlo/src-tauri` 的 cargo test），要求真实失败断言（RED）；`--from-tests-ack` 批量跑 ack 内全部用例，默认按同目录 manifest scope 自动回退同语言非测试源文件（Rust 内联测试与生产代码同文件时需显式 `--revert-hunk`；base 取 state JSON），也可用 `--revert`/`--revert-hunk` 覆盖；不改活工作树、输出实际回退行范围 |
| `node adlo/scripts/cleanup-retro-artifacts.mjs [--apply]`（workdir 仓库根） | P6 清理：干跑/执行两处 `.adl-logs` 超龄与 `debug-logs*`、保留最新 `adl-server-logs*.txt`、根 `test-artifacts` 超 3 天、`.playwright-cli/`；可选 `--temp-dir` + `--temp-prefix` 清本会话 Temp 产物 |
| 多候选分支的设计审查 | 提示词先给 `git diff --stat <base>...HEAD` + 候选→提交/文件表，或直接用上面的 `--scopes` 派生范围 | 大 diff 上子代理会自行重建范围并漏掉部分提交（2026-12-15 retro）；不要把 20+ 提交的 diff 丢给子代理让它自己找边界 |
| `pnpm run review:report -- create <path> --scope <s> --phase <r1\|r2> --rev <N>` | 建审查报告骨架（子代理只在骨架上填空）；`-- check <path>` 校验物证 |
| `pnpm run check:review-gate -- --phase <r1\|r2\|exit\|p6>` | P4 顺序门控：`r2` = R1 各 scope 零问题且**快照未过期**；`exit` = R1+R2 都零；`p6` = 报告已归档 |
| `pnpm run review:archive -- --progress <progress.md> [--cleanup]` | 归档最后一轮报告并校验格式；`--cleanup` 顺带删 `.review-diffs/` |
| `pnpm run agents:mirror` | 把 `.agents/rules` 同步到 `.opencode/rules` / `.trae/rules`（合并冲突时只改 `.agents` 源，再跑本命令） |
| `pnpm run check:script-lint` | dev 脚本重复 `case` / 重复对象键检查（`adlo/scripts` 不在前端 ESLint 范围；pre-commit 与 `check:repo` 自动执行） |
| `pnpm run cargo:test` | Rust 全量测试（内部先 `stage:sidecar`；裸 `cargo test --workspace` 需先 staging） |
| `cargo test -p <crate>` | Rust 指定 crate 测试 |
| `cargo test -p <crate> <test_name>` | Rust 按名称过滤测试（限定 crate，避免编译壳层） |
| `target/debug/adl-server --print-env --data-dir <临时目录>` | 初始化环境依赖 PATH 后打印 `ADL_ENV_JSON={path,pathDirs}` 并退出（诊断 PATH 注入） |
| `pnpm --dir adlo run serve:server -- --data-dir <数据根> --port 0` | 用**真实数据根**起 `adl-server`（打印 `url=` 与 `pid=`，并写 `<数据根>/adl-server.pid`）；停止用 `--stop --data-dir <数据根>`，前台 `Ctrl+C` 同样可退出 |
| 搬目录 / 改仓库名 | 先关应用与占用该目录的终端、停 codegraph，再按 [改名踩坑记录](../../docs/knowledge-base/toolchain/project-rename-and-hosted-path-detection-2026-11-05.md) 清扫 `target/debug/build/*/output` 里的旧绝对路径 |
| `pnpm run e2e:build` | 构建桌面 E2E 调试产物（内部先 `stage:sidecar`；`--features e2e`，**不要**换 release 构建） |
| `pnpm run e2e` | 桌面 E2E 全量冒烟（真实 Tauri 窗口，整轮 ~15s） |
| `pnpm run e2e:typecheck` | e2e 包 TypeScript 检查（pre-push 自动执行） |
| `pnpm --dir e2e run test:smoke` | 只跑 `specs/smoke.spec.ts` |

**桌面 E2E（opt-in）**：需 `pnpm install`（`e2e` 为独立 workspace 包）且端口 4445 空闲；**不进** `check:all`，仅在桌面-only 改动或用户要求时跑。排障与用例规则见技能 `desktop-e2e-wdio`。

> **前端测试入口**：一律走 `test` / `test:one` / `scripts/run-vitest.mjs`。直接调用 `vitest` 会受 Node 全局 `localStorage`（webstorage）影子覆盖 jsdom 的影响，产生与改动无关的假失败。

> **文档-only 收尾**：最后一次含测试的代码门禁通过后，如果只改了 `docs/**`、`GLOSSARY.md`、ADR、治理文档、进度文件或原型，不需要为纯文档改动重跑 vitest：`check:changed` 记录最近一次含测试完整通过的非文档代码摘要（`<adlo>/.adl-instance/check-changed-tests.json`），相对 base 的代码摘要未变时自动跳过 vitest 与 Rust 测试，仍跑静态/文档检查；也可显式 `pnpm --dir frontend run check:changed --skip-tests`。在进度文件记录上一轮含测试门禁的时间或提交。**未提交的单个文档改动**用 `pnpm --dir frontend run check:slice`（`--base HEAD --skip-tests`，只覆盖本轮）；不要用 merge-base 把整条分支的 Rust/静态项重算一遍，那是提交后收尾的口径。

### 桌面壳诊断（Windows 系统集成）

| 命令 | 用途 |
|------|------|
| `cargo run -p adlo --example smtc-probe` | 打印当前 Windows 媒体会话的 AUMID/标题与顶层窗口 AUMID（系统媒体卡片排查：会话是否存在、窗口身份是否写入）；需先起桌面实例并有媒体播放/暂停 |

> **长门禁的输出**：`check:changed` / `check:repo` 是分阶段打印的，但**管道 `| Select-Object -Last N` 会缓冲到进程退出**，看起来像挂起。优先用 `:log` 包装（`check:repo:log` / `check:all:log` / `run:logged`）再 `wait:logged` 读取；确需手写重定向时只用 `... > $env:TEMP\<name>.log 2>&1`（或后台运行）后读 tail，PowerShell `>` 落盘后交给 `log:tail` 可能因编码出现中文乱码，遇乱码改用 `:log` 包装或 `read`/`grep` 工具；需要实时观察时不要接管道。

> **大提交 / 大合并**：文件数很多时加 `--quiet`（如 `git commit --quiet`、`git merge --ff-only --quiet`）；摘要用 `git show --shortstat --oneline -1`，避免数千行 `create mode` 淹没工具回显。

### 受影响测试优先执行

日常开发中无需执行全量测试，优先运行受影响的测试：

```powershell
# Rust — 仅指定 crate
cargo test -p adl-server

# Rust — 仅指定集成测试文件
cargo test -p adl-server --test workspace_all

# Rust — 模糊匹配测试名称（限定 crate，避免编译壳层）
cargo test -p adl-server reference_list

# 前端 — 仅指定测试文件（紧凑输出，避免 ANSI/中文刷屏）
pnpm --dir frontend run test:one -- src/app/features/browser

# 前端 — watch 模式（开发时）
pnpm --dir frontend run test:watch
```

### 门禁调用策略（省时）

```powershell
# 新增/修改注释后先跑秒级检查（注释断言 + 死代码 + Rust pub 文档），避免完整门禁因措辞/死导出返工
pnpm run check:fast

# 中间修复轮：只跑增量静态项与定向 test:one，不跑 vitest related / Rust tests
pnpm --dir adlo/frontend run check:review:since -- --since-state "<out>/state-<phase>-rev<N>.json"
pnpm --dir adlo/frontend run test:one -- <changed-test-files>

# 零问题候选轮 / 落盘 / 提交前：必须跑一次完整受影响门禁（含 vitest related）
pnpm --dir adlo/frontend run check:changed
```

- 门禁 / 构建是 5–10 分钟级长命令：统一用 `pnpm run check:all:log` / `pnpm run check:repo:log` / `pnpm run check:changed:log` / `pnpm run check:review:log` / `pnpm run cargo:clippy:log` / `pnpm run release:build:log` / `pnpm run release:build:local:log` 启动，再用 `pnpm run wait:logged -- --name check-all`（或 `check-repo`、`check-changed`、`check-review`、`cargo-clippy`、`release-build`、`release-build-local`）等待并读取尾部；固定名包装会自动把上一轮证据归档到 `<name>.previous-<timestamp>/`，可安全重复运行。默认日志根按当前工作树隔离为 `%TEMP%\adl-logs\<worktree 名>\`（并行工作树互不串台；可用 `ADL_LOG_ROOT` / `--root` 覆盖）。**工具单次前台等待上限约 600s：`wait:logged` 可能超过该上限，应直接后台运行（后台启动后先做其他独立工作，等完成通知再读日志），不要空等 10 分钟后被强制转后台。** 不要前台缓冲输出等超时。底层实现见 `adlo/scripts/run-logged.mjs`，result JSON 保留原始退出码。
- **读取历史版本文件 / ignored 文件**：`git show <rev>:<path>` 直接输出即可；内容长时先 `... > $env:TEMP\<name>.log` 再用 `read` / `grep` 工具读取。不要用 `Get-Content` / `Select-String` / `Set-Content`，它们会被 OpenCode 的 shell deny 规则拦截。
- **没有 `:log` 变体的长命令走通用包装**：`pnpm run run:logged -- start --name <name> --force -- <命令>` 再 `pnpm run wait:logged -- --name <name>`，不必为每次落盘自己拼重定向。**脚本名后的 `--` 不可省**：pnpm 会把第一个 `--` 当作自身参数分隔符消费掉，省掉它会让 run-logged 把 `<命令>` 内部的 `--` 误认成自己的命令分隔符（2026-12-19 实测 `check:changed -- --tests-only` 被截成 `--tests-only` 后执行失败）；固定用途优先加专用 `:log` 脚本（如 `review-tests:log`）。确需手写重定向时只用 `... > $env:TEMP\<name>.log 2>&1`（`Out-File` / `Get-Content` 等 cmdlet 被宿主拒绝），读回优先用 `read` / `grep` 工具；`log:tail` 若见中文乱码说明重定向编码不一致，改用 `:log` 包装。
- **改完再验一次用 `check:repo:log`**：只跑仓库不变量（秒级子集），不是 `check:all`。修复循环本身用 `check:changed --base merge-base`（覆盖分支分叉点..HEAD），别每轮重跑全量 `check:repo`。
- 只看末尾用 `Select-Object -Last <N>`；**不要**用 `Select-String`/`rg` 过滤命令输出（内容检索一律用 `grep` 工具，见 shell-encoding 规则）。
- **要按关键词筛命令输出**：先 `... > $env:TEMP\<name>.log 2>&1`，再用 `grep` 工具读该文件（`grep` 能读 gitignored 的临时文件，`glob` 不能）。优先让 git 自己筛：`git ls-tree -r --name-only <ref> -- <目录>`、`git diff --name-only -- <目录>`、`git log --diff-filter=A -- <路径>`，比「输出全量再过滤」省一次落盘。
- 单次任务里不要把完整门禁跑成每一轮修复的固定动作：中间轮 `--skip-tests`，只在生成审查快照前与提交前跑完整版。`check:changed` 已含受影响 Rust crate 的 fmt/clippy/test；其任务运行中不要再并发 `check:rust:changed` 或手动 `cargo test`（会重复数分钟；直连 `check:rust:changed` 在活动 `check-changed` 下会退出 2 并提示先 `wait:logged`）。
- **大批量变更先看规模**：一次动上千文件（删除 / 迁移 / 批量 ignore）时先 `git status --porcelain | wc -l`、`git diff --cached --stat | tail -1`；要路径就按前缀过滤（`git diff --cached --name-only -- <dir>`）。直接 `git status` 会打印数千行，把上下文窗口灌满。
- **把目录移出仓库**（保留本机文件）：`git rm -r --cached <dir>` + `.gitignore` 加该目录，然后**用 `git ls-files -ci --exclude-standard` 验收**——`.gitignore` 对已跟踪文件无效，`git check-ignore` 只证明规则命中、`git status` 的 `D` 暂存会被后续 `stash`/`add -A` 抹掉（2026-12-04 实测两次「成功」提交后文件仍在树里）。`check:tracked-ignored` 已把这条做成门禁。

## 终端调试

| 命令 | 用途 |
|------|------|
| `pnpm run dev:browser` | 浏览器预览模式（终端通过 `previewTerminalService.ts` + `child_process.spawn` 运行真实 Shell） |

### 浏览器模式终端功能说明

由于 Vite 开发服务器会主动中断长时间运行的 SSE（Server-Sent Events）连接，浏览器模式下的终端功能使用**轮询（polling）机制**替代 SSE：

- **轮询间隔**：1000ms（`preview-pty-bridge.ts` 中 `PTY_POLL_INTERVAL_MS`）
- **实现位置**：`frontend/src/preview-bridge/preview-pty-bridge.ts`
- **服务器端**：`frontend/dev/previewTerminalService.ts`（缓存终端输出，提供 `/pty/output-since` 增量接口）
- **注意事项**：修改中间件代码后必须**重启开发服务器**才能生效

### 相关问题与经验教训

1. **Vite 中间件修改必须重启服务器** - 任何对 `vite.config.ts` 或 `dev/` 目录下文件的修改都需要完全停止并重新启动 `pnpm run dev:browser`
2. **SSE 在 Vite 中不稳定** - Vite 的热更新机制会中断长连接，轮询是更可靠的备选方案

## 跨文件重命名（store 字段 / 类型 / 持久化 key）

重命名 store 字段会跨六层：**类型定义 → 切片实现 → `persisted/registry.ts` 与持久化 key → 树构建 → 特性/hook → 测试**。
顺序错了会反复回滚；优先用现成工具，不要手工逐个 `edit`：

| 命令 | 用途 |
|------|------|
| `node frontend/scripts/replace-term.mjs --pairs <pairs.json> [--dry-run]` | 字节级批量替换（保 UTF-8、按文件校验、支持干跑）；`pairs.json` 形如 `{ "replacements": [{"from":"旧","to":"新"}], "files": ["src/app/..."] }` |
| `node scripts/check-stale-terms.mjs` | 旧标识符 denylist 守卫（pre-commit 与 `check:repo` 自动执行） |
| `node scripts/check-no-new-any.mjs` | 禁止在 store 改动里**新增** `as any` / `as unknown as`（pre-commit 跑暂存 diff 的新增行） |
| `node scripts/check-bridge-parity.mjs` | 共享 IPC Bridge 接口方法签名变更时，要求四端实现（tauri/mock/http/preview）同步改动（diff-ratchet） |
| `node scripts/check-docs-links.mjs` | `docs/**/README.md` 相对链接存在性（`check:repo` 自动执行；未跟踪目标会提示先 `git add`） |
| `node frontend/scripts/check-css-architecture.mjs` | CSS 机械禁令：`@keyframes` 只许 transform/opacity、禁 `*` 与 `!important`（`check:changed` 扫新增行） |

收尾顺序：每层结束跑 `pnpm --dir frontend run typecheck`；全部改完后把旧名字加进
`adlo/scripts/check-stale-terms.mjs` 的 `STALE_TERMS`，防止旧名回潮。

## 包管理

| 命令 | 用途 |
|------|------|
| `pnpm install` | 安装依赖 |
| `pnpm add <pkg> -w <ws>` | 添加依赖 |
| `pnpm list --depth 0` | 列出顶层依赖 |

## Rust 编译

执行 Rust 命令前必须设置 PATH:
> ⚠ **重要**：执行 Rust 命令前必须设置 PATH，否则 `cargo` 命令不可用；且 MSVC `link.exe` 必须排在 msys64/Git 的 coreutils `link.exe` 之前，否则链接失败。

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
# MSVC 工具链（BuildTools 主体在 D:\VSBuildTools；WinSDK 按微软约定在 C，改不了）：
$msvc = 'D:\VSBuildTools\VC\Tools\MSVC\14.44.35207' # 版本号以实际安装为准
$sdk = 'C:\Program Files (x86)\Windows Kits\10'; $sdkv = '10.0.22621.0'
$env:Path = "$msvc\bin\Hostx64\x64;" + $env:Path
$env:INCLUDE = "$msvc\include;$sdk\Include\$sdkv\um;$sdk\Include\$sdkv\shared;$sdk\Include\$sdkv\ucrt;$sdk\Include\$sdkv\winrt;$sdk\Include\$sdkv\cppwinrt"
$env:LIB = "$msvc\lib\x64;$sdk\Lib\$sdkv\um\x64;$sdk\Lib\$sdkv\ucrt\x64"
# 自证：cmd /c where link.exe 首行须为 MSVC link.exe
```

| 现象 | 原因 | 处理 |
|------|------|------|
| `link: missing operand` / `extra operand 'symbols.o'` | `link` 解析到了 coreutils，而非 MSVC | 按上设会话 PATH（MSVC 在前） |
| 已卸载 VS 的残留 PATH 条目 | 指向不存在的目录 | 从系统 PATH 删除（需管理员） |

| 命令 | 用途 |
|------|------|
| `pnpm run cargo:check` | 编译检查（无二进制输出；内部先 `stage:sidecar`） |
| `cargo fmt --all -- --check` | Rust 格式检查（修复用 `cargo fmt --all`；不触发生成物，无需 staging） |
| `pnpm run cargo:test` | 运行所有 Rust 测试（内部先 `stage:sidecar`） |
| `pnpm run cargo:build` | 完整编译（debug profile；内部先 `stage:sidecar`。release 打包用 `pnpm run release:build`，需签名私钥） |
| `pnpm run cargo:clippy` | Lint 检查（内部先 `stage:sidecar`） |

> **工作区级 cargo 命令前置条件**：`src-tauri` 含 `bundle.externalBin`，tauri-build 构建脚本会在每次构建时校验
> `src-tauri/binaries/adl-server-<triple>.exe`，缺失即 `resource path ... doesn't exist` 并直接失败。
> 裸 `cargo build` / `cargo check --workspace` / `cargo test --workspace` / `cargo clippy --workspace`
> **不会**触发 staging 钩子，干净工作树首次执行前必须先 `pnpm run stage:sidecar`；按名称过滤的
> `cargo test <name>` 与 `-p adlo` 同属会编译壳层的形态。
> 直接用上表的 `pnpm run cargo:build` / `cargo:check` / `cargo:clippy` / `cargo:test` 可免记该步骤
> （`cargo:fmt` / `cargo:fmt:check` 不编译，不在此列；详见 [adlo/CONTRIBUTING.md](../../adlo/CONTRIBUTING.md)）。

## ⚠️ Node.js 环境变量

部分终端**不自动继承**系统/用户 PATH 环境变量。

**执行任何 `npm`/`node`/`pnpm`/`npx` 命令前，建议先运行：**

```powershell
# 按实际安装路径调整
$env:Path = "C:\Program Files\nodejs;$env:Path"
```
