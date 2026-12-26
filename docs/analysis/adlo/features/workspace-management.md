# 工作区管理

## 整体架构

```
┌────────────────────────────────────────────────────────────────┐
│                    前端（React + Zustand）                      │
│                                                                │
│  features/                                                     │
│  ├── workspace-file-tree/      ← 工作区文件树                   │
│  ├── workspace-changes-tree/   ← 工作区变更树                   │
│  ├── workspace-browser/        ← 工作区浏览器                   │
│  ├── workspace-terminal/       ← 工作区终端                     │
│  └── multi-workspace/          ← 多工作区容器                   │
│                                                                │
│  components/workspace/                                          │
│  ├── CheckpointTimeline.tsx    ← 检查点时间线                   │
│  ├── ConflictBanner.tsx        ← 冲突横幅                       │
│  ├── GitSummary.tsx            ← Git 摘要                       │
│  ├── IndexStatus.tsx           ← 索引状态                       │
│  └── RepoMapView.tsx           ← 仓库地图                       │
│  └── ValidationSummaryBar.tsx  ← 验证摘要栏                     │
│                                                                │
│  stores/                                                        │
│  ├── slices/workspaceSlice.ts  ← 工作区状态切片                 │
│  ├── slices/gitSlice.ts        ← Git 状态切片                   │
│  ├── actions/workspaceActions.ts  ← 工作区 Action               │
│  ├── actions/workspaceLifecycleActions.ts ← 生命周期 Action     │
│  ├── actions/workspaceTreeActions.ts  ← 文件树 Action           │
│  ├── actions/gitActions.ts     ← Git Action                     │
│  ├── actions/searchActions.ts  ← 搜索 Action                    │
│  └── workspaceSelectors.ts     ← 工作区选择器                   │
└────────────────────────────────────────────────────────────────┘
                        │
                        ▼ IPC (tauri-bridge / preview-bridge / mock-bridge)
                        │
┌────────────────────────────────────────────────────────────────┐
│                Tauri 命令层                                    │
│                                                                │
│  src-tauri/src/commands/                                       │
│  ├── workspace.rs             ← 工作区 CRUD                    │
└────────────────────────────────────────────────────────────────┘
                        │
┌────────────────────────────────────────────────────────────────┐
│              workspace Crate（Rust）                            │
│                                                                │
│  crates/workspace/src/                                         │
│  ├── detect.rs     ← 工作区检测与打开                          │
│  ├── fs.rs         ← 文件系统操作（CRUD）                      │
│  ├── git.rs + git/ ← Git 快照/分支/变更检测                    │
│  ├── gitignore.rs  ← .gitignore 链解析                         │
│  ├── search.rs     ← 文本搜索（SearchWindow 分页）              │
│  ├── tree.rs + tree_cache_store.rs ← 文件树构建与缓存           │
│  ├── watch.rs      ← 文件变更监听                              │
│  └── preview.rs    ← 变更预览读取                              │
└────────────────────────────────────────────────────────────────┘
```

## workspace Crate

| 文件 | 导出项 | 说明 |
|------|--------|------|
| `detect.rs` | `detect_root`, `open_workspace`, `ensure_workspace_dir`, `stable_workspace_id`, `strip_verbatim_prefix`, `workspace_type` | 项目根检测（向上遍历找 `.git` 等标记）、工作区打开、创建模式目录确保（递归创建 / 单段名称落默认工作区根）、稳定 ID 生成、Windows 路径前缀处理 |
| `fs.rs` | `create_file`, `create_folder`, `delete_entry`, `duplicate_entry`, `move_entry`, `rename_entry` | 文件系统操作，支持工作区路径内的文件 CRUD |
| `git.rs` | `capture_git_snapshot`, `capture_git_snapshot_async`, `create_git_branch`, `git_has_local_changes`, `list_git_branches`, `switch_git_branch` | Git 操作：快照捕获（分支/HEAD/暂存/未暂存/未跟踪/冲突）、分支管理、本地变更检测（30 秒超时） |
| `search.rs` | `search_text`, `search_text_async` | 工作区文本搜索 |
| `tree.rs` | `build_retrieval_snapshot`, `build_retrieval_snapshot_async`, `list_tree`, `list_tree_children`, `list_tree_fresh`, `list_tree_force`, `invalidate_tree_cache` | 文件树：按目录懒加载单目录直接子项（主路径、无节点预算）；兼容全量树完整返回；检索快照构建与树缓存 |
| `preview.rs` | `read_change_preview` | 变更文件内容预览读取 |

