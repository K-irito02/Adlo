# adlo-adapters

职责：实现领域端口对应的真实能力。当前提供新数据根内的配置/环境/向导持久化、日志与脱敏、六项依赖检测、四来源解析所需探测、CEF 分发校验与探测、宿主目录安装/卸载。

入口：`config::{load_preferences, save_preferences, load_env_config, save_env_config, load_wizard, save_wizard}`、`logging::{LogSink, LogLevel, redact}`、`environment::{EnvContext, probe_all, probe_dep, validate_cef_distribution, install_dep, uninstall_dep}`。

不做什么：不定义 HTTP 路由、不实现业务优先级规则（复用 `adlo-domain`）、不依赖 server 或 Rune UI。

允许依赖：`adlo-domain`、`adlo-protocol`、`dirs`、`serde`、`serde_json`、`thiserror`。

测试：`cargo test -p adlo-adapters`（使用临时目录与本地 fixture，不访问网络）。
