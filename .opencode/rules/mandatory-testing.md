---
description: End-of-work acceptance flow: mandatory red-green testing procedure, auto-triggered after code changes
alwaysApply: true
---

# 结束验收流程（强制红绿测试）

> 命令默认在 `adlo/` 执行；在仓库根执行时用 `pnpm --dir adlo run ...`。命令清单、验收步骤、修复约束与失败处理以 [quality-gates.md](./quality-gates.md) 为唯一真源；测试用例强度、变异自检与测试补充约定同见 quality-gates。

## 核心原则

任何代码变更完成后自动触发结束验收流程；主观 UI/UX 验收仍由用户完成。完成代码、Bug 修复、新功能、重构或依赖变更后不得跳过验收。

## 变更层级与测试范围

| 层级 | 适用范围 | 测试范围 |
| --- | --- | --- |
| **L1 轻量级** | 纯文案/注释、非 schema 配置、纯文档/脚本注释 | 格式/静态门禁（`check:fast`、`cargo fmt`；文档改动加 `check:repo`） |
| **L2 模块级** | 单个 Rust 函数/模块、Rune 状态模块或单个脚本修复 | 格式 + lint + 受影响 crate/脚本测试 + `check:fast` |
| **L3 全量级** | 架构变更、HTTP/WS 合约、CEF 线协议、存储迁移、跨 crate/Rune 功能 | 完整验收（`check:repo` + `test:scripts` + 全量/获批 `check:all` + `e2e:rune`） |

1. 先按 `git diff` / 文件变更列表评估影响范围；不确定时升级层级；后端与 Rune 壳分别按各自最高层级执行。
2. 主题 token / 布局 / Rune 界面变更不属于 L1：至少 L2，并按 [desktop-ui-verification.md](./desktop-ui-verification.md) 做无头场景与人工视觉验收，不靠截图或肉眼臆测结构。
3. 日常只跑受影响测试：Rust `cargo test -p <crate> [filter]`、脚本 `pnpm run test:scripts`、静态 `pnpm run check:fast`；全量（`cargo test --workspace`、`cargo clippy --workspace`、`check:all`）执行前必须通知用户并取得批准。
4. 桌面无头 E2E 按需（Rune 界面/启动流程改动或用户要求）运行 `pnpm run e2e:rune`，不属于 `check:all`，流程见技能 `desktop-e2e-wdio`。

## 测试材料与补充约定

- 材料不足时自动生成并同时满足：基于真实类型定义、覆盖常规路径与边界路径、基于真实操作流；禁止为通过测试裁剪字段、简化逻辑或回避复杂路径。需要外部服务/API mock、复杂业务编排或无法从类型推断的数据时先询问用户。
- 新增行为/UI 用例须先确认修复前会变红（或做变异自检）；Rune 原生界面用 `cargo test -p adlo-rune --lib` 与无头场景覆盖，真实窗口的焦点/布局/视觉结论交用户验收。
- 异步拉取后读状态、临时目录隔离、真实端点测试与无头场景约定见 [quality-gates.md](./quality-gates.md#测试补充约定)。

## 禁止行为

- 跳过验收流程直接标记完成；只运行部分测试而忽略失败。
- 类型/格式检查有错误仍继续；故意简化测试材料使其通过。
- 修复工具报告的问题时引入无关改动。

## 相关文件

- [quality-gates.md](./quality-gates.md) — 命令、验收步骤、修复约束、失败处理与测试补充约定
- [desktop-ui-verification.md](./desktop-ui-verification.md) — Rune 界面与无头场景验证
- [dev-rules.md](./dev-rules.md) — 代理交互与执行规则
- [error-handling.md](./error-handling.md) — 错误处理
