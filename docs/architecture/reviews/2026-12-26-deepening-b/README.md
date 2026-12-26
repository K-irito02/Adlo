# 2026-12-26 晚 · 加深深度审查

> 摘要：按台账 `open` 项（18 项全部重验 + 环境依赖 / 工作区与检索域复核），产出 3 个 Strong 候选：01 `/env/status` 活动任务轮询复用依赖快照（B-29）、02 安装归档流式写盘 + 校验（B-31）、03 `first_commit_year` 取根提交年 + 统一 git 封装 + 浏览器预览补路由（B-43）。顶部建议先做 03。

## 怎么看

- 报告：[architecture-review.html](./architecture-review.html)（暗主题，自包含；Tailwind 与 Mermaid 走 CDN，图形需联网渲染）。
- 每条候选都含：before/after 图（滚轮缩放 / 拖拽 / 双击复位 / 放大灯箱）、files、problem / solution、wins，以及「用大白话说」与「after 之后，请这样验」两段，方便落地后逐项复核。
- 报告里的 `file:line` 以 `slot-2 @ 010f768e0`（2026-12-26 晚）为准。
- 进度文件：`docs/architecture/deepening/2026-12/progress-2026-12-26-230650.md`（候选卡、实测数字与后续决策落盘于此）。

## 候选与状态

| # | 候选 | 强度 | 依赖类型 | 状态 |
| --- | --- | --- | --- | --- |
| 01 | `/env/status` 活动任务轮询复用依赖快照，不再每次全量探测（B-29） | Strong | in-process | 已落地（2eabbd5eb） |
| 02 | 安装归档流式写盘 + 校验，去掉无上限 `Vec<u8>` 与 async 线程同步写（B-31） | Strong | local-substitutable | 已落地（789833e78；回归锁 e0c5707f1） |
| 03 | `first_commit_year` 取根提交年 + 统一 git 封装 + 浏览器预览补路由（B-43） | Strong | in-process | 已落地（281eb5f06；clippy 修复 411388c63） |

状态取值：未开始 / 进行中（分支名）/ 已落地（提交）/ 已否决（ADR 或理由）。

> 2026-12-26 晚：Phase 1 扫描与 HTML 报告已生成并自检；用户选择 **A：全选 · 按推荐顺序 03 → 01 → 02（C3/B-43 → C1/B-29 → C2/B-31）**，台账对应项改 `scheduled`，进入 Phase 3。
>
> 2026-12-27：C3 `281eb5f06`（clippy 修复 `411388c63`）、C1 `2eabbd5eb`、C2 `789833e78`（回归锁 `e0c5707f1`）全部落地；P3 测试 / `check:review` 静态门禁通过；自动核验完成（`dev:preview` + ui-probe CDP：预览路由返回 2020、env 状态六节齐全；`dev:tauri` + cdp-eval：真实 WebView2 调 `gitVisFirstCommitYear` 返回 2020、`env.getStatus()` 正常）；`dev:stop` 已收尾。
>
> 2026-12-27：Phase 4 双轴审查收口——R1（rev1 5 项 → `87f2caeab`；rev2 3 low → `efbd7288c`；rev3 `no actionable defects` / `all 3 candidates meet their cards`）与 R2（rev1 3 项 → `45edf4427`；rev2 1 low → `88149ddfc`；rev3 两轴零问题）均到零问题；P5 文档同步与 P6 归档完成后状态见进度文件。

## 本轮范围与依据

- 范围：台账 `open` 18 项全部重验 + 环境依赖 / 工作区与检索 2 个域复核；用户未点名方向，未从 git 热点起手。
- 冷却：最近 2 轮 landed 模块（12-25：WebView2 启动参数、`git-scope` / 门禁脚本、`dev-status` 探针、`browser_webview_setup.rs`；12-26：浏览器事件状态、插件注入、工作区搜索 walker）不出新卡。B-07 / B-11 与 B-40 / B-41 / B-45（涉及 `tree.rs` / `search.rs`）仅重验、记冷却原因，保持 `open`。
- 台账重验：B-15 / B-16 / B-18 核验后不升卡（保持 open）；B-29 / B-31 / B-43 入选候选；其余（B-30、B-32…B-34、B-42、B-44、B-46）保持 open。
- 证据：C3 已实测（`git log --reverse --format=%aI --max-count=1` → 2026-12-26，根提交 2026-04-17，共 4440 提交）；C1 / C2 为代码事实 + 测量计划，未宣称毫秒 / MB 收益数字。

## 审查与收口

- 待用户选择候选后进入 Phase 3（Matt 流程 + TDD），P3 验证后请求批准进入 Phase 4 双轴审查、Phase 5 文档同步与 Phase 6 清理。
- 双轴审查：未开始。

## 下一步

1. 用户按 Q1 选择本轮候选子集与优先级（或暂不处理）。
2. 选定后写回台账 `scheduled` 并进入 Phase 3。
3. 后续轮次从 `docs/architecture/deepening/BACKLOG.md` 的 `open` 项继续。
