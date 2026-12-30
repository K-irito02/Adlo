# 06: M1 视觉对比、场景回归与对等账本

**What to build:** 扩展无头场景与截图回归覆盖 M1 的壳、General、Environment 与首启向导，并让旧 Oracle 自动像素对比生成这些场景的 old/new/diff 报告；把有意视觉差异登记到功能对等账本，并更新 M1 相关账本状态、验证证据与模块说明。

**Blocked by:** 01: 壳区域框架态垂直切片；02: 设置导航、General 与偏好持久化垂直切片；03: 环境依赖状态、来源选择与 CEF 四来源垂直切片；04: 环境安装与卸载异步任务垂直切片；05: 首启环境向导垂直切片

**Status:** done (2026-12-31)

- [x] 无头场景覆盖 shell、settings-general、settings-environment 与 wizard，并含亮暗主题、交互脚本与截图 golden
- [x] 视觉对比脚本对 M1 场景生成 old/new/diff 与 `report.json`（旧 Oracle 可用则自动执行，否则按文档走手动/降级路径并记录）
- [x] 有意视觉差异登记在功能对等账本（场景与原因），无意漂移被修正
- [x] 功能对等账本 F-01 至 F-09 等 M1 相关行的状态与验证证据更新
- [x] 新模块与目录的职责、入口与测试命令说明补齐

**Evidence (2026-12-31):**

- 场景：`base`、`gallery`、`shell`、`settings-general`、`settings-environment`、`wizard` 均已注册；每个场景有 fixture 树、`--theme` 亮暗运行和 golden；交互脚本证据见 `adlo/docs/parity/evidence/settings-general-interaction.json`、`adlo/docs/parity/evidence/env-ced-invalid-custom.json` 与 `adlo/docs/parity/evidence/live2-settings-interaction.log` / `live2-env-invalid.log`。
- 视觉对比：`node scripts/visual-parity.mjs --out docs/parity/visual-parity` 生成 12 个 M1/M0 场景/主题的 `new.png`、`tree.json`、`report.json` 与顶层 `report.json`。旧 Tauri 桌面 Oracle 当前不可自动无头截图，报告明确 `status=degraded`、`oracle.status=unavailable`，并记录 `--manual-old` / `--oracle-url` / `--oracle-cmd` 流程；不写伪造 old/diff。有旧图时的 old/new/diff 成功路径由 `scripts/scripts.test.mjs` 覆盖。
- 账本：F-01–F-09 全部更新为「对等（已验证）」并附证据；视觉差异记录列出六类场景的新 Rune 细线框架、Inter 排版、紧凑右栏基线、ASCII 工具标记、环境行单列滚动与向导叠层原因。
- 模块说明补齐：`rune-app/README.md`；四个后端 crate 的 README；`scripts/README.md`；各源码模块 `//!` 说明。AGENTS 当前阶段、`adlo/docs/README.md` 与设计系统状态已同步。
