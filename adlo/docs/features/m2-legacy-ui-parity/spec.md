# M2 旧版 UI/UX 对等 — 旧壳基线、共享模型与按可见区域推进的后续切片

## Problem Statement

M0/M1 已交付可运行的 Rune 骨架、设置基础与环境首启，但当时的视觉口径允许重新设计：当前 M1 右面板是固定五区、标题栏只有简化状态条、工具图标为 ASCII、中心区只是占位内容。它与旧版 `slot-2` 的实际 UI/UX 差异明显，无法满足“界面与交互必须与旧版一致”的要求。同时，后续 F-10…F-23 是抽象能力域，直接按域或按“六个面板各一票”实施会掩盖旧版标题栏/中心标签/右侧工具宿主/共享运行态之间的耦合，产生大量返工。

## Solution

以旧版 `slot-2` 冻结 commit `5537c38cc` 作为 UI/UX 硬基线，维持可运行的旧版 dev + CDP Oracle。先做 R0 旧壳基线与共享模型：按旧版重建标题栏（含 CenterTabStrip、菜单、面板控制、窗口控件与拖拽车道）、中心标签宿主、右侧 ToolSwitcher + 单工具宿主及旧版几何/缩放/最大化模式、左栏框架与 resize，并把已实现的 General/Environment 迁入旧版设置布局。随后按可见区域交付业务：R1 左栏真实内容，R2 文件面板 + 工作区，R3 变更面板，R4 终端（含中心终端），R5 浏览器（含中心浏览器/新标签页），R6 Harness/DSH 并完成入口页，R7 插件面板，R8 其余设置组与收口。F-* 能力账本保留，但不直接作为逐票实施顺序；大面板拆成多张垂直小票。

## User Stories

1. 作为维护者，我想让每个 UI 切片都能在同尺寸、同主题、同数据状态下对照旧版截图、DOM/computed style 与交互流程，以便“和旧版一样”不是主观判断。
2. 作为桌面用户，我想看到与旧版一致的顶部标题栏：Hamburger 文件/视图/帮助菜单、中心标签条、受保护拖拽车道、添加工作区、通知入口、面板折叠组、窗口最小化/最大化/关闭与快捷键提示。
3. 作为桌面用户，我想中心标签按旧版模型工作：标签类型为 launcher/browser/terminal，标题栏 `+` 新建 launcher，入口页提供 DSH/浏览器/终端三个入口并就地转换当前 launcher，新建终端先显示 profile/workspace 选择器。
4. 作为桌面用户，我想右侧面板保持旧版 ToolSwitcher + 单工具宿主：显示顺序为文件/变更/浏览器/终端/插件/设置，支持快捷键提示、徽标、键盘 roving 切换、每工具工具栏折叠、右侧面板最大化/还原、拖拽宽度与 docked/overlay 几何。
5. 作为桌面用户，我想左右栏宽度可拖拽、可折叠并在窄屏下按旧版规则收缩，左右面板切换不丢失终端/浏览器/编辑器状态。
6. 作为桌面用户，我想左栏展示真实剪贴板历史与系统监控（搜索、过滤、分页、清除、查看/编辑/复制、CPU/内存/磁盘/网络/进程与轮询暂停），而不是占位文案。
7. 作为桌面用户，我想文件面板按旧版展示工作区/多工作区、文件树、文件操作、搜索/大纲、编辑器/预览、保存与冲突流程。
8. 作为桌面用户，我想变更面板按旧版展示 Git 状态、staged/unstaged/untracked/冲突、diff 与 patch review 流程。
9. 作为桌面用户，我想终端面板和中心终端共享 PTY 会话与 profile/workspace 选择，支持多标签、分屏、焦点与尺寸同步、主题/可见性。
10. 作为桌面用户，我想浏览器面板和中心浏览器/新标签页共享 CEF 会话、标签/地址/书签/历史/下载、原生视图 bounds/可见性与 overlay 遮挡规则。
11. 作为桌面用户，我想 DSH/OpenCode Harness 与入口页、设置组保持一致，打开/重启/忙状态/版本选择不丢失旧版约束。
12. 作为桌面用户，我想插件面板按旧版展示插件列表、导入、授权、存储、启停、分类与沙箱页面，并作用于当前浏览器标签。
13. 作为桌面用户，我想设置面板保留旧版 12 组导航、搜索、分组重置与确认流程；General/Environment 继续真实可用，其余组随对应能力切片落地，不伪造。
14. 作为测试者，我想每个切片有旧版 CDP 证据、新 Rune 无头场景/树/截图/交互脚本与对等账本记录，以便可复核。

## Implementation Decisions

