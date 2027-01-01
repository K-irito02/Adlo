# Adlo（阿洛）— Agent 导航地图

本仓库（`slot-1` 分支）是 Adlo 的**长期 Rune 原生重写**工作区：从零逐步重建桌面 / Web（后续移动端）应用，旧桌面仅作行为 oracle 与回退参考。

## 当前阶段

- **阶段：M2 R0/R1/R2/R3 核心与 R4a 已完成；R4b（`issues/18`）进行中，中心终端共享会话/创建前选择卡/独立中心终端标签与标题栏返回/右侧多标签/标签右键菜单/会话重命名与批量关闭/终端目录/分组折叠与组内新建、空分组“新建终端”启动入口/分组“更多”菜单与独立默认终端策略/目录“移出该工作区”确认对话框与真实移除/Shell 与工作区选择/偏好持久化/真实 Shell 可用性检测动态菜单/WSL 检测、终端设置页手动注入与失效发行版 guard、中心 31px 工具条、窗口尺寸动态同步、终端“更多”菜单（字号重排/显示偏好/杀死并重建会话）、有界滚动历史与贴底滚轮查看、终端内搜索、中心/右侧分屏核心（独立 PTY 窗格、焦点与输入隔离、等分尺寸同步、最大化与提升关闭）与分屏自由布局（均分/自由切换、边界线拖拽、自由窗格移动/缩放、恢复自动布局）、四向分屏按钮与键盘菜单（缺角四象限直接分屏、方向键与 Enter/Space/Escape 菜单循环回焦、Alt+Shift+方向快捷键、悬停富提示）、均分模式自定义布局卡片（真实迷你图、点选/拖拽交换、撤回/取消、单字符标注、身份色、自动关闭）、布局持久化（均分/自由布局 ui-state 存档与同身份恢复）、跨完整重启终端标签恢复（保存面板/中心标签与窗格描述、布局、标题/标注/颜色/活动目标，重启后以真实新会话逐个重建并重映射布局，不重连旧 PTY）、最近点击窗格语义（点击切换焦点、动作按钮区不激活、点击已退出窗格在原位重建会话）、终端鼠标选区与复制/粘贴（原生拖拽/双击/三击与 Shift+点击扩展，暗/亮 editor-selection 选区底色对齐旧版，Cmd/Ctrl+C 复制、Cmd/Ctrl+V 与 Shift+Insert 粘贴，纯文本/图片/文件剪贴板分流，空选区 Ctrl+C 透传 PTY）、基础 ANSI SGR（Ghostty 基础 16 色/256 色/真彩色、粗体/暗色/斜体/下划线/反显，当前屏幕与滚动历史按字符区间归档）、当前屏幕纯文本 URL（http/https）识别与单击打开（悬停指针反馈、拖拽/选区不误触，滚动历史不建链接）、终端主题与光标（`--bg-terminal` 暗 `#0c0c0c`/亮 `#f8f8f8`、DECTCEM/DECSCUSR 形状、失焦空心块与聚焦 600ms 闪烁、备用屏幕/滚动区域/常用控制序列）、终端目录与标签行旧版对齐（34px 分组头与文件夹折叠按钮、悬停操作/渐隐与当前目录选择、点击外部清除、右键指针定位分组菜单与 150ms 子菜单延迟、profile 图标与标签悬浮“在中间区显示/关闭”按钮）及旧版终端 CDP 基线（含分屏均分/自由布局亮暗与悬停/抓取态、增加终端悬停提示与四向菜单、自定义布局卡片亮暗与交换态、目录空组新建终端亮暗、目录悬停/当前/右键菜单亮暗、窗格激活行为、终端选区亮暗、网页链接亮暗）已完成。** M0/M1 功能回归通过；R0 旧壳、R1 左栏、R2 文件面板、R3 变更面板、R4a 右侧单终端、R4b 中心终端选择卡/独立中心终端标签与右侧目录分列/右侧多标签与目录/分组更多菜单与默认终端策略/工作区移除确认与真实移除/重命名/工具栏/分组交互/偏好/Shell 与 WSL 检测/尺寸同步/更多菜单/标签右键菜单/滚动历史/搜索/分屏核心/分屏自由布局/四向分屏按钮与菜单/WSL 设置/重启恢复/选区与复制粘贴/目录标签行视觉对齐证据完整（278 项 Rune 测试、82 张 golden、真实服务契约 35+2+3+5 项、268 项适配器测试、127 项插件内核测试、46 项 browser-engine 测试、31 项 domain 测试、24 项协议测试），旧版 TerminalPanel/中心终端/中心标签亮暗与悬停态/分屏均分与自由布局/四向分屏按钮与菜单/WSL 设置/分组更多菜单/移除工作区确认框/终端选区/基础 ANSI SGR/网页链接/目录悬停与右键菜单亮暗基线已落入 `docs/parity/oracle/`。R2 平台残差延后到 `issues/12`（blocked by R5/R8）；R3 patch review/高级 Git 延后到 `issues/16`（blocked by R6/R8）；R5 浏览器（R5a CEF OSR 真实引擎/运行时/Rune 宿主、R5b 新标签页快捷/端口/背景、R5c 页面输入转发、R5d 书签/历史/导航器/搜索引擎、R5e 下载账本与面板已落；R5f 偏好/默认浏览器已落，视频背景/DSH auth token/页面剪贴板/Range 续传/导入导出 UI/跨重启恢复/新场景基线等为残差）、R6 Harness（R6a 网络源/版本管理、R6c DSH 运行时与 launcher/端口冲突/重启确认已落；R6d/e 延迟源切换/启动恢复/OpenCode shims 为残差）、R7 插件（R7a 内核/服务端/面板、R7b 分类树/搜索/拖拽/持久化已落；R7c Web 沙箱/总线/内容脚本/翻译运行时为残差）、R8 设置与壳（R8a 设置搜索/重置/General/Workspace/Shortcuts/About、R8b Storage 只读状态/Browser 设置/默认浏览器/Open-method/Environment、R8c 通知中心/更新检查/冲突通知已落；Storage 迁移/树缓存/运行期挂起与 Agent hook/更新下载安装/缩放菜单为残差）（侧栏“默认为终端”经源码/CDP 核实即目录分组“更多”菜单的默认终端二级菜单，Round 10 已有，Round 24 补齐组头右键菜单与目录/标签视觉，无额外 launcher 入口；完整重启的终端标签恢复已实现：旧 PTY 不重连，按保存的标签/布局重建新会话；旧版自由窗格移动/缩放与布局卡交换已实现，无独立跨窗格拖拽/边界线键盘调整功能；旧版窗格最大化仅由动作按钮触发，无双击最大化；Rune 已实现该按钮），不伪造会话或输出。
- 后续 UI 切片按 [M2 规格](adlo/docs/features/m2-legacy-ui-parity/spec.md) 的 R1–R8 顺序推进；R0a/R0b 的收口工单在 `adlo/docs/features/m2-legacy-ui-parity/issues/`。每个切片先读对应 `features/<slug>/spec.md` 与逐票 `issues/`，旧版 `slot-2` 用 dev + CDP 作为活 Oracle。
- 旧 Rune/后端源码在备份目录（600 个文件，关键路径已核对）；新实现位于 `adlo/crates/` 与 `adlo/rune-app/`。逐票证据见各工单与对等账本，视觉证据见 `adlo/rune-app/tests/golden/` 与 `adlo/docs/parity/visual-parity/`。