### GitSnapshot 数据结构

```
GitSnapshot {
    is_repo: bool,
    branch: Option<String>,
    head: Option<String>,
    ahead: Option<i32>,
    behind: Option<i32>,
    staged: Vec<String>,
    unstaged: Vec<String>,
    untracked: Vec<String>,
    conflicts: Vec<String>,
    captured_at: i64,
}
```

## Tauri 命令

### workspace.rs

| 命令 | 说明 |
|------|------|
| `open_workspace` | 打开工作区（路径规范化、检测、持久化）；可选 `create=true` 时先确保目录存在（单段名称解析到默认工作区根） |
| `close_workspace` | 关闭工作区 |
| `list_workspaces` | 列出最近工作区 |
| `reorder_workspaces` | 工作区排序（固定/非固定） |
| `rename_workspace` | 重命名工作区 |
| `remove_workspace` | 移除工作区（从最近列表） |
| `get_app_info` | 获取应用信息 |

### Git/侧边栏命令

> Git/树/搜索/大纲命令经 `shared/ipc/workspace.ts` + `github.ts` 通道。下表命令名为 IPC 方法快照（以 `shared/ipc/` 为准）。

| 命令 | 说明 |
|------|------|
| `capture_git_snapshot` | 捕获 Git 快照（同步） |
| `capture_git_snapshot_async` | 捕获 Git 快照（异步） |
| `list_git_branches` | 列出 Git 分支 |
| `switch_git_branch` | 切换 Git 分支 |
| `create_git_branch` | 创建 Git 分支 |
| `git_has_local_changes` | 检查是否有本地变更 |

| 命令 | 说明 |
|------|------|
| `list_tree` | 获取完整工作区文件树（兼容全量树，不按节点数截断） |
| `list_tree_children` | 按目录列出工作区指定目录的全部直接子项（无节点预算） |
| `search_file_names` | 文件名范围检索（按工作区忽略分层、分页窗口） |
| `build_retrieval_snapshot` | 构建检索快照 |
| `search_text` | 文本搜索 |
| `read_file` | 读取文件内容 |
| `create_file_entry` | 创建文件/文件夹 |
| `delete_file_entry` | 删除文件/文件夹 |
| `rename_file_entry` | 重命名文件/文件夹 |
| `move_file_entry` | 移动文件/文件夹 |
| `duplicate_file_entry` | 复制文件/文件夹 |
| `read_change_preview` | 读取变更预览 |
| `read_media_file` | 读取媒体/办公二进制（base64 + MIME） |
| `stage_all` / `unstage_all` / `discard_all` | 全量暂存 / 取消暂存 / 放弃（无 HEAD 先清索引） |
| `commit` / `push` / `pull_ff_only` | 提交 / 推送（自动 upstream）/ 仅快进拉取 |
| `outline` | 代码大纲 |

### IPC 接口 (`shared/ipc/workspace.ts`)

