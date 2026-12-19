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
| 01 | 终端写节奏器：把在途解析字节计入预算 | Strong | in-process | 已落地（`54ef4d87b`） |
| 02 | 终端宿主可见性与渲染器归属收进池条目 | Strong | in-process | 已落地（`bd933f422`） |
| 03 | 浏览器 WebView 屏外隐藏收进带归属守卫的 helper | Strong | in-process | 已落地（`9e4c9e07d`） |
| 04 | 标签 URL 身份键一处，修端口 / hash 漂移 | Strong | in-process | 已落地（`fedd8cfd1`） |
| 05 | 浏览器命令按 tab 串行，站点元数据移出标签 FIFO | Strong | in-process | 已落地（`8ff3531b1`） |
| 06 | 站点元数据缓存：桌面内存/磁盘与前端镜像共用有界策略 | Strong | local-substitutable | 已落地（`19fc90158`） |
| 07 | 存储状态 DTO 与策略壳 / 服务端共用一份 | Strong | in-process | 已落地（`f9a671ada`） |
| 08 | CDP 客户端收一份：ui-probe 超时 + cdp-eval 复用协议 | Strong | local-substitutable | 已落地（`89d326895`） |
| 09 | 门禁测试计划与 tests 缓存共用 changed-set（含 CSS 锁路径修复） | Strong | true external | 已落地（`27c14620c`） |
| 10 | 阻塞类命令与处理统一 offload，补齐 UI 线程同步命令 | Worth exploring | local-substitutable | 已落地（`c5b6b9f06`） |
| 11 | 可见性轮询 primitive，修剪贴板隐藏挂载泄漏 | Worth exploring | in-process | 已落地（`582c0643c`） |
| 12 | WebView 生命周期 effect 按 primitive 依赖 | Worth exploring | in-process | 已落地（`f2601f6d4`） |

状态取值：未开始 / 进行中（分支名）/ 已落地（提交）/ 已否决（ADR 或理由）。

> 2026-12-19：用户选择「全选 · 按推荐顺序」；12 项已按 `plan.md` 顺序全部落地（初始实现提交见上表与进度文件「Phase 3 实施记录」；grilling 决策 Q1–Q7 已写入进度文件）。Phase 4 双轴审查已收口：R1 三轮（`deepening-round@rev3`）、R2 两轮（`deepening-round@rev2`）两轴零问题；修复提交 `d736d45c2`、`2588ec394`、`ebec300df`、`35a6a2f43`、`87af3a82a`、`3ec48395c`、`b8deb8c70`。最终完整门禁与 P5/P6 结果见进度文件。

## 审查与收口（2026-12-19/20）

- 固定点 `origin/slot-1` = `b2fe22cbb`；快照体系 `.review-diffs/`（R1 rev1–3 / R2 rev1–2），单 scope `deepening-round`。
- **R1 双轴（Standards + Spec）**：
  - rev1：Standards 8 项（2 high / 3 medium / 3 low）+ Spec 6 项（2 high / 3 medium / 1 low，含重叠）→ 修复提交 `d736d45c2`、`2588ec394`、`ebec300df`、`35a6a2f43`（共享在途账本对象、headroom 硬上限与停发遥测、`flushSync` 回队重试、可见性移入 `PooledXterm.hostVisible` 并删除模块 Map、changedFiles detailed opt-in、site-meta async offload、download_redownload per-tab gate、storage/harness 导出收窄、测试断言与注释/投影修正）。
  - rev2：Spec `all 12 candidates meet their cards`（0）；Standards 2 low（headroom=0 用例未真正进入溢出分支、两处旧「残留键」措辞）→ 修复提交 `87af3a82a`。
  - rev3：Standards `no actionable defects`、Spec `all 12 candidates meet their cards`（均 0）；合并报告 `.review-diffs/deepening-round-r1-rev3-report.md`。
- **R2 双轴（清理 / 冗余防御）**：
  - rev1：Spec 0；Standards 3 low（测试标题 / 注释漂移、Rust 内部导出未收窄、`rekeySession` 不可达合并分支）→ 修复提交 `3ec48395c`、`b8deb8c70`。
  - rev2：Standards `no actionable defects`、Spec `all 12 candidates meet their cards`（均 0）；合并报告 `.review-diffs/deepening-round-r2-rev2-report.md`；`check-review-gate --phase exit` → OK（R1 zero `deepening-round@rev3`；R2 zero `deepening-round@rev2`）。
- **optional 未修（记录理由）**：`HostVisible ?? true` 多余兜底；`useBrowserPageMeta.test` `makeTab` 未用 `active` 参数；`overflow.mockRestore()` 位置；`ui-probe` `formatEvaluationError` 兼容重导出与重复用例；`git-scope` detailed `ACMRD` 不含 T/U、`src/` 根下 CSS 锁；`useWebViewVisibility` 未走 `Object.hasOwn`（id 生成器不会命中原型键）；`browser.rs` 本地 `spawn_blocking_*` 包装同类 helper。详见两轴 findings「记录不修」。
- **最终确认与文档同步**：完整 `check:changed --base merge-base`、P5 十类表态、审查报告归档与 P6 提交见 `docs/architecture/deepening/2026-12/progress-2026-12-19-195722.md`。

## 本轮范围与依据

- 范围推断：`git log --oneline a8b3c3d9d..HEAD`（上轮收口后 8 个提交，`af31ab70c perf(core): fix long-session UI latency and add rolling perf telemetry` 改动 263 文件）+ `git log --name-only -150` 热点（`check-changed.mjs` 12 次、`terminalXtermPool.ts` 11 次、`terminalPtyRuntime.ts` 9 次、`.husky/pre-commit`、`skills-sync.mjs`、`httpBridge.ts`、`check-bridge-parity.mjs`、`worktree-session.mjs`、`pluginTreeModel.ts`）。
- 上轮已落地区域（12 项：插件目录 / 列表 / 搜索模型、插件拖放 resolver、插件沙箱能力表、浏览器打开入口、菜单面 module、git-scope、check:changed 类别门控、worktree 技能哈希快路径、环境依赖描述符、harness 进程托管、harness mock 对齐 ADR-0042、默认浏览器状态与轮询）不重复建议；2026-12-18 性能轮已修清单见 `docs/root-cause-to-close/2026-12/progress-2026-12-18-202344.md`。
- 未覆盖 / 未单列：见进度文件「其它已核查（未单列卡片，理由）」——终端 per-session 清理缺口与残留生产 `console.debug`、`dev-status` 重复探活、`--base` 解析剩余脚本、pre-commit / changed-gate-plan 口径漂移、`worktree-session` 非 ASCII 路径绕过、`refresh_managed_bins` 同步工作、浏览器启动参数 / 非 Windows audio 编译脆弱、若干前端缓存 / 监听器次要项等；多为单点缺陷或可并入选定候选 / 留待后续轮次。
- 决策约束已核对：ADR-0021 / 0033（站点元数据墓碑与按需补齐）、ADR-0052（终端输出合批与背压）、ADR-0055（自动遥测滚动日志）、ADR-0022（本地文件信任 / WebView2 参数一致）、`GLOSSARY.md`、`quality-gates.md`、`review-judgements.md`。

## 下一步

1. 12 项已全部落地并完成双轴收口；复验按报告内每张卡片的「after 之后，请这样验」走桌面 / 浏览器链路。
2. 本分支提交未推送；如需合并 / 推送请由用户确认（`merge --ff-only` + `push:both` 等以并行开发技能为准）。
