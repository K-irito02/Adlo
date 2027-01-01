# 20 — R6 Harness / DSH 与 OpenCode

- [x] R6a 共享下载源与代理：移植旧 `download-source` 逻辑到 adlo（配置/负载均衡探测/代理/测试连接/缓存），协议与 `/api/v1/network/*` 或 `/dsh/source-*` 路由，R8 Network 页使用
- [x] R6b Harness 版本管理：移植 `harness-version`（DSH/OpenCode 版本目录、stable/prerelease、安装/切换/更新/卸载/重装、任务进度/取消、系统/托管检测），对应 DSH/OpenCode 设置页
- [x] R6c DSH 运行时：端口占用检测/确认、loopback 参数、启动/重启/就绪/认证 URL 捕获、运行态轮询、launcher DSH/重启按钮与对话框（内嵌页显示依赖 R5，先真实启动并记录）
- [ ] R6d DSH 源切换与生命周期：确认对话框/立即或下次生效、启动恢复、认证 URL 刷新、官方链接/状态卡
- [ ] R6e OpenCode 托管 bins/shim/实时同步与隔离会话库
- [ ] 旧版 DSH/OpenCode/源配置 CDP 基线与场景/golden/live 证据、ledger F-16 收口

审计结论：后端可移植旧 Rust crates，Rune UI 原生实现；DSH 页面展示依赖 R5。详见 `issues/18` 并行审计记录与各代码路径。
