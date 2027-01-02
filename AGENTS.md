# Adlo（阿洛）— Agent 导航地图

本仓库（`slot-1` 分支）是 Adlo 的**长期 Rune 原生重写**工作区：从零逐步重建桌面 / Web（后续移动端）应用，旧桌面仅作行为 oracle 与回退参考。

## 当前阶段

- **阶段：M2 R0–R4 已收口；R5–R8 主路径与 Round 29 运行期残差收口已落地**：R5a–R5f 浏览器 CEF OSR/新标签页/页面输入与剪贴板/书签历史导航器与拖拽/真实下载控制（暂停/恢复/取消/重下）/真实 favicon 缓存/非活动标签挂起与默认链接路由/共享 profile 如实禁用，R6a/R6c Harness 网络与版本管理/DSH 运行时与 launcher/OpenCode 终端环境注入，R7a/R7b/R7c 插件内核与分类树、CEF 沙箱面板与内容脚本/确定性插件 live，R8a/R8b/R8c 设置搜索/重置/General/Workspace/Shortcuts/About/Storage/Browser/Open-Method/DSH/OpenCode/Network/Environment/通知中心/更新检查。逐项实现落点、验证计数（Rune 295、golden 120、scene 55、协议 24、domain 31、适配器 281、插件 127、browser-engine 49、服务端 7+36+1+2+3+6、cef feature 52、脚本测试 57）、视觉刷新与已知残差唯一见 [feature-ledger.md](adlo/docs/parity/feature-ledger.md) Round 26–29 与 [issues/](adlo/docs/features/m2-legacy-ui-parity/issues/)；门禁日志 `adlo/docs/parity/evidence/r29-full-check.log`。真实 CEF 页面输入/复制/粘贴/下载/暂停恢复取消重下/favicon、系统 DSH open/restart/port-conflict、OpenCode env 与确定性插件 live 证据在 `adlo/docs/parity/evidence/`。未实现能力如实禁用或登记残差，不伪造会话/数据。
- 后续 UI 切片按 [M2 规格](adlo/docs/features/m2-legacy-ui-parity/spec.md) 的 R1–R8 顺序推进；R0a/R0b 的收口工单在 `adlo/docs/features/m2-legacy-ui-parity/issues/`。每个切片先读对应 `features/<slug>/spec.md` 与逐票 `issues/`，旧版 `slot-2` 用 dev + CDP 作为活 Oracle。
- 旧 Rune/后端源码在备份目录（600 个文件，关键路径已核对）；新实现位于 `adlo/crates/` 与 `adlo/rune-app/`。逐票证据见各工单与对等账本，视觉证据见 `adlo/rune-app/tests/golden/` 与 `adlo/docs/parity/visual-parity/`。

## 关键路径

| 路径 | 用途 |
| --- | --- |
| `adlo/` | 新的实现 workspace（Rust + Rune） |
| `adlo/docs/` | 唯一设计/规划/决策文档区（详见 `adlo/docs/README.md`） |
| `adlo/rune-app/` | Rune 应用 crate（`adlo-rune`，可执行文件 `adlo`；M0 建立） |
| `E:/AI-DIGITAL-LIFE/SourceWorkspace`（main）与 `.../slot-2` | 旧 Tauri + React 桌面 oracle（只读参考，不修改） |
| `E:/AI-DIGITAL-LIFE/SourceWorkspace-worktrees/slot-1/references/` | 上游参考仓库：`rune`、`opencode`、`ghostty`、`bklit-ui`（只读参考） |
| `E:/AI-DIGITAL-LIFE/Backup/slot-1工作树分支从零实现为Rune的备份目录` | 旧规则/文档/历史/脚本/旧源码备份（不重新拷回） |

## 不可违反的约定

1. **分支固定 `slot-1`**；不改其它工作树源码，不推送（除非用户明确批准）。当前并行 worktree 经用户授权，但必须遵守 [parallel-worktrees.md](adlo/docs/agents/parallel-worktrees.md)：最多 2 个可复用 worker（保留 target 增量缓存）、不复用同一 target 给不同分支、切片合并且干净后立即 `node adlo/scripts/worktree-gc.mjs --apply`、临时分支只合入 `slot-1`；`main`/`slot-2` 始终只读。
2. **旧版只读**：`main` / `slot-2` 是功能行为 oracle；可以读/运行对照，不可改。当前 2–3 天冲刺经用户明确授权：可把旧版 Rust 后端实现移植/适配进 `adlo-adapters`/`adlo-server`（保持 `adlo`/`ADLO_` 命名与分层边界）；Rune UI 仍从零原生实现，不复制旧 React 组件，设计 token/SVG 图标/文案表/静态资源可复用。
3. **命名**：新体系所有标识统一使用完整前缀 `adlo` / `ADLO_`（crate、二进制、环境变量、CLI、协议字段、配置键）；旧 `adl` 命名只留在备份与 oracle。
4. **对等口径**：旧版 UI/UX 是硬基线（[ADR 0011](adlo/docs/adr/0011-legacy-ui-ux-hard-baseline.md)）：布局几何、颜色、字体/图标、文案、键位与鼠标/键盘/焦点流程须等价；React DOM/CSS 或抗锯齿无需逐像素一致。未实现能力按 ADR 明确禁用/空态，不伪造数据；任何有意差异登记到 `adlo/docs/parity/feature-ledger.md`。
5. **文档口径**：术语、ADR、架构、对等账本、功能规格与工单只写在 `adlo/docs/`（`GLOSSARY.md`、`adr/NNNN-slug.md`、`features/<slug>/spec.md` 与 `issues/NN-slug.md`）；模块级规则就近放模块 `README.md`；不要再创建历史型文档堆。
6. **参考仓库更新**：`references/rune` 与 `references/opencode` 只作参考，更新 pin 需经用户确认并同步 `adlo/Cargo.lock` 与测试。
7. **文档/工具勿凭空扩写**：实现前先读对应规格与工单；目录、命名、依赖方向以 `adlo/docs/architecture/module-layout.md` 为准。
8. **组件复用与旧版对齐**：大型核心组件（Markdown、Diff、代码编辑器、Tree/Table、Dialog/Menu 等）优先评估并复用 Rune 官方/rune-kit 组件或示例；小型 UI（搜索条、标签行、工具条、按钮等）按 ADR 0011 用 `slot-2` dev + CDP 实测基线对齐，不采用官方默认皮肤替代旧版。取舍与适配见 [ADR 0013](adlo/docs/adr/0013-official-components-and-legacy-ui.md)。

