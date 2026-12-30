# 07: M1 收口验证

**What to build:** 按 M1 规格验收标准完整执行一遍收口验证，确保壳、设置、环境依赖与首启向导的协议、界面、场景、视觉对比、对等账本与文档全部有可复核证据；记录未决项后停下等待用户确认，不自动提交或推送。

**Blocked by:** 06: M1 视觉对比、场景回归与对等账本

**Status:** ready-for-agent

- [ ] `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全部通过
- [ ] wasm32 编译检查通过，或记录明确阻塞原因与安装命令
- [ ] 真实 `adlo-server` 临时数据根联调覆盖偏好持久化、环境状态与来源、安装卸载任务、首启向导首次启动/完成/重开与跨重启恢复
- [ ] 壳、General、Environment、向导的无头树/脚本断言与亮暗截图 golden 通过；640×480 不溢出
- [ ] 视觉对比报告生成（或记录旧 Oracle 阻塞与手动流程）；功能对等账本、ADR 与模块文档已更新
- [ ] `webview2` 在协议、状态、设置、向导、源码 grep 与测试中无新引用（备份与说明除外）
- [ ] 记录完整验证证据与未决项；未自动提交或推送，等待用户确认
