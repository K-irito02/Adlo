# adlo-protocol

职责：Adlo HTTP/WebSocket v1 的唯一契约来源。定义健康检查、偏好、环境依赖/任务/首启向导 DTO、事件信封、统一错误码与协议版本。

入口：`pub const PROTOCOL_VERSION`、`HealthResponse`、`Preferences`、`PreferencesPatch`、`EnvStatusResponse`、`EventEnvelope`、`ApiError`、`ErrorCode`。

不做什么：不访问文件、网络、进程或数据库；不依赖其它 Adlo crate；不实现业务规则。

允许依赖：`serde`、`serde_json`。

测试：`cargo test -p adlo-protocol`。
