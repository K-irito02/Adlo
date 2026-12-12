# 窗口偏直角、重型变更行号着色、Git 分支标签顺序持久化 — 设计说明（2026-12-13）

> 状态：已批准（2026-12-13），含“颜色按工作区分桶 + 删除即清 + 读写剪枝”调整。批准后进入 implementation plan。
> 关联进度：`docs/root-cause-to-close/2026-12/progress-2026-12-13-011450.md`

## 1. 意图与原因

三处桌面端体验问题：

1. 未最大化的应用窗口四角沿用 Windows 11 默认圆角，用户希望更“直”一些。
2. 右侧面板「变更」在超大差异文件走重型简化模式后，只保留 plain 双栏与行号；用户希望**只把发生变更的行号**染成红/绿，同时保持现有流畅性与“无语法高亮、无逐字标红、无合并按钮”的形态。
3. Git 可视化「分支图谱」的分支标签可拖拽排序，但顺序在重启后丢失；用户要求顺序按工作区持久化，颜色不受拖拽位置影响。

## 2. 目标 / 非目标

**目标**

- 桌面窗口未最大化时使用 Windows 原生 4px 小圆角；最大化时方角。
- 重型变更双栏：左侧栏被删/被改行行号红、右侧栏新增/被改行行号绿；未变化行保持默认色。视觉其余部分零变化。
- 分支标签拖拽顺序按工作区持久化；颜色继续由“分支名 → 持久 slot”映射决定，与顺序无关。

**非目标**

- 不恢复重型模式的 MergeView / 语法高亮 / 逐字标红 / 合并按钮。
- 不实现 2px 非原生圆角（`SetWindowRgn` / DWM 内存补丁），避免失去 DWM 阴影与窗口稳定性。
- 不改变分支标签颜色算法，不为颜色新增用户配置。
- 不把行号着色用于 light / degraded 模式的完整 DiffViewer（其已有各自的行级样式）。

**反目标（判定失败）**

- 打开重型文件后首帧被行差异计算阻塞，或滚动出现明显掉帧。
- 行号着色在无法可靠对齐时仍按大块区间乱标。
- 拖拽分支标签导致颜色变化。
- 窗口圆角改动破坏 DWM 阴影、拖动、缩放或命中区域。

## 3. 现状证据

| 事项 | 现状 | 证据 |
| --- | --- | --- |
| 窗口 | `decorations: false`，四角由 DWM 默认策略决定，未设置 `DWMWA_WINDOW_CORNER_PREFERENCE` | `adlo/src-tauri/tauri.conf.json:25` |
| 重型变更 | 确认后 `getHeavyPreviewPanes` 渲染 plain `CodeEditor`，`costTier === 'heavy'` 时不计算差异范围 | `DiffEditorSection.tsx:135-140, 379-433`、`heavyPreviewLimits.ts:72-92` |
| 分支标签 | `tagRowOrder` 仅 React state；颜色已按 name→slot 持久化 | `BranchGraph.tsx:1113-1203`、`branchLabelColors.ts` |

性能实测（本轮）：

| 样本 | 规模 | 结果 |
| --- | --- | --- |
| `adlo/pnpm-lock.yaml` 真实前后版本 | 10,928 → 11,121 行 / 357 KB → 363 KB | 有界匹配 0.82 ms |
| 同一文件整文件反转 | 11,121 行 | 约 28 ms（window=256） |
| 同一文件随机打乱 | 11,121 行 | 约 24 ms（window=256） |

## 4. 方案与已定决策

### 事项 1（已选 A）：DWM 原生小圆角

- 新增 `adlo/src-tauri/src/window_shape.rs`：`apply(window)` 读取 `is_maximized()`；非最大化 `DWMWCP_ROUNDSMALL`，最大化 `DWMWCP_DONOTROUND`；`DwmSetWindowAttribute(DWMWA_WINDOW_CORNER_PREFERENCE)`。
- `src-tauri/Cargo.toml` 增加 `Win32_Graphics_Dwm` feature。
- `main.rs`：页面加载显示窗口后应用一次；`RunEvent::WindowEvent::Resized`（label `main`）时重新应用，覆盖最大化/还原。
- 失败只记 `tracing::warn`，不影响启动。
- 纯函数 `corner_preference_for(is_maximized) -> DWM_WINDOW_CORNER_PREFERENCE` 单测覆盖两态；实际圆角由用户实机确认（OS 级，DOM 读不到）。

