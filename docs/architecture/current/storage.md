# 存储

## 路径与指针

`adl-kernel` 的 `storage` 模块 `StoragePaths` 持有全部应用数据路径；locator 位于系统配置目录下的 `adlo` 子目录（文件名 `storage-locator.json`；Windows = `%APPDATA%\adlo\storage-locator.json`）。`ADL_STORAGE_LOCATOR_PATH` 是开发与测试入口，`locator_dir()` 及派生路径（含凭据加密回退）随它定址，OS keyring 条目仍按 service 共享。`adl-server --data-dir <dir>` 提供默认根；安装版由 locator 解析到统一根（默认用户数据目录下的应用数据根），不可写时回退。日志按进程与构建类型另行解析。

## 启动迁移

设置写入 locator 的 `pendingMigration`，服务端下次启动时在打开数据库或日志句柄前应用。三个 SQLite 库的覆盖项按目录定义；预检目标可写性，按自有文件清单复制，核对大小与 `quick_check` 后才替换 locator。成功提交后才清旧源，外部文件与所在目录不删除；`retainSource` 跳过清理。失败保留旧数据、记录诊断而不自动重试，重复执行复制跳过大小一致副本。切换后清理失败不得删新数据、重跑复制；阶段由迁移实现负责。

设置选择数据库、下载库、站点元数据、树缓存、配置、剪贴板、快照、harness、日志与凭据回退等可迁移路径；`downloads_default` 只记录默认下载目录，不移动用户文件。keyring、机器身份与工作区缓存固定原位并说明原因。占用统计与外部扫描共用有界遍历，跳过符号链接并限制深度/数量/循环；预检写入探针，因此不是纯只读。服务端剩余空间未知用 `freeBytes = 0`，UI 跳过空间判断；有正数时壳层参与判断。

设计见 [存储设置规格](../../superpowers/specs/2026-09-14-storage-path-settings-design.md)；持久化要求见 [工程约束](../../development/constraints.md#存储与生命周期)。Rune 壳经 `adl-server` 的 `/storage/*` 端点读取状态；当前 Rune 设置 → 存储组展示数据根路径，迁移与分类占用由后端契约持有。背景资料归应用数据根，不是迁移分类；补丁快照只使用服务端 `snapshot_dir`，默认根之外的旧快照不会自动迁入。

## 同机实例的路径

| 项目 | 落点 |
| --- | --- |
| Dev 启动数据根（`pnpm run dev`） | `run-rune-surface.mjs` 在系统临时目录创建隔离目录：`ADL_STORAGE_LOCATOR_PATH` 指向其 `storage-locator.json`，`ADL_LOG_DIR` 指向其 `logs/`，退出时清理 |
| 桌面/安装版数据根 | locator 解析的根（Windows 默认在用户配置/数据目录）；含应用库、下载库、配置、`harnesses/`、`env-hosted/`、`browser/` 与终端会话文件 |
| 浏览器 profile | `<data_root>/browser/rune-profile*`（CEF 页面数据、书签/历史/站点规则 JSON、下载与扩展） |
| Debug 日志 | 独立 `adl-server` 默认 `<worktree>/adlo/.adl-logs/`（可用 `ADL_LOG_DIR` 重定向）；Rune dev 启动器把日志定向到临时数据根 `logs/` |
| Release 日志 | `<data_root>/logs/`；`ADL_LOG_DIR` 可重定向 |

实例隔离通过 `ADL_STORAGE_LOCATOR_PATH`、`ADL_LOG_DIR` 与 `ADL_SERVER_URL` / `ADL_SERVER_PORT` 实现；安装版与主工作树默认根可能共享，定位日志以实际进程命令行与数据根为准。候选库的只读 SQLite 查询与站点缓存示例见 [会话取证](../../agents/session-evidence.md)。
