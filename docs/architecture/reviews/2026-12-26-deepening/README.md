# 2026-12-26 · 加深深度审查

> 摘要：按台账 `open` 项重验 + 最冷 2 域（工作区与检索、环境依赖）冷区走查，产出 3 个 Strong 候选：01 浏览器事件去重按 tab 收成一个 module（B-22）、02 插件自动注入先过标签激活闸（B-23）、03 工作区搜索收成单趟遍历（B-39）。顶部建议先做 01。

## 怎么看

- 报告：[architecture-review.html](./architecture-review.html)（暗主题，自包含；Tailwind 与 Mermaid 走 CDN，图形需联网渲染）。
- 每条候选都含：before/after 图（滚轮缩放 / 拖拽 / 双击复位 / 放大灯箱）、files、problem / solution、wins，以及「用大白话说」与「after 之后，请这样验」两段，方便落地后逐项复核。
- 报告里的 `file:line` 以 `slot-1 @ 3adb5a394`（2026-12-26）为准。
- 进度文件：`docs/architecture/deepening/2026-12/progress-2026-12-26-064713.md`（候选卡、实测数字与后续决策落盘于此）。

## 候选与状态

| # | 候选 | 强度 | 依赖类型 | 状态 |
| --- | --- | --- | --- | --- |
| 01 | 浏览器事件去重状态按 tab 收成一个 module，修跨标签吞事件与无界网站图标记录（B-22） | Strong | in-process | 已落地（bec6e922e） |
| 02 | 插件自动注入先过标签激活闸，只向内核询问已激活插件的脚本（B-23） | Strong | local-substitutable | 已落地（aea219d4c） |
| 03 | 工作区搜索收成单趟遍历：`.gitignore` 边遍历边收集、文件惰性扫描、跳过冗余 stat（B-39） | Strong | in-process | 已落地（fb6af95d2） |

状态取值：未开始 / 进行中（分支名）/ 已落地（提交）/ 已否决（ADR 或理由）。

> 2026-12-26：Phase 1 扫描与 HTML 报告已生成并自检；用户选择 **A：全选 · 按 01 → 02 → 03 顺序**（写入进度文件与台账 `scheduled`），进入 Phase 3。前置修复提交 `16e90e483`。
>
> 2026-12-26：C1 `bec6e922e`（+ clippy 修复 `b4c516e42`）、C2 `aea219d4c`、C3 `fb6af95d2` 已落地；P3 定向测试与 `check:round` 静态门禁通过，待用户批准 P3→P4。

## 本轮范围与依据

- 范围：台账 `open` 项重验（10 项）+ 最冷 2 域（工作区与检索 2026-12-14、环境依赖 2026-12-17）；用户未点名方向，未从 git 热点起手。
- 冷却：最近 2 轮 landed 模块（12-19：终端、浏览器 WebView / 页面元数据、站点元数据缓存、存储 DTO、CDP、changed-gate-plan、阻塞卸载、轮询 primitive；12-25：WebView2 启动参数、`git-scope` / 门禁脚本、`dev-probe`）不出新卡。B-07（`changed-gate-plan.mjs`）、B-11（`git-scope.mjs`）仅重验、记冷却原因，不入选。
- 台账重验：B-01 锚点随 ADR-0057 终端引擎迁移消失 → rejected；B-08 / B-21 记为 micro；B-15 / B-16 / B-18 核验后不升卡（保持 open）；B-07 / B-11 保持 open（冷却）；B-22 / B-23 入选。
- 冷区结论：
  - 工作区与检索：发现 8 项过门槛候选（B-39…B-46）与 5 项 micro（B-47…B-51），本轮选入 C3 = B-39（搜索单趟遍历）；其余留台账 `open`。干净项：handlers/workspace 全部 IO 走 blocking、git 变更/超时与 env 剥离、sidebar DB ops blocking、watcher 有界 channel/溢出/panic 兜底、fs 规范化/回滚、tree 循环守卫/预算/代际、gitignore 上限与兼容测试、retrieval 重建 blocking、git-vis 缓存按 workspace 清理。
  - 环境依赖：发现 6 项过门槛候选 B-29…B-34、4 项 micro（B-35…B-38），全部留台账 `open`（下一轮优先）。干净项：描述符清单 Rust / TS 对等、7 条 `/env/*` 路由四端镜像、PATH 注入与来源解析、下载完整性 / ADR-0063、宿主存储 / 原子切换、sidecar staging。
- 证据：代码事实为主；内置翻译脚本 31,892 B 为 `wc -c` 实测；性能候选均写明基线 / 测量计划与权衡，未实测墙钟毫秒不宣称提升。

## 审查与收口

- 2026-12-26 用户反馈修订：工具条「放大」按钮去掉专属绿色样式（与「适应」同款）；修复灯箱头部布局使提示与关闭按钮贴靠右上角。同步更新模板真源 `scan-and-html.md` 与门禁 `adlo/scripts/check-review-html.mjs`（新增计算样式与头部右对齐断言）；见进度文件「Phase 2 报告模板修订」。
- Phase 2 之后进入 Matt 流程（grilling → implement / to-spec），落地后如 ≥2 候选走 Phase 4 双轴审查；待补。

## 下一步

1. 用户在候选对照总表后选择：全选 / 子集 / 优先级 / 暂不处理。
2. 选定后把台账对应条目改 `scheduled`，进入 Phase 3（先 grilling 定 interface / seam / 权衡）。