### 事项 2（已选：左右都标 + 不可靠即放弃）：行号 gutter 着色

- 新增纯函数 `heavyLineDiff.ts`：
  - 输入 base/current 文本，输出 `{ removed: Set<number>, added: Set<number> } | null`（1-based 行号）。
  - 有界上下文行匹配：窗口 256 行、连续 3 行上下文；正常局部增删改逐行对齐。
  - 可靠性门：无法在窗口内对齐的“未解析行”超过最大行数的 10%，或超过 40 ms 预算，或最大行数 > 50,000，返回 `null`（该文件不着色）。
  - 单侧为空（纯新增/纯删除）时另一侧全部标记。
- `DiffEditorSection.tsx` 在重型确认后，首帧后（`useEffect` + 0ms 定时器）计算；取消/切换文件时丢弃结果；`null` 不传 marker。
- `CodeEditor.tsx` 新增 `lineNumberHighlights`（`{ lines: ReadonlySet<number>, className }[]`）：
  - 用 `lineNumberMarkers` + 自定义 `GutterMarker.elementClass` 给行号 gutter 加类；不定义 `toDOM`，行号文本不变。
  - 拿到 `EditorView` 后按 `doc.line(n).from` 构建 `RangeSet`，经 Compartment 重配。
- `cm-overrides.css` 新增两条：`.adl-cm-line-number--removed { color: var(--danger) }`、`.adl-cm-line-number--added { color: var(--success) }`；仅行号数字变色。
- 不改变 plain 双栏结构、`language="plaintext"`、只读、行号/换行开关。

#### 事项 2 追加（用户验收后确定）：未变更行自动折叠与双栏同步

- **自动折叠**：由行匹配结果产出成对未变更段（`unchangedRuns`），`computeCollapsedUnchangedRangePairs` 在每段两端各留 3 行上下文，隐藏长度 ≥ 8 行的区间才折叠；某侧不足阈值则该侧保持可见。
- **折叠条形态与普通变更文件一致**：可点击虚线 +「N 行无变化」（复用 `cmFoldNoChanges`），悬停时文案与两侧虚线同时提亮；不再使用 `…` 作为自动折叠占位（行号区手动折叠仍保留 CodeMirror 自身占位，与普通文件相同）。
- **双栏同步**：折叠区间以「同一段未变更行在两侧成对」存储，点击任一侧的折叠条同时展开另一侧对应段；纯插入 / 纯删除不会让两侧序号错位。
- **滚动同步**：重型 plain 双栏挂载既有的 `scrollSync` 控制器（此前只有普通并排差异接线），按两侧 `scrollHeight` 比例同步，首尾对齐。
- **原生提示**：折叠条 `title` 直接使用折叠文案，行号区折叠箭头沿用 `cmFoldGutter` 的原生 `title`，不使用项目自定义 tooltip。

### 事项 3（已选：按工作区持久化，颜色与顺序都进 SQLite）：分支标签状态

- **不再使用浏览器 `localStorage`**（颜色和顺序一并迁走）。
- 新增 Git 专用窄路由：
  - `GET /workspace/git-vis/branch-label-state` → `IpcResult<GitVisBranchLabelState | null>`
  - `POST /workspace/git-vis/branch-label-state` ← `GitVisBranchLabelState`
  - 底层 `Database::get_state/put_state`，`app_state` key = `git_vis_branch_label_state`。
- **工作区分桶**（删除工作区即彻底清零，分支名不跨仓库累积）：
  ```ts
  interface GitVisBranchLabelWorkspaceState {
    colorSlots: Record<string, number>;
    labelOrder: string[];
  }
  interface GitVisBranchLabelState {
    workspaces: Record<string, GitVisBranchLabelWorkspaceState>;
  }
  ```
  Rust 侧同构 `GitVisBranchLabelState { workspaces: HashMap<String, GitVisBranchLabelWorkspaceState> }`。
