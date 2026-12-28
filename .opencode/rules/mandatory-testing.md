---
description: End-of-work acceptance flow: mandatory red-green testing procedure, auto-triggered after code changes
alwaysApply: true
---

# 结束验收流程（强制红绿测试）

> 命令默认在 `adlo/` 执行；在仓库根执行时，前端命令用 `pnpm --dir adlo/frontend ...`，adlo 脚本用 `pnpm --dir adlo run ...`。命令清单、验收步骤、修复约束与失败处理以 [quality-gates.md](./quality-gates.md) 为唯一真源；测试用例强度、变异自检与测试补充约定同见 quality-gates。

## 核心原则

任何代码变更完成后自动触发结束验收流程；主观 UI/UX 验收仍由用户完成。完成代码、Bug 修复、新功能、重构或依赖变更后不得跳过验收。

## 变更层级与测试范围

| 层级 | 适用范围 | 测试范围 |
| --- | --- | --- |
| **L1 轻量级** | 纯文案/注释、非 schema 配置、不改层叠/布局的纯 CSS token 值 | 格式检查 + Lint |
| **L2 模块级** | 单个 util/Hook/组件/Rust 函数修改 | 格式 + Lint + 类型检查 + 变更模块相关测试 |
| **L3 全量级** | 架构变更、IPC 契约、Store 切片、Rust crate 核心、新增功能 | 格式 + Lint + 类型检查 + 全部测试 |

1. 先按 `git diff` / 文件变更列表评估影响范围；不确定时升级层级；前后端分别按各自最高层级执行。
2. CSS 选择器 / 层叠 / 布局 / 主题覆盖变更不属于 L1：至少 L2，并按 [desktop-ui-verification.md](./desktop-ui-verification.md) 做亮暗两套计算样式取证（`ui-probe.mjs` 或内置 browser 工具读 `getComputedStyle`），不靠截图或肉眼。
3. 日常只跑受影响测试：前端 `pnpm --dir frontend run test -- <pattern>` 或 `check:changed`，Rust `cargo test -p <crate> [filter]`；全量（`check:full`、`cargo test --workspace`、`cargo tauri build` 等）执行前必须通知用户并取得批准。
4. 桌面 E2E 按需（桌面-only 交互或用户要求）另行运行，不属于 `check:all`，流程见技能 `desktop-e2e-wdio`。

## 测试材料与补充约定

- 材料不足时自动生成并同时满足：基于真实类型定义、覆盖常规路径与边界路径、基于真实操作流；禁止为通过测试裁剪字段、简化逻辑或回避复杂路径。需要外部服务/API mock、复杂业务编排或无法从类型推断的数据时先询问用户。
- 新增行为/UI 用例须先确认修复前会变红（或做变异自检）；jsdom 看不到的焦点/布局/层叠属性不得作为唯一断言依据，真实浏览器验证按 [desktop-ui-verification.md](./desktop-ui-verification.md)。
- 异步拉取后读 store、Store 测试种子、Portal 断言、异步渲染就绪与临时目录隔离等强制测试约定见 [quality-gates.md](./quality-gates.md#测试补充约定)。

## 禁止行为

- 跳过验收流程直接标记完成；只运行部分测试而忽略失败。
- 类型检查有错误仍继续；故意简化测试材料使其通过。
- 使用 `requestAnimationFrame` 等异步包装绕过检测；修复工具报告的问题时引入无关改动。

## 相关文件

- [quality-gates.md](./quality-gates.md) — 命令、验收步骤、修复约束、失败处理与测试补充约定
- [desktop-ui-verification.md](./desktop-ui-verification.md) — CSS 计算样式、真实浏览器与 jsdom 断言边界
- [dev-rules.md](./dev-rules.md) — 代理交互与执行规则
- [error-handling.md](./error-handling.md) — 错误处理
