# 2026-12-17 · 加深深度审查

> 摘要：以 2026-12-14 深化轮之后 40+ 次提交与近 120/200 次提交文件热点为范围（浏览器默认接管与窄态工具栏、插件面板、工具链脚本、环境 / harness / update），经 4 支只读子代理走查并逐项核对 `file:line` 与实测，产出 12 个 deepening 候选（9 Strong / 3 Worth exploring），顶部建议先做 08（worktree 技能哈希快路径）。

## 怎么看

- 报告：[architecture-review.html](./architecture-review.html)（暗主题，自包含；Tailwind 与 Mermaid 走 CDN，图形需联网渲染）。
- 每条候选都含：before/after 图、files、problem / solution、wins，以及「用大白话说」与「after 之后，请这样验」两段，方便落地后逐项复核。
- 报告里的 `file:line` 以 `slot-1 @ 6c6246373`（v0.1.7）为准。
- 进度文件：`docs/architecture/deepening/2026-12/progress-2026-12-17-190412.md`（候选字段、实测数字与后续决策落盘于此；2026-12-18 由 `docs/root-cause-to-close/2026-12/` 迁入独立目录）。

## 候选与状态

| # | 候选 | 强度 | 依赖类型 | 状态 |
| --- | --- | --- | --- | --- |
| 01 | 插件目录 / 列表 / 搜索共用一份分类与状态模型 | Strong | in-process | 已落地（5a6b3de88） |
| 02 | 插件拖放：把落点判定收进纯 resolver | Strong | local-substitutable | 已落地（6cd12243f） |
| 03 | 插件沙箱 / 总线：按帧身份稳定监听 + 显式能力表 | Strong | ports & adapters | 已落地（433e84c43） |
| 04 | 浏览器打开入口：一个 store-owned `openBrowserUrl` | Worth exploring | in-process | 已落地（a4a7c9b78） |
| 05 | 菜单面行为：钳制 / 关闭 / 滚动宿主收进一个 module | Strong | in-process | 已落地（85a437809） |
| 06 | 脚本 git-scope：一份环境 / 基线 / changed-set / added-lines | Strong | true external | 已落地（d16da77a6） |
| 07 | `check:changed` 按改动类别门控（实测 ~4.2s 无谓扫描） | Strong | in-process + local-substitutable | 已落地（d860f3ec4） |
| 08 | `worktree:env --all` / skills 同步：去掉全量哈希与重复遍历 | Strong | local-substitutable | 已落地（a9786690f、4a1fc6ba2） |
| 09 | 环境依赖描述符：一张表驱动 Rust / TS / 诊断 / mock | Worth exploring | in-process | 已落地（110b63a84） |
| 10 | harness 进程托管与脱敏：webapp-host 收回 adl-hosted | Strong | local-substitutable | 已落地（0084f21db） |
| 11 | harness mock 规则对齐 ADR-0042（双端一致性） | Strong | mock | 已落地（d2126d80a） |
| 12 | 默认浏览器状态与轮询：移出 UI 线程 + 隐藏暂停 + 单一 unsupported 语义 | Worth exploring | local-substitutable | 已落地（f25c2be67） |

状态取值：未开始 / 进行中（分支名）/ 已落地（提交）/ 已否决（ADR 或理由）。

## 本轮范围与依据

- 范围推断：`git log --oneline 8c9db9257..HEAD`（上次深化轮之后，41 个提交）与 `git log --name-only -120/-200` 的跨领域热点：
  - 浏览器 / 桌面壳：`ab3c54721`、`1092a4e72`（默认浏览器接管、单实例、窄态工具栏/着陆页、菜单卡片滚动条）。
  - 插件面板：近 200 提交中 `PluginsPanel.tsx` 33 次改动；2026-12-14 轮明确未覆盖插件面板内部。
  - 工具链：`check-changed.mjs`、`worktree-align`、`push-both`、`skills-worktrees-sync`、`ui-probe`、`release-preflight` 与新增静态检查脚本（`0367e40da` / `7740fa912` / `6c6246373`）。
  - 环境 / harness / update / 编辑与剪贴板：近 120 提交热点（`adl-env`、`webapp-host`、`harness-version`、`editorStateCache`、剪贴板链路）。
