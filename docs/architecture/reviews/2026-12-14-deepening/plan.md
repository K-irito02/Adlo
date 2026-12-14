# 执行计划 · 2026-12-14 加深候选

> 状态真源：本文件 + [README.md](./README.md) 的状态表。按顺序推进，每完成一项跑该层验收并单独提交。
>
> 执行状态：01/03/06/07 已落地，02/04/05/08 为部分落地；最终提交号、缺口与审查处置见 [README.md](./README.md)。

## 顺序与理由

| 序 | 候选 | 理由 |
| --- | --- | --- |
| 1 | 06 差异代价分档下沉 | 影响面最小（3 个调用点），先建立绿色基线 |
| 2 | 08 删 pass-through | 纯删除，缩小后续阅读面；与 06 共用 diff 导出面，紧随其后 |
| 3 | 01 终端会话身份 | 终端簇的地基；身份收拢后 02/03 才有稳定的 interface |
| 4 | 02 网格/节奏 module | 依赖 01 的会话归属；顺序不变量与可见性输入一起收 |
| 5 | 03 pane controller | 依赖 01/02 的形状；面板/中心共用后回归面变小 |
| 6 | 05 标签宿主所有权 | 与终端簇独立，放其后避免同时动标签与窗格 |
| 7 | 07 工作区状态 module | 独立于 UI 宿主；adapter 化需要先确认 05 的持久化键归属 |
| 8 | 04 四端 descriptor | 扇出最广（约 250 个方法声明），最后做，便于用前七项验证门禁稳定性 |

## 每项完成定义

1. 行为变化有红绿测试（或删除类改动有门禁/引用检查兜底）。
2. 受影响测试绿：前端 `pnpm --dir adlo/frontend run test -- <相关文件>`；Rust 改动 `cargo test -p <crate>`。
3. 类型与格式：`pnpm --dir adlo/frontend run typecheck`、`format:check`；Rust `cargo fmt --all -- --check`。
4. 文档同步：行为/契约变化更新 `CONTEXT.md`、`GLOSSARY.md`、`docs/architecture/features/*`、ADR（按需）。
5. 提交：`refactor(<scope>): <summary>`，一项一提交。

## 各候选落地要点

### 06 差异代价分档下沉

- `classifyDiffTier` / `profileDiffCost` 从 `regions/right-panel/` 移入 `features/diff-viewer/`（region 反向依赖消失）。
- `DiffViewer` 自己判档：light/degraded 走 MergeView（保留降级选项），heavy 未确认出确认门、已确认走 plain 双栏。
- 调用点只给内容与身份（workspaceId/path），不再各自判档。
- 迁移 `heavyDegradation.test.ts` 的源码断言为行为断言。

### 08 删 pass-through

- `crates/pty/src/traits.rs`：单实现 trait 用具体类型替代。
- `SHELL_MAP` 恒等映射删除，直接走 `ShellKind`。
- `features/diff-viewer/index.ts` barrel 收敛到实际导出面。
- mock 三文件包一个变量合并。

### 01 终端会话身份

- 新增 session registry module（created/live/retired + teardown 策略 + store 投影）。
- `pane.sessionId` 从持久化真相降为投影；`terminalComposite` 不必再擦除。
- 三条 teardown 路径合并为带策略参数的一条。

### 02 网格/节奏 module

- 写入排空 → 网格提交 → 上报的顺序收进一个 module；`applyGrid` 私有化。
- 可见性作为输入参数；删除 `closest('[hidden]')` 窥探。
- 4 处延迟（120/80/rAF/1000）由该 module 统一调度。

### 03 pane controller

- `useTerminalPanel` / `useTerminalView` 的重复动作抽成一份 controller。
- 四个 hook 层中逐字转出的三层收敛；全局 effect 只挂一次。

### 05 标签宿主所有权

- 新增 tab hosting module：location、迁移入口、三条不变量。
- 删除 `shouldHostHideTab` 等重复谓词，消费者改问 module。

### 07 工作区状态 module

- 一个 schema、一份校验、一条剪枝；SQLite 与 localStorage 变 adapter。
- 加字段的改动面从约 20 个文件降到 1 个 schema + 2 adapter。

### 04 四端 descriptor

- 每域一份 descriptor（route/command/不支持语义），生成或校验四端。
- `createForTab` 十个位置参数收成 request 对象。
- parity 脚本从手写清单改为反向校验生成结果。
