# 2026-12-14 · 加深深度审查

> 摘要：以最近 200 次提交的热点为范围（终端、重型差异、工作区作用域状态、四端桥接、标签宿主），产出 8 个 deepening 候选，顶部建议先做 06（差异代价分档下沉到 DiffViewer）。

## 怎么看

- 报告：[architecture-review.html](./architecture-review.html)（暗主题，自包含；Tailwind 与 Mermaid 走 CDN，图形需联网渲染）。
- 每条候选都含：before/after 图、files、problem / solution、wins，以及「用大白话说」与「after 之后怎么验」两段，方便落地后逐项复核。
- 报告里的 `file:line` 以 `slot-1 @ 8c9db9257`（v0.1.6 之后）为准。

## 候选与状态

| # | 候选 | 强度 | 依赖类型 | 状态 |
| --- | --- | --- | --- | --- |
| 01 | 终端会话「活着」只留一个 owner | Strong | in-process | 已落地（53fb5cf1c；`sessionId` 不再落盘 299d1c26a；WS `knownSessions` 仅为连接去重，d4a0a74d7） |
| 02 | 写入/解析/改网格/上报收进一个 module | Strong | in-process | 已落地（写入节奏 61a5a9b8b、网格提交/上报 f980c1aa2；可见性改为渲染侧显式输入、四个延迟收进 `terminalTiming`，本轮） |
| 03 | 面板与中心共用一个 pane controller | Worth exploring | in-process | 已落地（窗格动作 4b8f44b83；`useTerminalPaneController` f24a5a634） |
| 04 | 四端接缝保留，手写扇出收回 descriptor | Worth exploring | ports & adapters | 已落地（域清单 325125a42；http route 5aa4138ec；Tauri command module 归属 + 双向校验 d4a0a74d7；仍以校验代替生成） |
| 05 | 标签宿主所有权收进一个 module | Strong | in-process | 已落地（谓词 e9a5028f6/5f68b7fa3/05b9190f1；`tabHosting` + 不变量 2ff5c8043；dsh 入口与剪枝 launcher d4a0a74d7） |
| 06 | 差异代价分档下沉到 DiffViewer | Strong | in-process | 已落地（3b41fb973；调用点改问 `shouldSkipChangeOutline`，15168c7de） |
| 07 | 工作区作用域状态：一个 schema、一条剪枝 | Strong | ports & adapters | 已落地（ad5a8d57b；Rust `workspace_scoped_state` + 前端 store b671d80e8；BranchGraph 经 hook 消费 809b8ccc9） |
| 08 | 删掉单实现 trait 与恒等映射 | Speculative | in-process | 已落地（trait + SHELL_MAP ff7b692cf；diff-viewer barrel 删除 c1fbe82c9；mock-shared-* 是三个状态域模块，不再合并） |

状态取值：未开始 / 进行中（分支名）/ 已落地（提交）/ 已否决（ADR 或理由）。

## 本轮范围与依据

- 范围推断：`git log --oneline -200` 的文件热点（终端输出链路、heavy diff、分支标签持久化、四端桥接与标签托管）。
- 未覆盖：插件面板内部细节、发布脚本、浏览器 favicon/书签链路、环境依赖与 harness 版本（本轮只作为旁证出现）。
- 决策约束已核对：ADR-0001 / 0031 / 0043（标签宿主）、ADR-0050 / 0051 / 0052（终端）、`workspace-scoped-state.md`、`bridge-four-implementation-pattern.md`。冲突与同向关系写在各候选卡片下方。

## 下一步

1. 8 个候选均已落地；02 的可见性输入与延迟统一已补齐（`applyGrid` 保留为挂载入口，排队实现归 committer）。
2. 复验按报告内每张卡片的「after 之后，请这样验」：先跑 `pnpm --dir adlo/frontend run check:changed`，再按卡片走桌面 / 浏览器两套手工链路。
3. 结论按需落 ADR / `GLOSSARY.md`。

## 审查与第二轮收口（2026-12-14）

双轴审查（Standards / Spec）后的处置：

- **审查修正**：01 的 `sessionId` 改为写盘投影剥离（`299d1c26a`）；07 的 `WorkspaceScopedStore` 接上 BranchGraph（`809b8ccc9`）；06 的调用点不再自行组合画像与分档（`15168c7de`）；文档漂移、`isCenterTab` 同名两义、pacing 上限重名、无生产者的 `data-terminal-hidden` 分支（`61509ef13`）。
- **第二轮补齐**：02 抽出 `TerminalGridCommitter`（`f980c1aa2`）；05 迁移模块改名 `tabHosting`，活动标签钳制与「中心永不为空」收进 `tabLocation`（`2ff5c8043`）；08 删除 diff-viewer barrel（`c1fbe82c9`）；04 descriptor 增加 http route 前缀声明与反向校验（`5aa4138ec`）。
- **保留判断**：`mock-shared-{pty,workspace,patch}.ts` 各自拥有状态，不是 pass-through，故不合并；可见性仍由 `terminalOutputPacing` 按 DOM 语义（`hidden` / `aria-hidden`）判定，是这一条链路的单一 owner。

## 第三轮复审与处置（2026-12-15）

第二轮双轴复审后的修正（提交 `d4a0a74d7`）：

- **Spec**：01 明确 WS `knownSessions` 只做连接去重（不再算第二份存活真相）；04 增加 `tauriModules` 归属与 `generate_handler` 双向校验（route / command / 不支持语义三类信息齐备）；05 的 dsh 绑定入口与 `pruneWiring` launcher 规则改用 `tabHosting` / `ensureNonEmptyTabs`；01 的 pane→session / dims 测试专用 API 删除。
- **Standards**：分支标签 adapter 注释与「缺 set 只读」行为对齐；`webglAddon` 收窄为 `WebglAddon`；`check-source-assertions` 的 `default:` 豁免收窄为 `m.X` 形式；`check-doc-source-paths` 支持 `module.member` 符号校验、标记只豁免单行；diff-viewer 的 `getHeavyPreviewPanes` 接回生产渲染；`heavyPreviewConfirm` 改为淘汰最旧而非整表清空；review-judgements #19 为轮次审查快照加例外。
- **仍保留**：无（02 的可见性与延迟统一已在本轮补齐；`applyGrid` 仍是挂载侧公共入口，排队逻辑归 `TerminalGridCommitter`）。
- **02 收口（2026-12-15）**：右面板把 `activeRightTool` / `collapsed` 作为 `hostVisible` 传入窗格，`terminalHostVisibility` 登记显式状态；`terminalOutputPacing` 只叠加 `document.hidden`，删除 `closest` 探测；120/80/1000/rAF 收进 `terminalTiming`。