```typescript
interface WorkspaceBridge {
  open(input: { path: string }): Promise<IpcResult<WorkspaceSummary>>;
  close(input: { id: string }): Promise<IpcResult<void>>;
  list(): Promise<IpcResult<WorkspaceSummary[]>>;
  listTreeForWorkspace(
    workspacePath: string,
    options?: { force?: boolean; allowStale?: boolean },
  ): Promise<IpcResult<WorkspaceTreePayload>>;
  listTreeChildrenForWorkspace(
    workspacePath: string,
    relativePath?: string,
  ): Promise<IpcResult<WorkspaceTreeChildrenPayload>>;
  searchFileNames(
    query: string,
    window?: WorkspaceSearchWindow,
    filter?: WorkspaceSearchFilter,
    workspacePath?: string,
    options?: { matchCase?: boolean },
  ): Promise<IpcResult<WorkspaceFileNameSearchPage>>;
  removeFromSidebar(input: { workspaceId: string }): Promise<IpcResult<WorkspaceSummary[]>>;
  rename(input: { id: string; name: string }): Promise<IpcResult<void>>;
  remove(input: { id: string }): Promise<IpcResult<void>>;
  readFile(input: { workspaceId: string; root: string; path: string }): Promise<IpcResult<WorkspaceFileDocument>>;
  search(input: SearchInput): Promise<IpcResult<SearchResult[]>>;
  // ... 更多方法
}
```

## 前端状态管理

### workspaceSlice.ts

| 字段 | 类型 | 说明 |
|------|------|------|
| `workspaces` | `WorkspaceState[]` | 当前打开的工作区列表 |
| `recentWorkspaces` | `RecentWorkspaceEntry[]` | 最近打开的工作区 |
| `activeWorkspaceId` | `string \| undefined` | 当前激活工作区 ID |
| `fileTreeData` | `Record<string, WorkspaceTreeNode[]>` | 文件树数据（按工作区 ID 索引） |
| `fileTreeExpanded` | `Record<string, Set<string>>` | 文件树展开状态 |

localStorage 持久化 key：`adl-ui:workspace-tree-expanded`、`adl-ui:workspace-changes-expanded`

### gitSlice.ts

```
GitSlice {
    gitSnapshot?: GitSnapshot;
    gitBranches: GitBranchSummary[];
    setGitSnapshot(snapshot),
    setGitBranches(branches),
    clearGitState(),
}
```

### 工作区相关 Action

| Action 文件 | 主要方法 | 说明 |
|-------------|----------|------|
| `workspaceActions.ts` | `openWorkspace`, `closeWorkspace`, `listWorkspaces`, `reorderWorkspaces` | 工作区 CRUD |
| `workspaceLifecycleActions.ts` | `initWorkspaces`, `activateWorkspace`, `deactivateWorkspace` | 工作区生命周期 |
| `workspaceTreeActions.ts` | `loadWorkspaceTree`, `loadWorkspaceDir`, `restoreExpandedWorkspaceDirs`, `ensureWorkspacePathLoaded`, `expandAllWorkspaceTreesInFileNav`, `refreshWorkspaceTreeDirs` | 文件树按目录懒加载、恢复展开、目录定位、展开全部第一层与刷新 |
| `gitActions.ts` | `fetchGitSnapshot`, `fetchGitBranches`, `switchBranch`, `createBranch` | Git 操作 |
| `searchActions.ts` | `searchWorkspace` | 工作区搜索 |

## 前端功能组件

### workspace-file-tree

| 组件 | 说明 |
|------|------|
| `MultiWorkspaceFileTree.tsx` | 多工作区文件树容器：按工作区组织、展开/折叠同步 |
| `WorkspaceFileTreeEntry.tsx` | 文件树条目：文件/文件夹图标、右键菜单、选中状态 |

### workspace-changes-tree

| 组件 | 说明 |
|------|------|
| `MultiWorkspaceChangesTree.tsx` | 多工作区变更树容器：聚合所有工作区的变更 |
| `WorkspaceChangesEntry.tsx` | 变更条目：变更类型图标、文件路径、变更数量统计 |

### 右侧面板导航树结构（文件 / 变更）

排查「点空白 / 标题高亮 / 滚动 / 展开」类问题时按这一层定位，不要从 `FileNavigatorShell`（1000+ 行）逐个 grep：

