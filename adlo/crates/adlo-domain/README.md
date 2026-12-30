# adlo-domain

职责：纯领域模型与用例。当前包含数据根/日志目录解析、偏好补丁与语言检测、六项环境依赖描述符、来源解析优先级、CEF 基线/必需文件常量，以及环境任务状态机。

入口：`config::{resolve_data_dir, resolve_log_dir}`、`settings::{apply_patch, default_preferences, detect_language}`、`environment::{DEPS, CEF_BASELINE, CEF_REQUIRED_FILES, resolve, compare_version}`、`task::{start_task, task_progress, task_succeed, task_fail, task_cancel}`。

不做什么：不读取文件、不访问网络、不启动进程、不依赖 adapters/server/UI。

允许依赖：`adlo-protocol`（共享 DTO）、`thiserror`。

测试：`cargo test -p adlo-domain`。
