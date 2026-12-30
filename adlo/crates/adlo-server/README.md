# adlo-server

职责：薄服务进程。解析 `--port` / `--data-dir` / `--log-dir` 与 `ADLO_*`，装配新数据根、持久化与检测适配器，暴露 `/api/v1` HTTP 路由与 `/api/v1/events` WebSocket，运行环境任务并广播进度。

入口：二进制 `adlo-server`；库入口 `run`, `build_router`, `ServerConfig`。

不做什么：不实现来源优先级、任务状态规则或偏好补丁规则（调用 `adlo-domain` / `adlo-adapters`）；不接触 Rune UI。

允许依赖：`adlo-protocol`、`adlo-domain`、`adlo-adapters`、`axum`、`tokio`、`serde`、`serde_json`、`dirs`。

测试：`cargo test -p adlo-server`（真实二进制、临时数据根、随机端口）。
