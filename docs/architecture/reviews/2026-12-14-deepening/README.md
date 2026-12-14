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
| 02 | 写入/解析/改网格/上报收进一个 module | Strong | in-process | 已落地（部分：可见性与解析预算独立，9bb7957e2；写入合批/网格提交/定时器保留在原位） |
| 03 | 面板与中心共用一个 pane controller | Worth exploring | in-process | 已落地（部分：窗格动作与全局 effect，4b8f44b83；hook 层仍按面板/中心拆分） |
| 04 | 四端接缝保留，手写扇出收回 descriptor | Worth exploring | ports & adapters | 已落地（部分：createForTab request 对象、mediaSession/update 不支持语义单一实现、parity 映射修正，9cb54c04c + 67af36a94；descriptor 生成全量四端未做） |
| 05 | 标签宿主所有权收进一个 module | Strong | in-process | 已落地（部分：宿主判定单一 module；store 侧判定已改问它，bc258a6e5/e9a5028f6；界面组件内联判定与中心不变量待收） |
| 06 | 差异代价分档下沉到 DiffViewer | Strong | in-process | 已落地（3b41fb973） |
| 07 | 工作区作用域状态：一个 schema、一条剪枝 | Strong | ports & adapters | 已落地（部分：前端信封与单桶校验统一，ad5a8d57b；Rust schema/剪枝与 adapter 化未动） |
| 08 | 删掉单实现 trait 与恒等映射 | Speculative | in-process | 已落地（部分：PTY trait + SHELL_MAP，ff7b692cf；barrel 与 mock 三件按删除测试保留） |

状态取值：未开始 / 进行中（分支名）/ 已落地（提交）/ 已否决（ADR 或理由）。

## 本轮范围与依据

- 范围推断：`git log --oneline -200` 的文件热点（终端输出链路、heavy diff、分支标签持久化、四端桥接与标签托管）。
- 未覆盖：插件面板内部细节、发布脚本、浏览器 favicon/书签链路、环境依赖与 harness 版本（本轮只作为旁证出现）。
- 决策约束已核对：ADR-0001 / 0031 / 0043（标签宿主）、ADR-0050 / 0051 / 0052（终端）、`workspace-scoped-state.md`、`bridge-four-implementation-pattern.md`。冲突与同向关系写在各候选卡片下方。

## 下一步

1. 8 个候选都已动过：01、06 完整落地；02、03、04、05、07、08 为部分落地（各自缺口写在上表）。剩余深化按 [plan.md](./plan.md) 的「各候选落地要点」继续：04 的 descriptor 生成、07 的 adapter 化、02 的写入合批/网格提交、03 的 hook 收敛、05 的 66 处内联判定、08 的 barrel/mock 清理。
2. 每项完成跑该层验收并单独提交，完成后把上表状态改成「已落地（提交）」。
3. 结论按需落 ADR / `GLOSSARY.md`。
