# 05: M0 收口验证

**What to build:** 按 M0 验收标准完整跑一遍基座验证，确保归档、workspace、协议联调、设计系统画廊、无头场景、视觉对比、对等账本与模块文档全部有可复核证据；记录未决项后停下等待用户确认进入 M1。

**Blocked by:** 02: 协议 v1 与 Rune 连接状态垂直切片；03: 设计系统基座与组件画廊垂直切片；04: 验证基座、旧 Oracle 自动像素对比与对等账本

**Status:** ready-for-agent

- [ ] 归档与备份完整性核对完成，新 workspace 可独立构建与测试
- [ ] `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全部通过
- [ ] wasm32 编译检查通过，或记录明确阻塞原因与安装命令
- [ ] 真实 `adlo-server --port 0 --data-dir <temp>` 与 `adlo` 联调：health 200、WebSocket 可连、客户端状态显示连接成功
- [ ] `--scene base` 与 `--scene gallery` 的截图与树断言成功，画廊亮暗截图与无障碍 key 断言通过
- [ ] 视觉对比脚本生成旧/新/差异报告，或记录旧 Oracle 不可自动化的阻塞与手动截图流程
- [ ] 对等账本、ADR、模块说明与验证证据已更新；未决项与下一步记录在会话收口材料中
- [ ] 未自动提交或推送；等待用户确认后才进入 M1
