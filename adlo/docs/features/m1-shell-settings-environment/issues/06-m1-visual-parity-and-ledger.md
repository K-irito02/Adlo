# 06: M1 视觉对比、场景回归与对等账本

**What to build:** 扩展无头场景与截图回归覆盖 M1 的壳、General、Environment 与首启向导，并让旧 Oracle 自动像素对比生成这些场景的 old/new/diff 报告；把有意视觉差异登记到功能对等账本，并更新 M1 相关账本状态、验证证据与模块说明。

**Blocked by:** 01: 壳区域框架态垂直切片；02: 设置导航、General 与偏好持久化垂直切片；03: 环境依赖状态、来源选择与 CEF 四来源垂直切片；04: 环境安装与卸载异步任务垂直切片；05: 首启环境向导垂直切片

**Status:** ready-for-agent

- [ ] 无头场景覆盖 shell、settings-general、settings-environment 与 wizard，并含亮暗主题、交互脚本与截图 golden
- [ ] 视觉对比脚本对 M1 场景生成 old/new/diff 与 `report.json`（旧 Oracle 可用则自动执行，否则按文档走手动/降级路径并记录）
- [ ] 有意视觉差异登记在功能对等账本（场景与原因），无意漂移被修正
- [ ] 功能对等账本 F-01 至 F-09 等 M1 相关行的状态与验证证据更新
- [ ] 新模块与目录的职责、入口与测试命令说明补齐
