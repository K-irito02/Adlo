# 17: R4a 真实 PTY 与右侧单终端

**What to build:** 用真实 PTY 替换右侧 Terminal 占位，交付单会话真实输入输出、服务端会话管理、Rune 文本终端屏幕、输入/Enter/结束/新建与错误/空态。

**Blocked by:** 15: R3c Git 暂存、放弃与提交

**Status:** done

- [x] `adlo-adapters::pty`：`rust-pty 0.6` 会话管理器、ConPTY/Unix PTY、终端子集屏幕、UTF-8 增量解码、create/input/resize/kill/list/snapshot
- [x] 服务端 `/api/v1/pty/{create,input,resize,kill,list,snapshot}` 与会话错误映射
- [x] Rune `features/terminal`：会话/快照/输入/错误状态、自动一次性创建、150ms 轮询暂停恢复、输入失败恢复草稿
- [x] 右侧 Terminal UI：工具栏状态/结束/新建、屏幕文本、输入框与发送、空/启动/退出/离线/错误态
- [x] 真实 PTY 适配器测试、真实服务契约、Rune 测试、场景 `terminal` 与亮暗 golden、真实 PowerShell 端到端证据

## 说明

- 证据：适配器 2 项 PTY 测试（含真实 echo/resize/kill）、Rune 72 项、真实契约 16 项、golden 47 张；`docs/parity/evidence/r4a-terminal-live.*` 显示真实 `Write-Output adlo-rune-pty-ok` 输出。
- 多标签/分屏、终端目录/profile 选择、中心终端、动态几何 resize、完整 VT 渲染/scrollback/搜索/主题/WSL/重启恢复均延后到 `issues/18`；当前入口不伪造。
- 依赖：`rust-pty 0.6` 从本地缓存离线解析；新会话不会自动执行命令，测试会话均显式 kill。
