# Adlo（阿洛）— Agent 导航地图

本仓库（`slot-1` 分支）是 Adlo 的**长期 Rune 原生重写**工作区：从零逐步重建桌面 / Web（后续移动端）应用，旧桌面仅作行为 oracle 与回退参考。

## 当前阶段

- **阶段：M0 foundation 01–05 与 M1 shell-settings-environment 01–07 已实现并通过收口验证（2026-12-31）。** 后续业务切片尚未开始，等待用户确认。
- 术语、ADR、架构、设计系统、对等账本、M0/M1 规格与工单位于 `adlo/docs/`；实现前先阅读对应 `features/<slug>/spec.md` 与 `issues/` 下的逐票工单。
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

1. **分支固定 `slot-1`**；不改其它工作树源码，不推送（除非用户明确批准）。
2. **旧版只读**：`main` / `slot-2` 是功能行为 oracle；可以读/运行对照，不可改。
3. **命名**：新体系所有标识统一使用完整前缀 `adlo` / `ADLO_`（crate、二进制、环境变量、CLI、协议字段、配置键）；旧 `adl` 命名只留在备份与 oracle。
4. **对等口径**：功能/工作流等价是硬门槛；视觉/交互允许新设计（起点沿用旧版亮暗中性灰气质），有意差异记录在 `adlo/docs/parity/feature-ledger.md`。
5. **文档口径**：术语、ADR、架构、对等账本、功能规格与工单只写在 `adlo/docs/`（`GLOSSARY.md`、`adr/NNNN-slug.md`、`features/<slug>/spec.md` 与 `issues/NN-slug.md`）；模块级规则就近放模块 `README.md`；不要再创建历史型文档堆。
6. **参考仓库更新**：`references/rune` 与 `references/opencode` 只作参考，更新 pin 需经用户确认并同步 `adlo/Cargo.lock` 与测试。
7. **文档/工具勿凭空扩写**：实现前先读对应规格与工单；目录、命名、依赖方向以 `adlo/docs/architecture/module-layout.md` 为准。

## 文档地图

- `adlo/docs/README.md` — 文档总索引
- `adlo/docs/GLOSSARY.md` — 领域术语与 `_Avoid_` 规范用词
- `adlo/docs/adr/` — 架构决策记录（一决策一文）
- `adlo/docs/architecture/overview.md` — 目标架构与分层
- `adlo/docs/architecture/module-layout.md` — 目录/模块/依赖规则
- `adlo/docs/design-system/README.md` — 设计系统与组件库基线
- `adlo/docs/parity/feature-ledger.md` — 旧版 → 新版功能对等账本
- `adlo/docs/features/m0-foundation/spec.md` 与 `issues/` — M0 基座规格与逐票工单
- `adlo/docs/features/m1-shell-settings-environment/spec.md` 与 `issues/` — M1 壳/设置/环境首启规格与逐票工单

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
```

## 旧遗留说明

旧规则、技能、脚本、历史计划与设计文档已归档到备份目录；不要从 `main` 或备份把旧治理文件直接拷回。需要查阅旧行为时读备份或 `main` 源码。