- **硬基线**：旧版 `slot-2` commit `5537c38cc` 冻结为 Old Oracle；验收为布局几何、颜色、字体/图标、文案、键位、鼠标/键盘/焦点流程等价，不要求 DOM/CSS 或抗锯齿逐像素一致。
- **活 Oracle**：slot-2 `pnpm run dev:tauri` / `dev:preview` + `dev:status`/`dev:wait`/`dev:stop`；CDP 9335 使用 `scripts/ui-probe.mjs --attach` 截图与读 computed style，`cdp-eval.mjs` 做 hover/drag/异步交互。当前 worktree 无运行实例且 target 不存在，首次需冷构建。
- **资产边界**：可复用旧版 design token/CSS 变量、图标 SVG、字体、静态资源、文案表；不整段复制 React/Tauri 业务源码。新代码继续用 `adlo`/`ADLO_` 命名并在 Rune 原生实现。
- **共享模型**：中心标签 `launcher/browser/terminal` 有唯一 tab 身份、host 归属（panel/center）、移动与关闭规则、悬空修复及持久化；PTY 与 CEF 是应用级运行时，中心和右面板只是宿主。右侧六个工具在切换时保留各自状态（逻辑上挂载/状态不卸载），标题栏 `CenterTabStrip` 与中心宿主共享同一模型。
- **壳状态持久化**：按 [ADR 0012](../../adr/0012-shell-ui-state-persistence.md)，壳布局/标签/toolbar 折叠等由 `adlo-server` 的 `GET/PUT /api/v1/ui-state` 写入 `ui-state.json`，客户端 `ShellSnapshot` + 单调 revision 防乱序；Preferences reset 不影响 UI 状态，瞬态（展开菜单、拖拽中、搜索文本、toast）不持久化。
- **旧壳结构**：标题栏含 CenterTabStrip；右面板是 ToolSwitcher + 单个活动工具面板，不是全局固定五区；工具顺序固定为文件、变更、浏览器、终端、插件、设置；旧版 resize、docked/overlay/maximize、工具栏折叠与键盘导航按旧版实现。
- **切片顺序**：R0 旧壳基线与共享模型（R0a 标题栏/标签条/中心宿主，R0b 右面板/左栏几何与设置迁移）→ R1 左栏真实内容 → R2 工作区 + 文件面板（至少拆三票）→ R3 变更面板 → R4 终端 + 中心终端 → R5 浏览器 + 中心浏览器/新标签页 → R6 Harness/DSH + 入口页完整化 → R7 插件面板 → R8 其余设置组与收口。Display order 仍按旧版；实现顺序可先终端后浏览器，但工具切换条在 R0 即按旧版顺序展示。
- **过渡期**：R0 只对已有真实能力接通动作；尚未实现的后端入口明确禁用/空态并可见说明，不伪造数据、不静默吞点击、不假成功。每个功能切片完成后必须替换对应占位入口。
- **旧版缺陷**：明显 bug、死代码、与当前平台不兼容的行为按合理目标 UX 实现，并在账本记录；有歧义先确认，不自行猜测。

## Testing Decisions

- 好测试只断言外部可观察行为：旧版截图/DOM/computed style 与新版 Rune 树/截图/交互脚本在相同视口、主题、数据 fixture 下对照；Rune reducer/领域纯测；真实 `adlo-server` 协议契约测试；CEF/PTY/剪贴板/sysmon 使用临时 fixture/受控进程。
- 每个 R0 场景至少覆盖 light/dark、1280×800 与 640×480、左右栏折叠/展开、工具切换与键盘 roving、面板 resize/maximize、标题栏菜单/标签条操作；保留 old/new/diff/report 与新 golden。
- 旧版证据放入 `adlo/docs/parity/oracle/`（截图、DOM/style 摘要、来源 commit）；新证据沿用 `rune-app/tests/golden/`、`docs/parity/visual-parity/` 与 `docs/parity/evidence/`。
- 旧版 dev 实例必须用 `dev:stop` 清理；不允许修改 slot-2 源码或提交其构建产物。

## Out of Scope

- 完整远程/移动端/TLS/中继；
- 不在最终 UX 基线上的旧版内部实现细节、Tauri 命令桥、WebView2、旧 SQLite/数据迁移；
- 未登记为旧版行为的自由视觉重设计；
- 对旧版 bug 的逐项复刻。

## Further Notes

- R0 工单见 `issues/01`/`02`，R1 见 `issues/03`；R2 拆为 [R2 规格文档](./r2-workspace-files-spec.md) 与 `issues/04`（R2a 工作区/文件树，已完成）、`issues/05`（R2b 文件操作/搜索/大纲，已完成）、`issues/06`（R2c1 编辑器核心，已完成）、`issues/07`（R2c2a Files 头部与双栏几何，已完成）、`issues/08`（R2c2b1 文件历史与文本/Markdown 预览，已完成）、`issues/09`（R2c2b2 外部文件监听与外部修改提示，已完成）、`issues/10`（R2c2c1 图片预览与工作区媒体端点，已完成）、`issues/11`（R2c2d 文件菜单/搜索残差/多工作区入口，已完成）。R2 高级平台残差（HTML/PDF/Office/音视频预览、Markdown 代码高亮、每工作区独立展开树/DnD/工作区管理菜单）明确延后到 `issues/12`（blocked by R5/R8）。R3 变更面板见 [R3 规格文档](./r3-changes-panel-spec.md)：`issues/13`（R3a Git 状态与变更导航，已完成）、`issues/14`（R3b 单文件差异预览，已完成）、`issues/15`（R3c Git 暂存/放弃/提交，已完成）；补丁审阅/自动折叠/多工作区变更树/Git 可视化延后至 `issues/16`（blocked by R6/R8）。R4 终端见 [R4 规格文档](./r4-terminal-spec.md)：`issues/17`（R4a 真实 PTY 与右侧单终端，已完成）、`issues/18`（R4b 多标签/分屏、目录/profile 与中心终端，当前前沿）。
- ADR 0011 取代旧 ADR 0007 的视觉豁免与 ADR 0008 的右面板五区结构；账本 F-01/F-02/F-09 在 R0 完成前保持重开状态。
