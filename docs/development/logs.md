# 日志系统操作手册

日志同时用于人类调试与 Agent 取证。通用命令入口与进程/数据根见 [开发手册](guide.md#环境日志与本地状态)；本文只管日志配置、落盘、保留与验证。目录按**实际进程**判断，同一次启动未必在同一棵树写入所有日志。

## 启动与运行期开关

| 配置项 | CLI | 等价环境变量 | 值 |
| --- | --- | --- | --- |
| 级别 | `--log-level` | `ADL_LOG_LEVEL` | `error` / `warn` / `info` / `debug` / `trace` |
| 后端日志模式 | `--terminal-log-mode` | `ADL_TERMINAL_LOG_MODE` | `overwrite` / `append` / `multi` |
| 调试日志模式 | `--debug-log-mode` | `ADL_DEBUG_LOG_MODE` | 同上 |
| 同时设置两种模式 | `--log-mode` | `ADL_CLI_LOG_MODE` | 同上 |
| 自动性能采样 | `--perf-telemetry` | `ADL_PERF_TELEMETRY=1` | 本地测试构建默认开，dev 显式开启，正式发布无此能力 |

CLI flag 由 `adl-server` 入口解析为对应环境变量（`LogOverrides::from_cli_args`），直接设置环境变量等价。想临时追踪后端可先设置 `$env:ADL_LOG_LEVEL='trace'` 再 `pnpm run dev`，或直接启动 `adl-server --log-level trace --terminal-log-mode multi` 并让 Rune 连接其 `ADL_SERVER_URL`。`pnpm run dev` / `dev:web` / `dev:both` 也接受 `--log-level`、`--log-mode`、`--terminal-log-mode`、`--debug-log-mode`、`--perf-telemetry`，并转发给本次隔离的 `adl-server`（例如 `pnpm run dev:web -- --log-level debug --log-mode multi --keep-logs`）。值不区分大小写，无效或缺值会告警并忽略；重复 flag 后者胜，配置不因这类错误阻断启动。`RUST_LOG` 不参与普通优先级，而是基础过滤硬上限，调高前清除。其它环境变量为 `ADL_LOG_DIR`（定向日志目录，空值不生效）、`RUST_LOG`。

默认 `overwrite`；`append` 续写固定文件；`multi` 同时写固定文件与按时间命名的会话文件。会话按时间保留最近 30 个并限制总大小 32 MiB，单文件 10 MB 轮转为同时间戳的 `-pN`；至少保留最新文件。单次调试用 `multi` 便于分次比较，常驻探针应重定向到临时目录。

## 落点、进程与模式

- Debug 构建的 `adl-server` 默认写 `<worktree>/adlo/.adl-logs/`（`adl-server-logs*.txt` 等）；`pnpm run dev` / `dev:web` / `dev:both` 启动器（`run-rune-surface.mjs`）把 `ADL_LOG_DIR` 指向本次临时数据根的 `logs/`（`--log-dir <dir>` 可指定，`--keep-logs` 退出后保留数据根/日志并打印 `[rune-dev] kept=<runDir>`），否则随退出清理；不同工作树与不同运行互不共享日志目录。
- Release / 安装版写 `<data_root>/logs/`（如 `adl-server-logs*.txt`、按需性能遥测 `perf-logs-*.jsonl`、`update-install-failure.log`）；`ADL_LOG_DIR` 优先于切换。
- Rune 壳自身是原生进程，stdout/stderr 由启动终端承载，并由启动器 tee 到本次 `logs/adlo-rune.log`；它没有独立 WebView 调试日志或 `console` 收集器。壳渲染的界面文案/状态通过 `/app/info` 的 `logDir` 与数据根定位，不作为日志文件落盘。
- 浏览器预览（`dev:web` / `dev:both`）的静态预览服务请求日志写本次 `logs/web-preview.log`；wasm 页面在浏览器控制台的输出由浏览器本身承载。启动器还写 `logs/adl-server.log`（server stdout/stderr）、`logs/build.log`（构建输出）与 `logs/dev.log`（`[rune-dev]` 启动行）；`adl-server` 自身日志（含 `--log-mode multi` 的时间戳会话文件）同在该 `logs/` 目录。
- `ADLO_THEME`、`ADLO_UI_LANG` 等环境变量只影响壳启动偏好；运行期偏好经 `/app/preferences` 持久化。

| 开关/界面修改 | 实际生效 |
| --- | --- |
| 启动时 CLI/env | 只影响此进程；有覆盖时运行时保持该值，界面改变只持久化并提示下次启动，失败则回滚运行期 |
| 设置界面 | Rune 壳经 `/app/preferences` / `/app/log-settings` 转发仅运行期更新；下次启动使用配置值，除非再次覆盖 |
| HTTP 脚本 | 读 GET `/app/info`，可持久化 POST `/app/preferences`，或仅运行期 POST `/app/log-settings`；端口从该实例的启动日志/进程命令行定位 |

Rust `tracing` 直接流输出与文件，文件级别下限 `debug`，stdout 按所选级别。两种日志目标不能用同一级别规则假定。

## 性能采样与跨进程隔离

CPU/帧计数器由具体性能模块决定，浏览器终端的帧通道不同于主机 native `terminal-stream`。自动性能遥测写与日志同根的 `perf-logs-YYYYMMDD-HHMMSS.jsonl`，按 2h 时间窗、最近 12 文件、16 MiB 分片保留。dev 用上述 CLI/env 或手动采样才开启；正式包应关闭。已有旧采样文件不自动删除，不把“自动”扩大到所有构建或所有手动启动。字段证据与历史记录见 [终端性能档](../performance/terminal-libghostty-vt-perf.md)与 [取证入口](../agents/session-evidence.md)。

## 核验与故障定位

1. **先定位目标进程**：按进程命令行（`adl-server.exe --port ... --data-dir ...`）与启动行 `[rune-dev] instance=... / data=... / logs=... / server=... / web=...` 确认运行所属树、端口、数据根与日志目录；一次只查一个进程的启动行，看最早明确的 logger/CLI 记录判断生效值，不能只看“有新文件”。
2. **按值验证**：用相同实例跑 `error` 与 `trace`，比较同进程 stdout 是否有预期过滤差异；查 `multi` 是否生成晚于测试起点的新文件，查 `append` 写入前后是否增加。读最新固定日志和按 mtime 排序的会话文件，可用 `pnpm run log:tail -- --file ... --grep ... --tail N`。
3. **标记**：`[ADL-LOG] logger ready` 显示实际级别、前缀、目录；`[ADL-CLI]` 证明覆盖且未持久化；运行期有 `log level changed`/`terminal log mode changed` 和 `[ADL-SETTINGS] runtime log settings applied`。日志无效先看参数位置、正确目录、`RUST_LOG` 与覆盖锁定，再看脚本/文件权限。
4. **附加现象**：ANSI 乱码检查文件层是否禁用颜色；时间不一致检查时区（期望 CST/UTC+8）；空目录中的日志先看 `RUST_LOG`、文件权限与 `ADL_LOG_DIR`。`app` 域的 HTTP 服务不可达不应被普通业务回退掩盖，错误卡仍应提示离线；查配置环境与实际服务地址。
5. **失败去向**：后端停止后的轮询可触发多条网络错误。错误去重把静默类别、域、错误码及剥离易变量后的 detail 归一；展示首次说明与次数。内容不同应另查故障源，不以扩大去重掩盖错误。多会话不同日志目录下不要把其它槽位文件当本实例。

日志不含凭据、敏感正文或密钥；取证返回摘要和必要上下文，不贴全量敏感载荷。本次采样或驱动进程结束前确认自己的资源已释放。
