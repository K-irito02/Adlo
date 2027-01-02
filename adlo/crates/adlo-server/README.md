# adlo-server

职责：薄服务进程。解析 `--port` / `--data-dir` / `--log-dir` 与 `ADLO_*`，装配新数据根、持久化与检测适配器，暴露 `/api/v1` HTTP 路由与 `/api/v1/events` WebSocket，运行环境任务并广播进度。

入口：二进制 `adlo-server`；库入口 `run`, `build_router`, `ServerConfig`。

不做什么：不实现来源优先级、任务状态规则或偏好补丁规则（调用 `adlo-domain` / `adlo-adapters`）；不接触 Rune UI。

允许依赖：`adlo-protocol`、`adlo-domain`、`adlo-adapters`、`axum`、`tokio`、`serde`、`serde_json`、`dirs`。

测试：`cargo test -p adlo-server`（真实二进制、临时数据根、随机端口）。

测试确定性：`tests/support/mod.rs` 提供 `reserve_port`（端口占用期间启动 server，避免临时端口碰撞）、`connect_ws_ready`（等待 `server.status` 完成 WebSocket 订阅后再触发外部事件）、`wait_until`（异步/后台条件轮询）与 `next_event`/`wait_for_type`。新增契约测试优先复用这些助手；避免在未确认订阅/消息处理完成前立即断言，避免依赖 `free_port()` 释放后再启动进程，避免文件冲突断言依赖同毫秒 mtime。