- 上轮已落地区域（终端会话/输出/pane controller、diff-viewer 分档、workspace-scoped state、四端 descriptor、tab hosting、trait 清理）不重复建议。
- 未覆盖 / 未单列：见进度文件「其它已核查（未单列卡片，理由）」——含插件内容脚本 N+1、`refresh_managed_bins` 同步阻塞、`release-preflight` tag 解析、`editorStateCache` 死内存、剪贴板清空 N+1、编辑器折叠轮询、`WorkspaceSettings` 防抖 latch、governance 清单重复等；多为单点缺陷 / 可并入选定候选 / 留待 root-cause 或下一轮。
- 决策约束已核对：ADR-0004 / 0005 / 0010 / 0011 / 0025 / 0026 / 0027 / 0031 / 0034 / 0036 / 0042 / 0044 / 0045 / 0046 / 0048 / 0053，`GLOSSARY.md`、`governance-gate-script-ratchet.md`、`quality-gates.md`、`plugin-spec/SPEC.md`。

## 审查与收口（2026-12-18）

- 固定点 `origin/slot-1` = `6c6246373`；快照体系 `.review-diffs/*`（r1 rev1–3 / r2 rev1–2），单 scope `deepening-round`。
- **R1 双轴（Standards + Spec，两轮修复后 rev3 收口）**：
  - rev1：Standards 3 low + Spec 1 medium + 3 low（+1 optional）；修复提交 `a5db96859`、`bd72bc50e`、`63e430381`、`cb7e1f235`、`eaf50a58c`；rev2 Standards 发现 1 条新 low（测试标题），`3ebf89555` 修复；rev3 Standards `no actionable defects`、Spec `all 12 candidates meet their cards`（均 0 缺陷）。
  - 关键修复：门控计划/ pre-commit 共享分类器（`a5db96859`）；PluginSearchMode 派生 memo（`bd72bc50e`）；diagnostic baseline 空串 + 死导出清理（`63e430381`）；Rust 导出/重复测试清理与用例顺序锁（`cb7e1f235`）；SDK 内置 translate 身份说明（`eaf50a58c`）；docs-only 22,865→6,409 ms、TS-only 57,321→37,945 ms 测量入进度；08 git 结果复用按允许方式记录延后。
- **R2 清理（并行双轴，一轮修复后 rev2 收口）**：
  - rev1：Standards 3 low + Spec 2 low（重叠 1）；修复提交 `086e192d1`、`e86e95126`、`d23ff2def`（死 helper/仅测试导出删除、失效/乱码注释修复、门控计划字段收窄与冗余守卫合并、`parseBaseArg` 收进 `git-scope.mjs` 替换 8 个脚本副本、`dsh.ts` 注释对齐 ADR-0042）。
  - rev2：Standards `no actionable defects`、Spec `all 12 candidates meet their cards`（均 0 缺陷）；`check-review-gate --phase exit` OK（R1 `deepening-round@rev3`、R2 `deepening-round@rev2` 均零）。
- **optional 未修（记录理由）**：`adl-env` `source_for`/`slot_mut` 同构 match（重构收益低、非死代码）；`depLabels` 类型弱化；SDK README 未单列 `BUILTIN_TRANSLATE_PLUGIN_ID` 符号（描述行已含其值）；`pre-commit-plan` 单测标题措辞；`README_PATH` 正则可收窄；`EnvironmentSettings` 注释可指向 `ENV_DEPENDENCY_KEYS`；`default_browser` 部分写注册表预存行为（带失败用例说明）；webapp-host 端口顺序 helper 级锁定（生产入口直接调 helper）。详见两份 R2 rev1 findings「记录不修」。
- **文档同步**：见 `docs/architecture/deepening/2026-12/progress-2026-12-17-190412.md` P5 十类表态与台账；新增 ADR-0054 并登记；SPEC §6、env-dependency-management、builtin-browser、package-index、quality-gates、commands 及规则镜像已同步。
- **最终状态**：已 ff 合并进 `main` 并对齐 `slot-1` / `slot-2`（三树同 @ `a8b3c3d9d`）；已推送 origin（GitHub）与 gitee，GitHub CI 通过；工作树干净，会话注册表已 `close --status merged`。

## 怎么复核

- R1 rev1/rev2/rev3 与 R2 rev1/rev2 报告归档在 `docs/architecture/deepening/2026-12/reviews/progress-2026-12-17-190412/`（含 `scopes.json`）；关键结论在本 README、round `plan.md` 与进度文件。