| 层 | 文件 | 职责 |
|----|------|------|
| 滚动 | `features/file-tree/CustomScrollArea.tsx` | 外壳 `adl-multitree` + 内层 `adl-multitree-scroll` + 自绘滚动条 |
| 段容器 | `features/tree/SectionTreeShell.tsx` | 渲染各段、吸顶类名、**点击空白清选**（`onClearSelection`）、拖拽处理器插槽 |
| 段语义 | `features/multi-workspace/MultiWorkspaceTreeShell.tsx` | 只把「段 = 工作区」语义包一层 |
| 段内容 | `features/workspace-file-tree/MultiWorkspaceFileTree.tsx`、`features/workspace-changes-tree/MultiWorkspaceChangesTree.tsx` | 按工作区渲染条目；`activeWorkspaceId` 只用于 `isCurrent` 高亮 |
| 条目 | `WorkspaceFileTreeEntry.tsx` / `WorkspaceChangesEntry.tsx` | 段头（点击 = 展开 + 选中工作区）与段内 `FileTree` |
| 高亮解析 | `regions/right-panel/navigatorHighlight.ts` | 三态：`undefined`（点空白显式清除）不回退、`null`（水合值）回退后端当前工作区、`string` 用派生结果 |
| 模式容器 | `regions/right-panel/NavigatorModePane.tsx` | 四面板导航模式首次激活后挂载、之后 `hidden` + `display` 显隐切换不卸载（文件面板 tree/search/outline；变更/浏览器/插件各模式） |
| 顺序合并 | `shared/customOrder.ts`、`features/file-tree/childOrder.ts` | 已拖拽项保持相对顺序；未列入的新建同级项按默认顺序插入同类区域；文件树/变更树、书签、插件共用 |
| 默认兄弟序 | `shared/workspaceTreeOrder.ts` | 与 Rust `list_tree_children` / `list_tree_complete` 对齐：目录在前 + 名称按 Unicode 码点序；乐观插入、mock 树与预览服务共用 |
| 拖拽节点解析 | `features/workspace-file-tree/useWorkspaceTreeDnd.ts` | 拖拽时按路径逐段解析节点 + 会话内缓存，避免挂载时遍历全树建 Map |

清选写入 `stores/slices/editorSlice.ts` 的 `clearFileTreeClickedNode` / `clearChangesTreeClickedNode`；「点空白却高亮某个工作区」的回归入口是 `navigatorHighlight.test.ts` 与对应面板接线断言。

### 右侧面板编辑器与差异编辑器

> 排查引号自动配对、输入法/输入事件、只读态、diff 扩展差异或编辑器挂载问题时，先按这一层定位，不要从 `EditorSurfaceShell` / `DiffEditorSection` 逐行 grep。

| 层 | 文件 | 职责 |
|----|------|------|
| 文件编辑 | `features/editor/CodeEditor.tsx` | 文件面板可编辑/只读 CodeMirror 表面；`baseExtensions` 定义语言、快捷键、自动配对与折叠等扩展 |
| 变更编辑 | `features/diff-viewer/DiffViewer.tsx`、`InlineDiffViewer.tsx`、`SideBySideDiffViewer.tsx` | 变更面板差异编辑器；行内与并排差异的修改侧可编辑，原稿侧只读 |
| 共用扩展 | `features/diff-viewer/sharedExtensions.ts`、`features/editor/closeBracketsConfig.ts` | 差异编辑器共享 CodeMirror 扩展；`editorCloseBracketsLanguageData` 收敛自动配对字符（保留括号、排除引号） |
| 外壳接线 | `regions/right-panel/EditorSurfaceShell.tsx`、`regions/right-panel/panels/DiffEditorSection.tsx` | 根据预览/编辑模式与文件类别选择 CodeEditor / DiffViewer，并处理只读态、挂载与回写 |
| 测试入口 | `features/editor/quoteInput.behavior.test.tsx`、`regions/right-panel/*EditorOptions.test.ts`、`features/diff-viewer/viewerSync.behavior.test.tsx` | 真实 `EditorView` 输入行为、编辑器选项与只读/回写接线断言 |

### workspace-browser

