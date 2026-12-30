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
| ADR | `adr/0001`–`0010` | 架构决策记录（一决策一文，无独立索引文件） |
| 规格 | [features/m0-foundation/spec.md](./features/m0-foundation/spec.md) | M0 干净骨架、设计系统基座与验证基座 |
| 工单 | `features/m0-foundation/issues/` | M0 逐票垂直切片（`01`–`05`） |
| 规格 | [features/m1-shell-settings-environment/spec.md](./features/m1-shell-settings-environment/spec.md) | M1 壳框架态、设置基础与环境首启 |
| 工单 | `features/m1-shell-settings-environment/issues/` | M1 逐票垂直切片（`01`–`07`） |

## 规划状态

- 已拍板：平台优先级、重写形态、分层 crate 与 UI 模块、状态与异步模型、设计系统基线、命名前缀、协议与移动端连接、数据策略、旧源码归档策略、M1 范围。
- 工作树现状（2026-12-31）：旧 Rune/后端源码已归档到备份（600 个文件）并移出实现目录；M0 `01`–`05` 与 M1 `01`–`07` 已按阻塞边顺序实施并通过收口验证，逐票证据见对应 `issues/` 文件。下一步等待用户确认开启后续业务切片。
