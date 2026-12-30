# 01: 归档旧实现并建立空 workspace

**What to build:** 在开始任何新实现前确保旧 Rune/后端实现完整移入备份并从工作区移除，同时建立只包含新文档与五个成员骨架的干净 workspace：四个后端 crate（`adlo-protocol`、`adlo-domain`、`adlo-adapters`、`adlo-server`）与单一 Rune 应用 crate（`adlo-rune`，桌面可执行 `adlo`）均可编译，模块说明齐备，新命名前缀 `adlo` / `ADLO_` 生效。

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] 旧实现（workspace 配置、crate 源码、Rune 应用、浏览器引擎、前端包、资源、工具链与编辑器配置，含未提交 WIP）完整归档到备份目录的独立子目录，保留旧相对路径且不覆盖已有备份
- [ ] 若归档已执行，核对备份文件完整、关键路径可读，且工作区无缺口
- [ ] 构建产物（构建目录、依赖目录、缓存与日志）不搬运、不进入新骨架
- [ ] 新 workspace 含 protocol / domain / adapters / server 与 rune-app 最小骨架，`cargo check --workspace` 通过
- [ ] 每个 crate 与模块有职责、入口、禁止事项与允许依赖的说明
- [ ] 工作区无旧 `adl` 源码或旧命名残留；所有新标识使用 `adlo` / `ADLO_` 前缀
- [ ] `git status` 清晰反映归档删除与新骨架；未自动提交或推送
