# 20 — R6 Harness / DSH 与 OpenCode

- [x] R6a 共享下载源与代理：移植旧 `download-source` 逻辑到 adlo（配置/负载均衡探测/代理/测试连接/缓存），协议与 `/api/v1/network/*` 或 `/dsh/source-*` 路由，R8 Network 页使用
- [x] R6b Harness 版本管理：移植 `harness-version`（DSH/OpenCode 版本目录、stable/prerelease、安装/切换/更新/卸载/重装、任务进度/取消、系统/托管检测），对应 DSH/OpenCode 设置页
- [x] R6c DSH 运行时：端口占用检测/确认、loopback 参数、启动/重启/就绪/认证 URL 捕获、运行态轮询、launcher DSH/重启按钮与对话框（内嵌页显示依赖 R5，先真实启动并记录）
- [x] R6d DSH 源切换与生命周期：确认对话框/立即或 Apply next 生效、pending 持久化与启动应用、源为空关闭 DSH 标签、启动恢复已保存 DSH 标签时刷新认证 URL、官方链接/状态卡（Round 28；真实系统 DSH open/restart live，启动恢复刷新有 Rune 测试）
- [x] R6e OpenCode 托管 bins/shim/实时同步与隔离会话库（Windows）：终端 `OPENCODE_DB` 注入与用户值优先、`opencode.cmd` shim + PATH 真实 live；Unix shim 单测覆盖
- [ ] R6e OpenCode 边界残差：WSL/Git Bash/全平台 OpenCode 2.x XDG shim 矩阵与真实 npm 安装/卸载 live 未补
- [x] 场景/golden/live 证据与 ledger F-16 登记（Round 28：settings-dsh/opencode 场景与 golden，真实系统 live `r6c-dsh-real-*` 与 `r6-harness-real-api.json`）
- [ ] 旧版 DSH/OpenCode/源配置 CDP 基线（可选未采集）

审计结论：后端可移植旧 Rust crates，Rune UI 原生实现；DSH 页面展示依赖 R5。详见 `issues/18` 并行审计记录与各代码路径。

- Round 28（2026-01-02）补充：`r6c-dsh-real{,-light}-live.*`（系统 DSH 0.2.1-rc.5 打开认证 URL 中心标签）、`r6-harness-real-api.json`（端口冲突/open/running/restart 与 OpenCode 隔离 DB/shim/用户覆盖）、真实 OpenCode v2.7.0 环境；边界：未做 npm 安装/卸载 live、WSL/Git Bash/全平台 OpenCode 2.x shim 矩阵。

- Round 29（2026-01-02）：本轮无 R6 运行期实现变更；全量门禁计数更新（契约 36 + download_controls 1 + dsh_runtime 2 + harness 3 + plugin 6）与 Round 29 浏览器/插件证据不改变 R6 边界。残差同上：npm 安装/卸载 live、WSL/Git Bash/全平台 OpenCode 2.x XDG shim 矩阵、旧版 CDP 基线（可选）。