- **主动清理（项目标准）**：
  - 即时：`workspace_sidebar::remove_from_sidebar` 删除工作区时，同步删除该 workspaceId 的分支标签状态。
  - 兜底：每次 GET/POST 都按 `workspaces` 表当前 id 集合剪枝，已不存在的工作区条目删除并写回；POST 先剪枝再落库。
  - 为此新增 server 模块 `git_vis_branch_label_state.rs`：`load` / `save` / `remove_workspace` / `prune_inactive`，handler 与 sidebar removal 共用。
- `WorkspaceBridge` 新增 `gitVisBranchLabelStateGet()` / `gitVisBranchLabelStateSet(state)`；四端同步：`httpBridge.ts`、`preview-bridge/preview-git.ts`、`mock/mock-workspace.ts`、契约测试。
- 预览模式无 SQLite：preview service 把同一 JSON 写到 `<cwd>/.adl-cache/git-vis-branch-label-state.json`（已 ignore），路由与 adl-server 同形。
- `BranchGraph` 新增 `workspaceId?: string`；`GitVisualizationView` 传 `activeWorkspaceTab`。
- 颜色：每个工作区独立 `colorSlots`，同工作区内 name→slot 稳定；首帧异步读取，读取后校正。拖拽/新增分支写回该工作区状态。
- 顺序：每个工作区独立数组；不设数量上限；`mergeBranchLabelOrder(persisted, fresh)` 保留持久顺序、新分支追加。颜色沿用 name→slot，与顺序无关。
- **项目规范**：新增规则文件 `.agents/rules/workspace-scoped-state.md`（并镜像 `.opencode` / `.trae`、登记 `RULES.md`），规定任何按 workspaceId 持久化的 UI 状态必须工作区分桶、删除即清、读写剪枝、测试覆盖删除路径与脏数据剪枝。
- 不读取、不迁移旧 `adl-git-vis:*` localStorage 数据；升级后首次启动重新分配颜色并采用默认分支顺序。

## 5. 验证

- 单测：`heavyLineDiff`（相同 / 插入 / 删除 / 修改 / 空侧 / 病态反转返回 null / 预算与行数上限 / 折叠区间成对产出）；`branchLabelState`（工作区隔离、合并、颜色 slot 校验、空/脏数据）；`corner_preference_for`；`cmCollapsedLines`（虚线 widget 点击回调、Compartment 挂载后生效）；`cmLineNumberHighlights`（真实 gutter DOM）。
- Rust：server 模块读/写 `app_state` 往返；缺失返 null、损坏 JSON 降级、GET/POST 自动剪枝无效工作区、`remove_from_sidebar` 即时删除对应条目。
- 双端桥接：`httpBridge` / `preview-bridge` / `mock` 契约测试同步；`check:changed`。
- 重型变更演示（用户要求）：在可恢复前提下用真实大文件制造插入/删除/修改；**直接启动 slot-2 桌面的单个 `dev:tauri` 实例**（按 exe 绝对路径清理，已核对不会影响 `D:\Adlo` 安装版与 slot-1 dev；端口 5175、identifier `com.adlo.app.slot-2` 隔离），打开变更面板展示红绿行号；提供截图与操作步骤，演示后 `git checkout --` 还原。
- 前端定向：`pnpm --dir frontend run test:one -- <相关文件>`；`check:changed` 含静态与受影响测试。
- 桌面：`pnpm run e2e` 或用户当手确认窗口四角（OS 级）；浏览器模式确认行号着色与标签顺序持久化；重型文件打开首帧/滚动由用户主观验收。
- 亮暗两套用 `ui-probe.mjs` 读取行号颜色计算样式，确认 `var(--danger)` / `var(--success)` 生效。
- 折叠与同步：CDP 实测滚动比例跟随、点击任一栏折叠条两栏同时展开；悬停折叠条前后读取 `::before` 边框色与文案色。

## 6. 留给实现者的决定

- 可靠性阈值（10% / 40 ms / 50,000 行）可在实测后收紧，但不得放宽到“按块乱标”。
- 行号 marker 是否需要同时给折叠 gutter 着色——不需要，仅行号。
- 分支标签状态是否需要清理已删除工作区条目——**需要**：删除工作区即时清理 + 读写时按 `workspaces` 表剪枝；状态按工作区分桶，颜色与顺序同删。该模式升级为项目规则。
