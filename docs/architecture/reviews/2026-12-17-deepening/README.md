# 2026-12-17 · 加深深度审查

> 摘要：以 2026-12-14 深化轮之后 40+ 次提交与近 120/200 次提交文件热点为范围（浏览器默认接管与窄态工具栏、插件面板、工具链脚本、环境 / harness / update），经 4 支只读子代理走查并逐项核对 `file:line` 与实测，产出 12 个 deepening 候选（9 Strong / 3 Worth exploring），顶部建议先做 08（worktree 技能哈希快路径）。

## 怎么看

- 报告：[architecture-review.html](./architecture-review.html)（暗主题，自包含；Tailwind 与 Mermaid 走 CDN，图形需联网渲染）。
- 每条候选都含：before/after 图、files、problem / solution、wins，以及「用大白话说」与「after 之后，请这样验」两段，方便落地后逐项复核。
- 报告里的 `file:line` 以 `slot-1 @ 6c6246373`（v0.1.7）为准。
- 进度文件：`docs/root-cause-to-close/2026-12/progress-2026-12-17-190412.md`（候选字段、实测数字与后续决策落盘于此）。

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

## 下一步

1. 用户按正文对照总表选择要处理的候选（全选 / 子集 / 优先级 / 暂不处理）；结果写回本 README 状态表与进度文件。
2. 选定项进入 Phase 3：`grill-with-docs` 澄清 interface / seam / 权衡 → `tdd` 实施 → 逐项验证 → P3→P4 批准。
3. 落地后做 Phase 4 双轴审查（Standards + Spec）、Phase 5 文档同步、Phase 6 清理与总结；审查与状态回写在本文件后续小节。
