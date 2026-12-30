# 07: M1 收口验证

**What to build:** 按 M1 规格验收标准完整执行一遍收口验证，确保壳、设置、环境依赖与首启向导的协议、界面、场景、视觉对比、对等账本与文档全部有可复核证据；记录未决项后停下等待用户确认，不自动提交或推送。

**Blocked by:** 06: M1 视觉对比、场景回归与对等账本

**Status:** done (2026-12-31)

- [x] `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全部通过
- [x] wasm32 编译检查通过，或记录明确阻塞原因与安装命令
- [x] 真实 `adlo-server` 临时数据根联调覆盖偏好持久化、环境状态与来源、安装卸载任务、首启向导首次启动/完成/重开与跨重启恢复
- [x] 壳、General、Environment、向导的无头树/脚本断言与亮暗截图 golden 通过；640×480 不溢出
- [x] 视觉对比报告生成（或记录旧 Oracle 阻塞与手动流程）；功能对等账本、ADR 与模块文档已更新
- [x] 已移除浏览器依赖在协议、状态、设置、向导、源码 grep 与测试中无新引用（备份与说明除外）
- [x] 记录完整验证证据与未决项；未自动提交或推送，等待用户确认

**Evidence (2026-12-31):**

- 一条命令门禁 `node scripts/check.mjs` 全通过：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 65 项、`node --test scripts/scripts.test.mjs` 6 项、`cargo check -p adlo-rune --target wasm32-unknown-unknown`、6 场景 smoke（78/110/78/115/221/293 elements）、12 张 golden 逐字节匹配。完整输出 `adlo/docs/parity/evidence/final-check.log`。
- 真实服务临时数据根联调：health 200/WebSocket 可连/事件流已连接（`live2-base-tree.json`）；偏好 dark↔light、en-US↔zh-CN 通过服务端 PATCH 与真实 UI 脚本持久化（`live2-settings-general-tree.json`、`live2-settings-interaction.log`）；环境六项、CEF 来源选择/无效自定义错误（`live2-env-invalid.log`）通过；安装/卸载/冲突/取消/失败重试与向导跨重启由服务端 6 项真实进程契约测试覆盖。
- 640×480：`shell_regions_fit_and_do_not_overlap_at_640x480` 通过；无区域溢出/重叠。
- 视觉：`docs/parity/visual-parity/report.json` 12 cases，旧 Oracle 不可自动无头截图 → `status=degraded`，手动/URL/命令旧图流程记录在报告与 `scripts/README.md`；golden 截图 12 张在 `rune-app/tests/golden/`。
- 已移除浏览器依赖：`rg` 对新代码目录无字面量（测试用分段拼接），`scene-smoke.mjs` 对整棵树做去标识断言。
- 文档：`feature-ledger.md` F-01–F-09、各工单 Evidence、AGENTS 当前阶段、docs 索引、设计系统状态、`rune-app/README.md`、四个后端 crate README 与 `scripts/README.md` 已更新；ADR 0001–0010 决策未变更，无需新增 ADR。
- 未决项：旧 Tauri 桌面的自动无头截图 Oracle 尚缺（已给出手动/URL/命令入口）；宿主环境安装不含远程下载器，M1 从 `ADLO_INSTALL_SOURCE_DIR/<dep>` 或有效系统副本真实复制，无源时返回可重试失败；真实桌面 GPU 窗口启动只做构建与 wasm/无头验证，未在本次会话交互式打开 GUI。
- 工单收口时未自动提交或推送；`git status --short` 为未跟踪新骨架、文档与 `.gitignore` 更新。随后用户明确要求“提交并推送到远程”，已按该授权执行（见仓库提交与远程历史）；后续业务切片等待用户确认。
