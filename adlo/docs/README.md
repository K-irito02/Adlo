# Adlo 文档总索引

> 规则：设计、架构、ADR、对等账本、领域术语、功能规格与工单集中在本目录；模块级约定就近放模块 `README.md`。根目录只保留 `AGENTS.md` 导航地图与 `README.md` 简介。
> 文档按 Matt Pocock 工程技能格式组织：术语使用 `GLOSSARY.md`；ADR 一决策一文（`adr/NNNN-slug.md`）；规格使用 to-spec 模板（`features/<slug>/spec.md`）；工单使用 to-tickets 模板、每票一文件（`features/<slug>/issues/NN-slug.md`），以 `Blocked by` 声明阻塞边、`Status` 记录翻牌状态。

| 区域 | 文件 | 内容 |
| --- | --- | --- |
| 术语 | [GLOSSARY.md](./GLOSSARY.md) | 领域语言与 `_Avoid_` 规范用词 |
| 架构 | [architecture/overview.md](./architecture/overview.md) | 分层、crate、运行时拓扑、协议、状态模型、跨平台边界 |
| 架构 | [architecture/module-layout.md](./architecture/module-layout.md) | 目录、模块职责、依赖方向、文件约定 |
| 设计系统 | [design-system/README.md](./design-system/README.md) | Adlo 主题、token、组件库与验收方式 |
| 对等 | [parity/feature-ledger.md](./parity/feature-ledger.md) | 旧版能力 → 新版切片 → 验证证据账本 |
| ADR | `adr/0001`–`0013` | 架构决策记录（一决策一文，无独立索引文件）；`0011` 为旧版 UI/UX 硬基线，`0012` 为壳 UI 状态持久化，`0013` 为官方大型组件复用与小型 UI 旧版对齐分工 |
| 规格 | [features/m0-foundation/spec.md](./features/m0-foundation/spec.md) | M0 干净骨架、设计系统基座与验证基座 |
| 工单 | `features/m0-foundation/issues/` | M0 逐票垂直切片（`01`–`05`） |
| 规格 | [features/m1-shell-settings-environment/spec.md](./features/m1-shell-settings-environment/spec.md) | M1 壳框架态、设置基础与环境首启 |
| 工单 | `features/m1-shell-settings-environment/issues/` | M1 逐票垂直切片（`01`–`07`） |
| 规格 | [features/m2-legacy-ui-parity/spec.md](./features/m2-legacy-ui-parity/spec.md) | M2 旧版 UI/UX 对等：R0 旧壳 → R1–R8 按可见区域切片 |
| 工单 | `features/m2-legacy-ui-parity/issues/` | M2 R0–R8 逐票工单：R0–R4 已收口，R5–R8 主路径与残差见 ledger Round 28–29 与 `issues/19`–`22` |
| 规格 | [features/m2-legacy-ui-parity/r2-workspace-files-spec.md](./features/m2-legacy-ui-parity/r2-workspace-files-spec.md) | R2 工作区/文件面板八票规格（`issues/04`–`11` 已落地，高级平台延后项见 `issues/12`） |
| 规格 | [features/m2-legacy-ui-parity/r3-changes-panel-spec.md](./features/m2-legacy-ui-parity/r3-changes-panel-spec.md) | R3 变更面板规格：`issues/13`–`15` 已完成；patch review/高级 Git 交互延后至 `issues/16`（blocked by R6/R8） |
| 规格 | [features/m2-legacy-ui-parity/r4-terminal-spec.md](./features/m2-legacy-ui-parity/r4-terminal-spec.md) | R4 终端规格：`issues/17`（真实 PTY/右侧单终端，已完成）、`issues/18`（多标签/分屏/目录/profile/中心终端，当前前沿） |
| 对等 | [parity/oracle/README.md](./parity/oracle/README.md) | 固定 slot-2 commit 的 dev/CDP 证据链与 R0 旧版对照图 |
| 调研 | [research/rune-react-migration.md](./research/rune-react-migration.md) | Rune 官方 React→Rune 迁移指引与 Markdown/Diff 等官方组件复用边界（基于钉版源码/示例的调研报告） |
| Agent | [agents/session-evidence.md](./agents/session-evidence.md) | 会话导出、门禁/live 证据与 Retro 取证规则 |
| Agent | [agents/parallel-worktrees.md](./agents/parallel-worktrees.md) | worktree 池、多代理合并、工具经济性、文档编辑与自动化护栏 |

## 规划状态

- 已拍板：平台优先级、重写形态、分层 crate 与 UI 模块、状态与异步模型、设计系统基线、命名前缀、协议与移动端连接、数据策略、旧源码归档策略、M1 范围，以及 [旧版 UI/UX 硬基线 ADR 0011](./adr/0011-legacy-ui-ux-hard-baseline.md) 与 R0–R8 顺序。
- 工作树现状（2027-01-02）：M0/M1 已完成；M2 R0–R4 已收口，R5–R8 主路径与 Round 29 运行期残差收口已落地（真实 CEF 下载控制/favicon/挂起与链接路由、R6 Harness、R7 插件确定性 live、R8 设置与壳）。逐切片实现、验证计数（Rune 295、golden 120、scene 55、协议 24、domain 31、适配器 281、插件 127、browser-engine 49、cef feature 52、服务端 7 单测 + 36 contract + 1 download_controls + 2 dsh_runtime + 3 harness + 6 plugin、脚本测试 57）、视觉刷新原因与已知残差统一见 [feature-ledger.md](./parity/feature-ledger.md) Round 26–29 与 [issues/](./features/m2-legacy-ui-parity/issues/)；门禁日志见 `parity/evidence/r29-full-check.log`。Agent 证据与 worktree 规则见 `agents/`。R2 平台残差延后到 `issues/12`，R3 patch review/高级 Git 延后到 `issues/16`。

## Agent 技能与迁移调研

- Rune 官方技能已安装到 `.agents/skills/rune/SKILL.md`（来源 [anomalyco/rune 的 `skills/rune/SKILL.md`](https://github.com/anomalyco/rune/blob/dev/skills/rune/SKILL.md)，采集时上游 `dev` commit `b27124079799ab5d5407731666c77e72c2858424`，sha256 `363EA9E83F469B2B60831C488B102C1C311B27278EC4BC5A14614A1843740B35`；与本地钉版 `references/rune` 的 skill 一致）。`.agents/skills/` 与 `.agents/.skill-lock.json` 属本机第三方技能，按仓库约定被忽略、不入库；安装记录在 lock 的 `rune` 项。
- Rune 官方 React→Rune 迁移建议与 Markdown/Diff 等官方组件审计见 [research/rune-react-migration.md](./research/rune-react-migration.md)。