## 文档地图

- `adlo/docs/README.md` — 文档总索引
- `adlo/docs/GLOSSARY.md` — 领域术语与 `_Avoid_` 规范用词
- `adlo/docs/adr/` — 架构决策记录（一决策一文）
- `adlo/docs/adr/0013-official-components-and-legacy-ui.md` — 大型组件优先 Rune 官方、小型 UI 对齐旧版的分工
- `adlo/docs/architecture/overview.md` — 目标架构与分层
- `adlo/docs/architecture/module-layout.md` — 目录/模块/依赖规则
- `adlo/docs/design-system/README.md` — 设计系统与组件库基线
- `adlo/docs/parity/feature-ledger.md` — 旧版 → 新版功能对等账本
- `adlo/docs/features/m0-foundation/spec.md` 与 `issues/` — M0 基座规格与逐票工单
- `adlo/docs/features/m1-shell-settings-environment/spec.md` 与 `issues/` — M1 壳/设置/环境首启规格与逐票工单
- `adlo/docs/features/m2-legacy-ui-parity/spec.md` 与 `issues/` — M2 R0–R8 切片；R0–R4 已收口，R5–R8 主路径与残差见 ledger Round 28–29 与 `issues/19`–`22`；延后项 `issues/12`、`issues/16`
- `adlo/docs/features/m2-legacy-ui-parity/r2-workspace-files-spec.md` — R2 工作区/文件面板八票规格；工单 `issues/04`–`11`，延后项 `issues/12`
- `adlo/docs/features/m2-legacy-ui-parity/r3-changes-panel-spec.md` — R3 变更面板规格；工单 `issues/13`–`15`，延后项 `issues/16`
- `adlo/docs/features/m2-legacy-ui-parity/r4-terminal-spec.md` — R4 终端规格；`issues/17` 已完成，`issues/18` 已收口
- `adlo/docs/parity/oracle/README.md` — 旧版 slot-2 dev/CDP 证据链与 R0 对照图
- `adlo/docs/agents/session-evidence.md` — 会话导出、gate/live 证据与 Retro 取证规则
- `adlo/docs/agents/parallel-worktrees.md` — worktree 池、多代理合并、工具经济性、文档编辑与自动化护栏
- `adlo/docs/research/rune-react-migration.md` — Rune 官方 React→Rune 迁移指引与 Markdown/Diff 官方组件复用调研

本机已安装 Rune 官方技能 `.agents/skills/rune/SKILL.md`（来自 anomalyco/rune `skills/rune`，记录于 `.agents/.skill-lock.json`；`skills/` 与 lock 按仓库约定不入库）。

## 常用命令（新骨架建立后生效）

```powershell
cd adlo
cargo check -p adlo-rune
cargo test -p adlo-rune --lib
cargo clippy -p adlo-rune --all-targets -- -D warnings
node scripts/scene-smoke.mjs     # 无头场景树与 accessibility smoke
node scripts/golden.mjs          # 截图 golden 回归（--update 需在账本说明）
node scripts/visual-parity.mjs   # 旧/新/差分报告；旧 Oracle 不可用时明确降级
node scripts/check.mjs           # 格式/lint/测试/wasm/场景/golden 一条命令
node scripts/check.mjs --fast  # 内循环：file-size guard + fmt + clippy + rune lib 测试
node scripts/run-logged.mjs --name <name> -- <command...>  # 长命令落盘并只回显尾部
node scripts/worktree-gc.mjs [--apply]  # 清理已合并且干净的 worker worktree + target
pnpm --dir adlo run retro:export  # 脱敏导出当前会话（或 OPENCODE_SESSION_ID）
```

## 旧遗留说明

旧规则、技能、脚本、历史计划与设计文档已归档到备份目录；不要从 `main` 或备份把旧治理文件直接拷回。需要查阅旧行为时读备份或 `main` 源码。
