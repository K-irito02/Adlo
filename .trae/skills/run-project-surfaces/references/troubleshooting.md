# run-project-surfaces 故障排查

## 桌面窗口启动失败 / 一闪而过

- 先确认 `cargo run -p adlo-rune` 的前置条件：`adl-server` 是否已启动、`ADL_SERVER_URL` 是否注入、Rust 是否编译通过。
- `pnpm run dev` 的输出应先出现 `[rune-dev] server=http://127.0.0.1:<port>`；只有 `adl-server` 启动成功并打印 `AD_SERVER_PORT=<n>` 后启动器才会拉起 Rune 壳。
- 直接运行 `adlo-rune.exe` 而没有设置 `ADL_SERVER_URL` / `ADL_SERVER_PORT` 时，壳会停在未配置/连接失败状态（无头 `--scene error` 可复现）。

## 服务端端口/数据问题

- `adl-server` 使用 `--port 0` 自动选端口，实际端口以 stdout 的 `AD_SERVER_PORT=<n>` 或 `[rune-dev] server=` 行为准。
- dev 数据根在系统临时目录，退出时清理；若异常硬杀留下进程，按 `adl-server.exe` 命令行里的 `--data-dir` 定位后精准结束，不要按名称全杀。
- `cargo build` 报二进制被占用：先用 `Get-Process adlo-rune, adl-server` 检查本工作树是否有残留进程，再重试；不要直接删 target。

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
