# 04: 验证基座、旧 Oracle 自动像素对比与对等账本

**What to build:** 交付后续所有切片复用的验证基座：无头场景/脚本/截图辅助与 smoke、旧桌面 Oracle 与新界面的自动像素对比报告脚本（含明确降级与手动输入路径）、快速检查脚本，以及同步 M0 行的功能对等账本，使每次界面与协议变更都有可执行证据。

**Blocked by:** 02: 协议 v1 与 Rune 连接状态垂直切片；03: 设计系统基座与组件画廊垂直切片

**Status:** done (2026-12-31)

- [x] 无头测试辅助覆盖 `--scene`、`--tree`、`--snap`、`--script`（至少点击与断言）、`--size`、`--theme`，并有 smoke 场景
- [x] 视觉对比脚本可对 `base` 与 `gallery`（及后续 M1 场景）生成旧/新/差异图与 `report.json`（像素差异比例、尺寸、布局/文本摘要）
- [x] 视觉对比脚本支持场景、主题、尺寸、旧 Oracle 地址覆盖与手动截图输入；旧 Oracle 不可自动运行时明确降级或报错，不静默成功
- [x] 像素差异默认仅报告不阻断；有意视觉差异登记在功能对等账本
- [x] 脚本自身有成功路径与错误/降级路径测试
- [x] 快速检查脚本串起格式检查、lint、测试与场景 smoke，并能在本地一条命令运行
- [x] 功能对等账本 M0 相关行更新状态与验证证据

**Evidence (2026-12-31):**

- 无头：Rune `--scene/--tree/--snap/--script/--size/--scale` 透传，Adlo 过滤 `--theme`；6 个场景 `base/gallery/shell/settings-general/settings-environment/wizard`；`scripts/scene-smoke.mjs` 全部通过（78/110/78/115/221/293 elements）。真实服务脚本交互证据：`live2-settings-interaction.log`（点击主题/语言后服务端 `light / zh-CN`，树显示中文）、`live2-env-invalid.log`（CEF 无效自定义来源显示 `invalid_path` 行内错误，服务端来源保持 `system`）。
- `scripts/visual-parity.mjs`：默认 6 场景 × 2 主题；输出每个 case 的 `new.png`、`tree.json`、`report.json`，旧图存在时输出 `old.png`/`diff.png`。12 个正式报告写入 `adlo/docs/parity/visual-parity/report.json`；当前旧 Oracle 无自动无头入口，状态为 `degraded` 且给出 `--manual-old` / `--oracle-url` / `--oracle-cmd` 明确流程，不伪造旧图。报告含尺寸、像素差异比例（旧图存在时）、布局/文本摘要。
- `scripts/scripts.test.mjs` 6 项通过：PNG 往返、像素差分、尺寸解析错误、有旧图的成功路径（old/new/diff/report，diffRatio=1）、缺旧图的显式降级、坏 CLI 退出码 2。`node scripts/check.mjs` 全流程通过（fmt、clippy、65 workspace tests、6 脚本 tests、wasm32 check、scene smoke、12 golden）。见 `adlo/docs/parity/evidence/final-check.log`。
- `node scripts/golden.mjs`：12 张 golden 逐字节匹配（哈希见 `adlo/docs/parity/evidence/final-check.log`）。
- 账本 `adlo/docs/parity/feature-ledger.md` 的 F-01–F-09 状态与证据、视觉差异记录已更新。
