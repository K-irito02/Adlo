# 2026-12-14 · 加深深度审查

> 摘要：以最近 200 次提交的热点为范围（终端、重型差异、工作区作用域状态、四端桥接、标签宿主），产出 8 个 deepening 候选，顶部建议先做 06（差异代价分档下沉到 DiffViewer）。

## 怎么看

- 报告：[architecture-review.html](./architecture-review.html)（暗主题，自包含；Tailwind 与 Mermaid 走 CDN，图形需联网渲染）。
- 每条候选都含：before/after 图、files、problem / solution、wins，以及「用大白话说」与「after 之后怎么验」两段，方便落地后逐项复核。
- 报告里的 `file:line` 以 `slot-1 @ 8c9db9257`（v0.1.6 之后）为准。

## 候选与状态

| # | 候选 | 强度 | 依赖类型 | 状态 |
| --- | --- | --- | --- | --- |
| 01 | 终端会话「活着」只留一个 owner | Strong | in-process | 已落地（53fb5cf1c；`sessionId` 不再落盘，299d1c26a） |
| 02 | 写入/解析/改网格/上报收进一个 module | Strong | in-process | 部分：可见性/预算 9bb7957e2、写入合批/首屏/账本 61a5a9b8b 已归 module；网格提交与上报仍在池，可见性仍用 `closest` 判定 |
| 03 | 面板与中心共用一个 pane controller | Worth exploring | in-process | 已落地（窗格动作 4b8f44b83；`useTerminalPaneController` f24a5a634） |
| 04 | 四端接缝保留，手写扇出收回 descriptor | Worth exploring | ports & adapters | 部分：域清单与 parity 反向校验 325125a42；descriptor 只覆盖端文件映射（无 route/command），四端仍手写 |
| 05 | 标签宿主所有权收进一个 module | Strong | in-process | 部分：66→1 谓词（e9a5028f6/5f68b7fa3/05b9190f1）；迁移仍在 `centerActions`，launcher 不变量在 `centerTabsSlice` |
| 06 | 差异代价分档下沉到 DiffViewer | Strong | in-process | 已落地（3b41fb973；调用点改问 `shouldSkipChangeOutline`，15168c7de） |
| 07 | 工作区作用域状态：一个 schema、一条剪枝 | Strong | ports & adapters | 已落地（ad5a8d57b；Rust `workspace_scoped_state` + 前端 store b671d80e8；BranchGraph 经 hook 消费 809b8ccc9） |
| 08 | 删掉单实现 trait 与恒等映射 | Speculative | in-process | 部分/取舍：trait + SHELL_MAP 已删（ff7b692cf）；barrel 作为公开边界保留，mock-shared-* 未合并 |

状态取值：未开始 / 进行中（分支名）/ 已落地（提交）/ 已否决（ADR 或理由）。

## 本轮范围与依据

- 范围推断：`git log --oneline -200` 的文件热点（终端输出链路、heavy diff、分支标签持久化、四端桥接与标签托管）。
- 未覆盖：插件面板内部细节、发布脚本、浏览器 favicon/书签链路、环境依赖与 harness 版本（本轮只作为旁证出现）。
- 决策约束已核对：ADR-0001 / 0031 / 0043（标签宿主）、ADR-0050 / 0051 / 0052（终端）、`workspace-scoped-state.md`、`bridge-four-implementation-pattern.md`。冲突与同向关系写在各候选卡片下方。

## 下一步

1. 8 个候选的状态以上表为准：01/03/06/07 已落地；02/04/05/08 仍有架构缺口（表中写明），不再宣称完整。
2. 复验按报告内每张卡片的「after 之后，请这样验」：先跑 `pnpm --dir adlo/frontend run check:changed`，再按卡片走桌面 / 浏览器两套手工链路。
3. 结论按需落 ADR / `GLOSSARY.md`。

## 最终审查复核（2026-12-14）

双轴审查（Standards / Spec）后的处置：

- **已修**：01 的 `sessionId` 改为写盘投影剥离（`299d1c26a`）；07 的 `WorkspaceScopedStore` 接上 BranchGraph（`809b8ccc9`）；06 的调用点不再自行组合 `profileDiffCost + classifyDiffTier`（`15168c7de`）；`terminal.md` / `diff-viewer.md` / 本目录 README 的漂移；`isCenterTab` 同名两义、两个 pacing 上限重名、无生产者的 `data-terminal-hidden` 分支（`61509ef13`）。
- **仍为架构缺口**（上表已按事实标为「部分」）：02 的网格提交/上报仍在池；04 的 descriptor 不含 route/command、四端仍手写；05 的迁移入口与三条不变量仍分散在 `centerActions` / `centerTabsSlice`；08 的 mock-shared-* 未合并、barrel 仍是公开边界。这些都需要独立一轮重构，不适合夹在审查修正里。