## 关键路径

| 路径 | 用途 |
| --- | --- |
| `adlo/` | 新的实现 workspace（Rust + Rune） |
| `adlo/docs/` | 唯一设计/规划/决策文档区（详见 `adlo/docs/README.md`） |
| `adlo/rune-app/` | Rune 应用 crate（`adlo-rune`，可执行文件 `adlo`；M0 建立） |
| `E:/AI-DIGITAL-LIFE/SourceWorkspace`（main）与 `.../slot-2` | 旧 Tauri + React 桌面 oracle（只读参考，不修改） |
| `E:/AI-DIGITAL-LIFE/SourceWorkspace-worktrees/slot-1/references/` | 上游参考仓库：`rune`、`opencode`、`ghostty`、`bklit-ui`（只读参考） |
| `E:/AI-DIGITAL-LIFE/Backup/slot-1工作树分支从零实现为Rune的备份目录` | 旧规则/文档/历史/脚本/旧源码备份（不重新拷回） |

## 不可违反的约定

1. **分支固定 `slot-1`**；不改其它工作树源码，不推送（除非用户明确批准）。当前 2–3 天冲刺经用户明确授权：可创建临时本地分支/独立 worktree（如 `adlo-r4-*`、`adlo-r5-*`）并行推进，最终只合入 `slot-1`，完成后清理临时 worktree；`main`/`slot-2` 仍只读。**Worktree/磁盘纪律**：优先复用少量 worker worktree（保留其 `adlo/target` 避免每个切片全量重编译），不要为每个切片无限新建 worktree；每个切片合并且测试通过后立即运行 `node adlo/scripts/worktree-gc.mjs --apply` 删除已合并且干净的 worktree、分支与 target，并用 `node adlo/scripts/worktree-gc.mjs` 检查磁盘占用；多代理并行时避免在多个 worktree 同时保留重复的 10GB+ target。
2. **旧版只读**：`main` / `slot-2` 是功能行为 oracle；可以读/运行对照，不可改。当前 2–3 天冲刺经用户明确授权：可把旧版 Rust 后端实现移植/适配进 `adlo-adapters`/`adlo-server`（保持 `adlo`/`ADLO_` 命名与分层边界）；Rune UI 仍从零原生实现，不复制旧 React 组件，设计 token/SVG 图标/文案表/静态资源可复用。
3. **命名**：新体系所有标识统一使用完整前缀 `adlo` / `ADLO_`（crate、二进制、环境变量、CLI、协议字段、配置键）；旧 `adl` 命名只留在备份与 oracle。
4. **对等口径**：旧版 UI/UX 是硬基线（[ADR 0011](adlo/docs/adr/0011-legacy-ui-ux-hard-baseline.md)）：布局几何、颜色、字体/图标、文案、键位与鼠标/键盘/焦点流程须等价；React DOM/CSS 或抗锯齿无需逐像素一致。未实现能力按 ADR 明确禁用/空态，不伪造数据；任何有意差异登记到 `adlo/docs/parity/feature-ledger.md`。
5. **文档口径**：术语、ADR、架构、对等账本、功能规格与工单只写在 `adlo/docs/`（`GLOSSARY.md`、`adr/NNNN-slug.md`、`features/<slug>/spec.md` 与 `issues/NN-slug.md`）；模块级规则就近放模块 `README.md`；不要再创建历史型文档堆。
6. **参考仓库更新**：`references/rune` 与 `references/opencode` 只作参考，更新 pin 需经用户确认并同步 `adlo/Cargo.lock` 与测试。
7. **文档/工具勿凭空扩写**：实现前先读对应规格与工单；目录、命名、依赖方向以 `adlo/docs/architecture/module-layout.md` 为准。
8. **组件复用与旧版对齐**：大型核心组件（Markdown、Diff、代码编辑器、Tree/Table、Dialog/Menu 等）优先评估并复用 Rune 官方/rune-kit 组件或示例；小型 UI（搜索条、标签行、工具条、按钮等）按 ADR 0011 用 `slot-2` dev + CDP 实测基线对齐，不采用官方默认皮肤替代旧版。取舍与适配见 [ADR 0013](adlo/docs/adr/0013-official-components-and-legacy-ui.md)。

