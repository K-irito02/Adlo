# 存储

## 路径与指针

`adl-kernel 的 storage 模块::StoragePaths` 持有全部应用数据路径；locator 位于系统配置目录 `storage-locator.json`。`ADL_STORAGE_LOCATOR_PATH` 是开发与测试入口，`locator_dir()` 及派生路径（含凭据加密回退）随它定址，OS keyring 条目仍按 service 共享。默认根优先与安装目录同级的数据目录，不可写时回退用户数据根。日志按进程与构建类型另行解析。

## 启动迁移

设置写入 locator 的 `pendingMigration`，壳与服务端下次启动时在打开数据库或日志句柄前应用。三个 SQLite 库的覆盖项按目录定义；预检目标可写性，按自有文件清单复制，核对大小与 `quick_check` 后才替换 locator。成功提交后才清旧源，外部文件与所在目录不删除；`retainSource` 跳过清理。失败保留旧数据、记录诊断而不自动重试，重复执行复制跳过大小一致副本。切换后清理失败不得删新数据、重跑复制；阶段由迁移实现负责。

设置选择数据库、下载库、站点元数据、树缓存、配置、剪贴板、快照、harness、日志与凭据回退十条可迁移路径；`downloads_default` 只记录默认下载目录，不移动用户文件。keyring、机器身份、localStorage、IndexedDB、WebView2 与工作区缓存固定原位并说明原因。占用统计与外部扫描共用有界遍历，跳过符号链接并限制深度/数量/循环；预检写入探针，因此不是纯只读。服务端剩余空间未知用 `freeBytes = 0`，UI 跳过空间判断；有正数时壳层参与判断。

设计见 [存储设置规格](../../superpowers/specs/2026-09-14-storage-path-settings-design.md)；持久化要求见 [工程约束](../../development/constraints.md#存储与生命周期)。Tauri、Preview、HTTP 基底和 Mock 四端对齐 `StorageBridge`；桌面可立即迁移并重启，浏览器仍写 pending 并提示下次启动生效，`restartApp` 返回 `NOT_SUPPORTED`。背景资料归应用数据根，不是迁移分类；补丁快照只使用服务端 `snapshot_dir`，默认根之外的旧快照不会自动迁入。

## 同机实例的路径

| 项目 | 落点 |
| --- | --- |
| Dev 登记（mode、port、serverUrl、launcherPid） | 工作树 `adlo/` 目录内的 `.adl-instance` 子目录，登记文件 `dev-instance.json` |
| Dev locator | 同目录 `storage-locator.json`，通过环境变量指定指针 |
| 独立预览服务端数据 | 同目录 `ad-server-data/`：数据库、缓存、clipboard、harnesses、env-hosted 等 |
| 桌面数据根 | `%APPDATA%\<identifier>/`：应用库、下载库、配置、背景与 `webview/<子页>/` |
| 主窗口 WebView2 用户数据 | `%LOCALAPPDATA%\<identifier>/EBWebView/`；浏览器子页使用独立 profile |
| Debug 日志 | 壳/预览 Vite `<worktree>/.adl-logs/`；独立 `adl-server` `<worktree>/adlo/.adl-logs/` |
| Release 日志 | `<data_root>/logs/`；`ADL_LOG_DIR` 可重定向 |

实例标识和 dev locator 按槽位隔离，但共享 `%APPDATA%` 默认根不能理解为共享这两份状态；桌面壳及其派生服务可能共享数据根。定位日志以实际进程路径为准。候选库的只读 SQLite 查询、[`read-webview-state.mjs`](../../../adlo/scripts/read-webview-state.mjs) 及站点缓存示例见 [会话取证](../../agents/session-evidence.md)。
