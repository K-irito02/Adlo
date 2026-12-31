# 13: R3a Git 状态与变更导航

**What to build:** 用真实 Git 状态替换右侧 Changes 占位，交付旧版风格 40px 上下文工具栏、180px 变更导航器（树/列表、S/M/U 过滤、刷新）、空/非仓库/干净/加载/错误态与本地 `git init` 初始化。

**Blocked by:** 11: R2c2d 文件菜单、搜索残差与多工作区入口

**Status:** done

- [x] 协议 `GitSnapshot` / 状态与初始化请求
- [x] `adlo-adapters::workspace_git`：真实 Git 状态快照、幂等本地初始化、明确错误
- [x] 服务端 `/api/v1/workspace/git/status` 与 `/git/init` 契约
- [x] Rune `features/changes` 状态、Actions/Effects、transport、工作区生命周期刷新
- [x] Changes 导航器 UI：工具栏、180px 导航、树/列表、状态统计过滤、分支/head、文件状态徽标
- [x] 空态：无工作区、非仓库（init 真实可用）、干净仓库、加载、错误可重试
- [x] 场景 `changes`、亮暗 golden、交互测试、真实服务契约/端到端证据
- [x] 账本 F-13/F-18 与主规格状态更新

## 说明

- 旧版基线：`ChangesTopToolbar.tsx`、`ChangesNavigatorToolbar.tsx`、`ChangesTreePanel.tsx`、`changesTree.ts`、`workspace-changes-tree/GitInitEmptyState.tsx`（仅行为参考，不复制源码）。
- 预览/内联差异、暂存/提交和 patch review 分别在 `issues/14`/`15`；本票相应按钮禁用并明确提示，不能假成功。
- 不修改 slot-2，不自动提交或推送。
- 收口：`git status --porcelain=v1 -z --branch --untracked-files=all` + `rev-parse --short HEAD`；4 项适配器单测、14 项真实服务契约（新增 Git 状态/init 契约）、61 项 Rune 测试通过。golden 37→39（`changes-light/dark.png`），既有 golden 无变化。真实端到端见 `docs/parity/evidence/r3a-changes-live.*`（真实分支/S/M/U）与 `r3a-changes-live-init.*`（按钮初始化非 Git 工作区）。
- 旧版证据：`docs/parity/oracle/changes-old-{light,dark}.png` 与 `changes-old-styles-{light,dark}.json`（slot-2 commit `5537c38cc`、docked 380、180 导航、CDP 9335；采集后已还原旧 localStorage 并 `dev:stop`）。旧版 Changes 激活态使用真实 `Git-Test-Repository`（28 变更）。