## 文档地图

- `adlo/docs/README.md` — 文档总索引
- `adlo/docs/GLOSSARY.md` — 领域术语与 `_Avoid_` 规范用词
- `adlo/docs/adr/` — 架构决策记录（一决策一文）
- `adlo/docs/adr/0013-official-components-and-legacy-ui.md` — 大型组件优先 Rune 官方、小型 UI 对齐旧版的分工
- `adlo/docs/architecture/overview.md` — 目标架构与分层
- `adlo/docs/architecture/module-layout.md` — 目录/模块/依赖规则
- `adlo/docs/design-system/README.md` — 设计系统与组件库基线
- `adlo/docs/parity/feature-ledger.md` — 旧版 → 新版功能对等账本
- `adlo/docs/features/m0-foundation/spec.md` 与 `issues/` — M0 基座规格与逐票工单
- `adlo/docs/features/m1-shell-settings-environment/spec.md` 与 `issues/` — M1 壳/设置/环境首启规格与逐票工单
- `adlo/docs/features/m2-legacy-ui-parity/spec.md` 与 `issues/` — M2 R0–R8 切片；R0/R1/R2、R3 核心与 R4a 已落地，延后项 `issues/12`/`issues/16`，下一前沿 R4b（`issues/18`）
- `adlo/docs/features/m2-legacy-ui-parity/r2-workspace-files-spec.md` — R2 工作区/文件面板八票规格；工单 `issues/04`–`11`，延后项 `issues/12`
- `adlo/docs/features/m2-legacy-ui-parity/r3-changes-panel-spec.md` — R3 变更面板规格；工单 `issues/13`–`15`，延后项 `issues/16`
- `adlo/docs/features/m2-legacy-ui-parity/r4-terminal-spec.md` — R4 终端规格；`issues/17` 已完成，`issues/18` 已收口
- `adlo/docs/parity/oracle/README.md` — 旧版 slot-2 dev/CDP 证据链与 R0 对照图
- `adlo/docs/research/rune-react-migration.md` — Rune 官方 React→Rune 迁移指引与 Markdown/Diff 官方组件复用调研

本机已安装 Rune 官方技能 `.agents/skills/rune/SKILL.md`（来自 anomalyco/rune `skills/rune`，记录于 `.agents/.skill-lock.json`；`skills/` 与 lock 按仓库约定不入库）。

## 常用命令（新骨架建立后生效）

```powershell
cd adlo
cargo check -p adlo-rune
cargo test -p adlo-rune --lib
cargo clippy -p adlo-rune --all-targets -- -D warnings
node scripts/scene-smoke.mjs     # 无头场景树与 accessibility smoke
node scripts/golden.mjs          # 截图 golden 回归（--update 需在账本说明）
node scripts/visual-parity.mjs   # 旧/新/差分报告；旧 Oracle 不可用时明确降级
node scripts/check.mjs           # 格式/lint/测试/wasm/场景/golden 一条命令
```

## 旧遗留说明

旧规则、技能、脚本、历史计划与设计文档已归档到备份目录；不要从 `main` 或备份把旧治理文件直接拷回。需要查阅旧行为时读备份或 `main` 源码。
