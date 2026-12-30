# run-project-surfaces 故障排查

## 桌面窗口启动失败 / 一闪而过

- 先确认 `cargo run -p adlo-rune` 的前置条件：`adl-server` 是否已启动、`ADL_SERVER_URL` 是否注入、Rust 是否编译通过。
- `pnpm run dev` 的输出应先出现 `[rune-dev] server=http://127.0.0.1:<port>`；只有 `adl-server` 启动成功并打印 `AD_SERVER_PORT=<n>` 后启动器才会拉起 Rune 壳。
- 直接运行 `adlo-rune.exe` 而没有设置 `ADL_SERVER_URL` / `ADL_SERVER_PORT` 时，壳会停在未配置/连接失败状态（无头 `--scene error` 可复现）。

## 服务端端口/数据问题

- `adl-server` 使用 `--port 0` 自动选端口，实际端口以 stdout 的 `AD_SERVER_PORT=<n>` 或 `[rune-dev] server=` 行为准。
- dev 数据根在系统临时目录，退出时清理；若异常硬杀留下进程，按 `adl-server.exe` 命令行里的 `--data-dir` 定位后精准结束，不要按名称全杀。启动行 `[rune-dev] data=<runDir>` / `[rune-dev] logs=<logDir>` / `[rune-dev] instance=<id>` 标明本次实例归属；不同工作树的 `runDir`、端口与 `ADL_INSTANCE_ID` 都不同。
- `cargo build` 报二进制被占用：先用 `Get-Process adlo-rune, adl-server` 检查本工作树是否有残留进程，再重试；不要直接删 target。

## 浏览器预览起不来 / 页面空白

- 先跑 `pnpm run dev:web -- --help` 确认参数；工具链需 `rustup target add wasm32-unknown-unknown` 与匹配 `adlo/Cargo.lock` 的 `wasm-bindgen-cli`（启动器会打印精确版本安装命令）。版本不匹配时 `wasm-bindgen` 会拒绝执行。
- 启动成功应有 `[rune-dev] server=http://127.0.0.1:<port>` 与 `[rune-dev] web=http://127.0.0.1:<port>/`；页面空白先看 `web-preview.log` 的 200/404、`build.log` 的 wasm 构建输出，以及浏览器控制台（WebGPU 不可用会自动走 CPU fallback，属预期提示）。
- 页面若停在未配置/连接失败：检查预览页 HTML 是否注入了 `window.__ADL_SERVER_URL__`（由预览服务按本次 `server` 动态注入；`--web-dir` 复用静态目录也会注入），并确认 `adl-server` 进程仍在、`/health` 可达、`ADL_SERVER_URL` 未被外部环境覆盖。
- 字体 404：`Inter-*.ttf` 应已由 `copyRuneWebAssets` 从 Rune crate 复制到预览目录；若缺失，检查 `cargo metadata` 是否能定位 Rune 字体资源，或在浏览器控制台确认 `/Inter-Regular.ttf` 请求状态。
- 预览端口冲突或需要固定端口时用 `--web-port <n>` / `--server-port <n>`；默认 `0` 自动选空闲端口。复用已构建产物用 `--web-dir <dir>`（仍需可用的 `adl-server`）。

## 日志参数与落点

- 日志参数直接传给本次隔离 `adl-server`：`--log-level` / `--log-mode` / `--terminal-log-mode` / `--debug-log-mode` / `--perf-telemetry`；等价 `ADL_LOG_*` 环境变量也可用。例：`pnpm run dev:web -- --log-level debug --log-mode multi --keep-logs`。
- 默认日志写 `本次数据根/logs/` 并在退出时随临时目录清理；`--keep-logs` 保留数据根并打印 `[rune-dev] kept=<runDir>`，`--log-dir <dir>` 显式指定并保留日志目录。`adl-server.log` / `adlo-rune.log` / `web-preview.log` / `build.log` / `dev.log` 为启动器 tee 的原始输出，`adl-server-logs*.txt` 为 server 自身日志。
- 日志级别或模式不生效时先查 `RUST_LOG`（基础过滤硬上限）与环境变量覆盖顺序；以 `[ADL-LOG] logger ready ... dir=...` 与实际 `logs=` 为准，不要误读其它工作树或安装版日志。

## CEF 浏览器空白 / 起不来

- 检查数据根 `env-hosted/cef/installed` 是否存在有效基线版本（`158.0.7.77`），见 [env-cef runbook](../../../../adlo/resources/runbooks/env-cef.md)。
- 检查 `ADLO_BROWSER_ENGINE_SOCKET` 是否被占用；引擎日志与 `[rune-dev]` 输出可定位启动失败原因。
- 可用 `adl-browser-engine --cef-smoke data:text/html,<h1>ok</h1>`（需 `--features cef` 构建）直接验证引擎 OSR 帧路径。

## 无头验证失败

- `pnpm run e2e:rune` 先构建 `adlo-rune`；若已有二进制可加 `-- --skip-build`。失败信息会给出 scene 与 stderr。
- 单个场景：`cargo run -p adlo-rune -- --scene ready --tree <json> --settle`；检查输出 JSON 是否为对象。

## 相关

- 启动与无头入口：[../SKILL.md](../SKILL.md)
- 日志与取证：[docs/development/logs.md](../../../../docs/development/logs.md) · [docs/agents/session-evidence.md](../../../../docs/agents/session-evidence.md)