| 组件 | 说明 |
|------|------|
| `multiworkspacebrowser.tsx` | 多工作区浏览器面板 |

### multi-workspace

| 组件 | 路径 | 说明 |
|------|------|------|
| `MultiWorkspaceContainer.tsx` | `features/multi-workspace/` | 多工作区容器组件 |

### 工作区通用组件 (components/workspace/)

| 组件 | 说明 |
|------|------|
| `CheckpointTimeline.tsx` | 检查点时间线：Git 快照的时间线展示 |
| `ConflictBanner.tsx` | 冲突横幅：检测到 Git 冲突时显示横幅提示 |
| `GitSummary.tsx` | Git 摘要：分支名、变更数、提交 SHA |
| `IndexStatus.tsx` | 索引状态：暂存区/未暂存/未跟踪文件计数 |
| `RepoMapView.tsx` | 仓库地图：仓库文件结构可视化 |
| `ValidationSummaryBar.tsx` | 验证摘要栏：变更验证结果汇总 |

## 文件参考指南

| 路径 | 说明 |
|------|------|
| `crates/workspace/src/lib.rs` | workspace crate 入口 |
| `crates/workspace/src/detect.rs` | 工作区检测与打开 |
| `crates/workspace/src/fs.rs` | 文件系统操作 |
| `crates/workspace/src/git.rs` | Git 快照/分支管理 |
| `crates/workspace/src/search.rs` | 文本搜索 |
| `crates/workspace/src/tree.rs` | 文件树构建 |
| `crates/workspace/src/preview.rs` | 变更预览读取 |
| `crates/workspace/Cargo.toml` | workspace crate 依赖 |
| `src-tauri/src/commands/workspace.rs` | 工作区 Tauri 命令 |
| `src-tauri/src/commands/workspace.rs` | 工作区命令（旧 workspace_git.rs/workspace_sidebar.rs 已合并入） |
| `frontend/src/app/stores/slices/workspaceSlice.ts` | 工作区状态切片 |
| `frontend/src/app/stores/slices/gitSlice.ts` | Git 状态切片 |
| `frontend/src/app/stores/actions/workspaceActions.ts` | 工作区 Action |
| `frontend/src/app/stores/actions/workspaceLifecycleActions.ts` | 工作区生命周期 Action |
| `frontend/src/app/stores/actions/workspaceTreeActions.ts` | 文件树 Action |
| `frontend/src/app/stores/actions/gitActions.ts` | Git Action |
| `frontend/src/app/stores/actions/searchActions.ts` | 搜索 Action |
| `frontend/src/app/stores/workspaceSelectors.ts` | 工作区选择器 |
| `frontend/src/app/features/workspace-file-tree/MultiWorkspaceFileTree.tsx` | 多工作区文件树 |
| `frontend/src/app/features/workspace-file-tree/WorkspaceFileTreeEntry.tsx` | 工作区文件树条目 |
| `frontend/src/app/features/workspace-changes-tree/MultiWorkspaceChangesTree.tsx` | 多工作区变更树 |
| `frontend/src/app/features/workspace-changes-tree/WorkspaceChangesEntry.tsx` | 工作区变更条目 |
| `frontend/src/app/features/workspace-browser/multiworkspacebrowser.tsx` | 工作区浏览器 |
| `frontend/src/app/features/multi-workspace/MultiWorkspaceContainer.tsx` | 多工作区容器 |
| `frontend/src/app/regions/StatusBarGitInfo.tsx` | 状态栏 Git 信息 |
| `frontend/src/app/components/CreateWorkspaceModal.tsx` | 新建工作区弹窗 |
| `frontend/src/app/components/WorkspaceSplitButton.tsx` | 工作区分割按钮 |
| `frontend/src/app/components/WorkspaceRemoveConfirmDialog.tsx` | 「移出该工作区」确认对话框 |
| `frontend/src/hooks/useDragDropWorkspace.ts` | 工作区拖放 Hook |
| `frontend/src/shared/ipc/workspace.ts` | 工作区 IPC 接口定义 |
