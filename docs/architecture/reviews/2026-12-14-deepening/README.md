# 2026-12-14 · 加深深度审查

> 摘要：以最近 200 次提交的热点为范围（终端、重型差异、工作区作用域状态、四端桥接、标签宿主），产出 8 个 deepening 候选，顶部建议先做 06（差异代价分档下沉到 DiffViewer）。

## 怎么看

- 报告：[architecture-review.html](./architecture-review.html)（暗主题，自包含；Tailwind 与 Mermaid 走 CDN，图形需联网渲染）。
- 每条候选都含：before/after 图、files、problem / solution、wins，以及「用大白话说」与「after 之后怎么验」两段，方便落地后逐项复核。
- 报告里的 `file:line` 以 `slot-1 @ 8c9db9257`（v0.1.6 之后）为准。

## 候选与状态

| # | 候选 | 强度 | 依赖类型 | 状态 |
| --- | --- | --- | --- | --- |
| 01 | 终端会话「活着」只留一个 owner | Strong | in-process | 已落地（53fb5cf1c） |
| 02 | 写入/解析/改网格/上报收进一个 module | Strong | in-process | 已落地（可见性与预算 9bb7957e2；写入合批/首屏/字节账本/rAF 由 `TerminalWritePacer` 拥有 61a5a9b8b；网格提交归池、resize 去抖归 `terminalResizeController`） |
| 03 | 面板与中心共用一个 pane controller | Worth exploring | in-process | 已落地（窗格动作 4b8f44b83；`useTerminalPaneController` 统一组合 tab 动作 / 窗格动作 / 菜单 f24a5a634） |
| 04 | 四端接缝保留，手写扇出收回 descriptor | Worth exploring | ports & adapters | 已落地（`createForTab` request 对象、mediaSession/update 共享不支持端 9cb54c04c/67af36a94；域清单 `bridge-domains.json` + parity 反向校验 325125a42） |
| 05 | 标签宿主所有权收进一个 module | Strong | in-process | 已落地（宿主判定单一 module e9a5028f6；store 与 hook/helper 的判定全部改问它 5f68b7fa3/05b9190f1） |
| 06 | 差异代价分档下沉到 DiffViewer | Strong | in-process | 已落地（3b41fb973） |
| 07 | 工作区作用域状态：一个 schema、一条剪枝 | Strong | ports & adapters | 已落地（前端信封 ad5a8d57b；Rust `workspace_scoped_state` 与前端 `WorkspaceScopedStore` b671d80e8） |
| 08 | 删掉单实现 trait 与恒等映射 | Speculative | in-process | 已落地（PTY trait + SHELL_MAP ff7b692cf；barrel 保留为唯一懒加载接缝，mock-shared-* 保留为四端组合入口） |

状态取值：未开始 / 进行中（分支名）/ 已落地（提交）/ 已否决（ADR 或理由）。

## 本轮范围与依据

- 范围推断：`git log --oneline -200` 的文件热点（终端输出链路、heavy diff、分支标签持久化、四端桥接与标签托管）。
- 未覆盖：插件面板内部细节、发布脚本、浏览器 favicon/书签链路、环境依赖与 harness 版本（本轮只作为旁证出现）。
- 决策约束已核对：ADR-0001 / 0031 / 0043（标签宿主）、ADR-0050 / 0051 / 0052（终端）、`workspace-scoped-state.md`、`bridge-four-implementation-pattern.md`。冲突与同向关系写在各候选卡片下方。

## 下一步

1. 8 个候选均已落地，状态与提交见上表。02/03/04/05/07 的收尾提交集中在 `61a5a9b8b`–`f24a5a634`。
2. 复验按报告内每张卡片的「after 之后，请这样验」：先跑 `pnpm --dir adlo/frontend run check:changed`（含 bridge parity、tab 持久化断言与受影响 vitest），再按卡片走桌面 / 浏览器两套手工链路。
3. 08 的取舍已记录：`features/diff-viewer/index.ts` 是单一懒加载接缝（动态 import 需要它），`mock-shared-{pty,patch}.ts` 是四端 mock 组合入口——删除会让懒加载与 mock 组合失去单一入口，故保留而非“遗留未做”。
4. 结论按需落 ADR / `GLOSSARY.md`。
