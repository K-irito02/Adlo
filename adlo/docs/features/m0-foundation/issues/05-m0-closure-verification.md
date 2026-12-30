# 05: M0 收口验证

**What to build:** 按 M0 验收标准完整跑一遍基座验证，确保归档、workspace、协议联调、设计系统画廊、无头场景、视觉对比、对等账本与模块文档全部有可复核证据；记录未决项后停下等待用户确认进入 M1。

**Blocked by:** 02: 协议 v1 与 Rune 连接状态垂直切片；03: 设计系统基座与组件画廊垂直切片；04: 验证基座、旧 Oracle 自动像素对比与对等账本

**Status:** done (2026-12-31)

- [x] 归档与备份完整性核对完成，新 workspace 可独立构建与测试
- [x] `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全部通过
- [x] wasm32 编译检查通过，或记录明确阻塞原因与安装命令
- [x] 真实 `adlo-server --port 0 --data-dir <temp>` 与 `adlo` 联调：health 200、WebSocket 可连、客户端状态显示连接成功
- [x] `--scene base` 与 `--scene gallery` 的截图与树断言成功，画廊亮暗截图与无障碍 key 断言通过
- [x] 视觉对比脚本生成旧/新/差异报告，或记录旧 Oracle 不可自动化的阻塞与手动截图流程
- [x] 对等账本、ADR、模块说明与验证证据已更新；未决项与下一步记录在会话收口材料中
- [x] 未自动提交或推送；等待用户确认后才进入 M1

**Evidence (2026-12-31):**

- 归档核对 600 文件、关键路径可读；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（65 通过）与 `cargo check -p adlo-rune --target wasm32-unknown-unknown` 均通过。
- 真实服务联调：`adlo-server --port 0 --data-dir <temp>` 生成 `server.json`；`adlo --scene base --theme dark --tree ...` 输出 `titlebar-connection=已连接`、`titlebar-events=事件流: 已连接`、`base-connection-status=已连接`、health `ok/protocolVersion=1`。
- `--scene base`/`gallery` 树断言通过；`cargo test -p adlo-rune --lib` 21 项通过（含 gallery checked/focusable、base 连接、shell 640×480）；gallery 亮暗 golden 与所有 12 张 golden 回归通过。
- 视觉对比：`adlo/docs/parity/visual-parity/report.json`（`status=degraded`，12 cases）；旧 Tauri 桌面无自动无头截图入口，报告与 `scripts/README.md` 给出 `--manual-old` / `--oracle-url` / `--oracle-cmd` 手动/自动旧图路径；脚本测试覆盖有旧图成功路径。
- 账本、AGENTS 当前阶段、文档索引、设计系统状态与 `rune-app/README.md` 等模块说明已更新；ADR 0001–0010 的决策未改变，无需新增或改写 ADR。
- 工单收口时未提交、未推送（`git status --short` 为未跟踪新骨架与 `.gitignore` 变更）；随后用户明确授权提交与推送。M1 `01`–`07` 是在用户本次“读取交接文档并完成相关任务”的直接要求下（交接文档当前目标同时列出 M0 `01`–`05` 与 M1 `01`–`07`）继续实施的，因此未另行停在 M0 收口等待；后续业务切片仍等待用户确认。
