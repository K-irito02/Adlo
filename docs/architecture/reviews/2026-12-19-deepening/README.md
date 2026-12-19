# 2026-12-19 · 加深深度审查

> 摘要：以 2026-12-17 深化轮之后 8 个提交（核心为 2026-12-18 长时会话性能修复与自动遥测 `af31ab70c`）与近 150 提交文件热点（终端输出、浏览器生命周期 / 元数据缓存、工具脚本、后端命令）为范围，经 4 支只读子代理走查并逐项核对 `file:line` 与实测，产出 12 个 deepening 候选（9 Strong / 3 Worth exploring），顶部建议先做 04（标签 URL 身份键一处）。

## 怎么看

- 报告：[architecture-review.html](./architecture-review.html)（暗主题，自包含；Tailwind 与 Mermaid 走 CDN，图形需联网渲染）。
- 每条候选都含：before/after 图、files、problem / solution、wins，以及「用大白话说」与「after 之后，请这样验」两段，方便落地后逐项复核。
- 报告里的 `file:line` 以 `slot-1 @ b2fe22cbb`（2026-12-19）为准。
- 进度文件：`docs/architecture/deepening/2026-12/progress-2026-12-19-195722.md`（候选卡、实测数字与后续决策落盘于此）。

## 候选与状态

| # | 候选 | 强度 | 依赖类型 | 状态 |
| --- | --- | --- | --- | --- |
| 01 | 终端写节奏器：把在途解析字节计入预算 | Strong | in-process | 未开始 |
| 02 | 终端宿主可见性与渲染器归属收进池条目 | Strong | in-process | 未开始 |
| 03 | 浏览器 WebView 屏外隐藏收进带归属守卫的 helper | Strong | in-process | 未开始 |
| 04 | 标签 URL 身份键一处，修端口 / hash 漂移 | Strong | in-process | 未开始 |
| 05 | 浏览器命令按 tab 串行，站点元数据移出标签 FIFO | Strong | in-process | 未开始 |
| 06 | 站点元数据缓存：桌面内存/磁盘与前端镜像共用有界策略 | Strong | local-substitutable | 未开始 |
| 07 | 存储状态 DTO 与策略壳 / 服务端共用一份 | Strong | in-process | 未开始 |
| 08 | CDP 客户端收一份：ui-probe 超时 + cdp-eval 复用协议 | Strong | local-substitutable | 未开始 |
| 09 | 门禁测试计划与 tests 缓存共用 changed-set（含 CSS 锁路径修复） | Strong | true external | 未开始 |
| 10 | 阻塞类命令与处理统一 offload，补齐 UI 线程同步命令 | Worth exploring | local-substitutable | 未开始 |
| 11 | 可见性轮询 primitive，修剪贴板隐藏挂载泄漏 | Worth exploring | in-process | 未开始 |
| 12 | WebView 生命周期 effect 按 primitive 依赖，去掉重复激活 / 双 rAF | Worth exploring | in-process | 未开始 |

状态取值：未开始 / 进行中（分支名）/ 已落地（提交）/ 已否决（ADR 或理由）。

> 2026-12-19：用户选择「全选 · 按推荐顺序」；12 项已选定，按 `plan.md` 顺序 04 → 03 → 09 → 08 → 02 → 01 → 07 → 05 → 06 → 11 → 12 → 10 推进（Phase 3 grilling 确认后改为进行中）。

## 本轮范围与依据

- 范围推断：`git log --oneline a8b3c3d9d..HEAD`（上轮收口后 8 个提交，`af31ab70c perf(core): fix long-session UI latency and add rolling perf telemetry` 改动 263 文件）+ `git log --name-only -150` 热点（`check-changed.mjs` 12 次、`terminalXtermPool.ts` 11 次、`terminalPtyRuntime.ts` 9 次、`.husky/pre-commit`、`skills-sync.mjs`、`httpBridge.ts`、`check-bridge-parity.mjs`、`worktree-session.mjs`、`pluginTreeModel.ts`）。
- 上轮已落地区域（12 项：插件目录 / 列表 / 搜索模型、插件拖放 resolver、插件沙箱能力表、浏览器打开入口、菜单面 module、git-scope、check:changed 类别门控、worktree 技能哈希快路径、环境依赖描述符、harness 进程托管、harness mock 对齐 ADR-0042、默认浏览器状态与轮询）不重复建议；2026-12-18 性能轮已修清单见 `docs/root-cause-to-close/2026-12/progress-2026-12-18-202344.md`。
- 未覆盖 / 未单列：见进度文件「其它已核查（未单列卡片，理由）」——终端 per-session 清理缺口与残留生产 `console.debug`、`dev-status` 重复探活、`--base` 解析剩余脚本、pre-commit / changed-gate-plan 口径漂移、`worktree-session` 非 ASCII 路径绕过、`refresh_managed_bins` 同步工作、浏览器启动参数 / 非 Windows audio 编译脆弱、若干前端缓存 / 监听器次要项等；多为单点缺陷或可并入选定候选 / 留待后续轮次。
- 决策约束已核对：ADR-0021 / 0033（站点元数据墓碑与按需补齐）、ADR-0052（终端输出合批与背压）、ADR-0055（自动遥测滚动日志）、ADR-0022（本地文件信任 / WebView2 参数一致）、`GLOSSARY.md`、`quality-gates.md`、`review-judgements.md`。

## 下一步

1. 等待用户选择要解决的候选（全选 / 子集 / 优先级 / 暂不处理）；结果写回进度文件与本表状态。
2. 选定后按 `architecture-deepening` Phase 3（Matt 流程：`grill-with-docs` → 接口方案比较 → implement / to-spec / to-tickets → tdd → code-review）逐项实施与验证。
3. 落地后进入 Phase 4 双轴审查（R1 正确性 / 规格 → R2 清理 / 冗余防御，循环至两轴零问题），再走 P5 文档同步与 P6 归档收尾。
