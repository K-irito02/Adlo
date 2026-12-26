# NSIS 安装钩子探针会杀掉宿主进程（2026-12-27）

> 现象：为验证应用更新安装钩子而临时编译并运行 `installer-hooks.nsh` 探针后，宿主正在使用的
> `adl-server.exe` 与 OpenCode serve 被杀，工作树会话短暂失联。后续通过覆盖进程名完成验证。

## 根因

- `installer-hooks.nsh` 的 `ADL_SIDECAR_IMAGE` 是编译期 NSIS define，缺省为 `adl-server.exe`；
  `PREINSTALL` / `PREUNINSTALL` 会执行 `taskkill /F /IM ${ADL_SIDECAR_IMAGE} /T`。
- 探针若直接按默认 define 编译并运行，会把钩子里的杀进程命令对准宿主的真实 sidecar / 编辑器，
  即使探针只操作临时 `$INSTDIR` 也会波及同机进程。

## 约定与护栏

- 任何执行 `installer-hooks.nsh` 的探针必须先把 `ADL_SIDECAR_IMAGE` 覆盖成唯一假进程名
  （形如 `adl-probe-sidecar-<pid>.exe`）。首选仓库脚本 `adlo/scripts/nsis-hook-probe.mjs`：
  它固定以 `/DADL_SIDECAR_IMAGE=adl-probe-sidecar-<pid>.exe` 编译最小安装器，把
  `ADL_UPDATE_DIAG_FILE` 指向临时目录，并在结束后清理。
- 禁止在宿主环境直接编译运行带默认 `ADL_SIDECAR_IMAGE` 的临时探针；需要手工排查时同样使用
  唯一假名并显式覆盖诊断路径。
- 该约定也登记在 `.agents/rules/dev-rules.md`「安装器钩子探针隔离」，`update.md` 的快速判断
  指向本文件。

## 失败诊断落盘

- 钩子超时分支在弹错误框前调用 `ADL_RECORD_UPDATE_FAILURE`，把
  `stage` / `lockedFile` / `fromVersion` / `toVersion` / `installDir` 追加写入
  `ADL_UPDATE_DIAG_FILE`；未设置时回退 `%LOCALAPPDATA%\Adlo\logs\update-install-failure.log`。
- 应用启动安装器时传入 `<应用日志目录>/update-install-failure.log` 与版本环境变量；启动失败
  （`stage=launch` + `error`）也在同一文件追加记录。该文件不随下次启动覆盖，避免再次出现
  「重启后无法回溯具体锁文件」。

## 验证

- `node scripts/nsis-hook-probe.mjs --lock-ms 800`（在 `adlo/` 下）：
  `OK: 9 targets replaced after 800ms lock`，退出 0 且未生成失败诊断。
- 钩子源码测试断言 `PREINSTALL` / `PREUNINSTALL` 超时分支都先写诊断再提示退出。
