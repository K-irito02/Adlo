# R3 变更面板规格

## 目标

把右侧 Changes 工具从占位空态替换为旧版对等的真实 Git 变更面板：使用当前工作区的真实 Git 状态展示分支、已暂存/未修改/未跟踪/冲突文件，支持树/列表导航、状态过滤、刷新、非仓库初始化与单文件差异预览。前端 UI 对齐旧版 `slot-2` 的 Changes 面板，后端以 `adlo-server` 真实 Git 适配器提供数据，不建立第二套编辑器或文件状态。

## 旧版基线（只读参考）

- `frontend/src/app/regions/right-panel/panels/ChangesPanel.tsx`
- `ChangesTopToolbar.tsx` / `ChangesNavigatorToolbar.tsx` / `ChangesTreePanel.tsx`
- `frontend/src/app/regions/right-panel/changesTree.ts`
- `frontend/src/app/features/workspace-changes-tree/`
- `frontend/src/app/i18n/{zh-CN,en-US}/changes.ts`
- 契约形态来自旧 `crates/workspace/src/git/git_snapshot.rs` 与 `preview.rs`；新实现只按行为重写。

## 切片与工单

### R3a Git 状态与变更导航（`issues/13`，已完成）

- 真实 Git 适配器：`git status --porcelain=v1 -z --branch --untracked-files=all` + `rev-parse --short HEAD`，产出 `GitSnapshot`（`isRepo`、`branch`、`head`、`ahead`、`behind`、`staged`、`unstaged`、`untracked`、`conflicts`、`capturedAt`）。
- `POST /api/v1/workspace/git/status`（可选显式 `workspacePath`）与 `POST /api/v1/workspace/git/init`（必须显式路径、仅本地初始化，不改现有文件）。
- 非仓库返回 `isRepo=false` 的有效快照；缺 git、命令失败或路径不可用返回明确错误，不能以空列表伪造“干净”。
- Changes 40px 上下文工具栏（导航折叠、内联/并排切换、预览切换、更多菜单；尚无预览时相关按钮禁用），180px 导航器（展开/折叠全部、标题与总数、刷新、树/列表模式、S/M/U 统计过滤）。
- 工作区条目行显示分支/head（存在时）；树模式按目录聚合，列表模式平铺；文件行带状态徽标；选中文件只在 R3b 打开预览。
- 空态：无工作区、非 Git 仓库（初始化按钮真实可用）、仓库干净、加载中、加载失败（可重试）；不显示假变更。
- 工作区打开/切换、手动刷新、文件操作成功后重新拉取状态；不做自动提交/推送。
- 收口：真实 Git 适配器与服务端契约、Rune 61 项测试、`changes` 场景与亮暗 golden（总计 39）、真实服务端到端与旧版 CDP 亮暗基线均完成；旧版 docked 380/180 导航/41px 工具栏/34px 上下文/61px 统计区/28px 树行几何已对齐。

### R3b 单文件差异预览（`issues/14`，已完成）

- `POST /api/v1/workspace/change-preview` 读取 HEAD 基准与当前工作区文本，返回 `changeKind/status/baseExists/currentExists/baseContent/currentContent`；删除文件也可预览。
- Rune diff 面板：内联/并排切换、行号、旧/新内容标题、变更类型、文本/代码只读渲染；不可读/二进制/超限明确说明。
- 选中文件请求带陈旧响应防护（generation），切换工作区/刷新不会把旧预览套到新状态。
- 工具栏预览切换与更多菜单（复制相对/完整路径、行号/自动换行、字体缩放）与旧版 Changes 面板一致；未实现动作禁用并说明。
- 收口：真实 `change-preview` 适配器/契约、Rune generation 防护、内联/并排 LCS 行 diff、行号/换行/字体缩放、复制路径与预览切换已完成；共享预览迁至 `kit::preview`；Rune 67 项测试、43 张 golden、真实端到端差异预览通过。自动折叠禁用并标注 15 接入；无内联编辑。

### R3c Git 暂存、放弃与提交（`issues/15`，已完成）

- 文件/全部暂存与取消暂存、放弃确认、提交表单（含提交信息校验）与真实 Git 结果回写。
- Patch review（hunk 接受/拒绝/折叠、应用/回滚、审阅过滤、统计）；与 Git 写操作共用同一状态源。
- Git 可视化入口、多工作区变更树与复杂分支/worktree 操作留到后续能力票；本票不得以静态图例冒充。
- 已交付：7 个真实 Git 写操作端点与适配器、显式确认弹窗、提交表单与校验、工作区菜单/文件右键菜单、忙碌与失败处理、成功后的快照与 diff 刷新；Rune 70 项测试、15 项真实服务契约、45 张 golden 通过。
- 收口：15 已完成；真实冲突合并/解决暂存、无 HEAD、部分暂存与恢复均有适配器测试，契约 15 项、Rune 70 项、golden 45 张、全量 check 通过。

## 延后项（16，blocked by R6/R8）

- Patch review（hunk 接受/拒绝/折叠、审阅过滤、统计、应用/回滚/repair patch）依赖真实 PatchSet 生产者，移入 `issues/16`；自动折叠同步延后。
- 多工作区变更树、Git 可视化、分支/worktree 与推送/拉取移入 `issues/16`，当前相应入口禁用并明确提示。

## 状态与依赖边界

- `features/changes` 持有变更面板 UI 状态（快照、过滤、模式、展开、选中、请求状态）；`features/files` 继续持有工作区当前/列表与编辑器。工作区生命周期事件由 reducer 同步到两边，不跨 feature 直接 import view。
- transport 只发送/接收协议 DTO；`adlo-adapters::workspace_git` 执行真实系统 Git 子进程，使用固定参数、无 shell 拼接、所有路径来自已校验工作区；不联网、不自动提交/推送。
- 所有新协议字段保持 `adlo` 协议 camelCase 序列化；HTTP 路由沿用 `/api/v1/workspace/git/*` 与 `/workspace/change-preview` 语义。

## 测试与证据

- 适配器/Rune 纯测：porcelain 状态矩阵、过滤/树聚合、干净/非仓库/错误、初始化幂等、预览类别与 generation。
- 真实服务端契约：临时真实 Git 仓库（提交、暂存、工作区修改、未跟踪、冲突、删除/重命名、非仓库、init）；断言 API 与事件后刷新不产生假成功。
- Rune 无头场景 `changes`（真实快照 fixture）与亮暗 golden；交互测试覆盖工具栏禁用、树/列表切换、状态过滤、刷新、初始化按钮。
- 旧版 Changes 面板 CDP 截图/computed style 作为硬基线（slot-2 只读；若旧 dev 无法启动，必须在账本明确降级，不以新截图代替旧图）。

## 非目标

- 不在本切片实现推送/拉取远端、分支切换/创建完整 UI、worktree 管理、Git 可视化；这些能力在后续票中消费真实 Git 数据。
- 不复制旧版 React/Tauri 代码，不修改 slot-2 或 main。
