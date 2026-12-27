# 工作区导航与编辑器源码参照

本页只定位界面接线和易遗漏的分层；持久化、预览与文件访问的边界以 [工作区与检索](../../../architecture/current/workspace-and-retrieval.md) 和 [任务治理](../../../architecture/current/task-governance.md)为准。路径相对 `adlo/frontend/src/app/`。

## 文件与变更导航

| 关注点 | 入口 | 核对方式 |
| --- | --- | --- |
| 滚动、段、选择 | `features/file-tree/CustomScrollArea.tsx` · `features/tree/SectionTreeShell.tsx` · `features/multi-workspace/MultiWorkspaceTreeShell.tsx` | 外壳负责滚轴，段不是工作区；`onClearSelection` 所在的空白点击是明确操作 |
| 工作区文件/变更 | `features/workspace-file-tree/`、`features/workspace-changes-tree/`、`features/workspace-browser/` | 列表更新、选择和实际打开目标是不同层；File tree 与 Changes tree 不互相回写 |
| 高亮与保活 | `regions/right-panel/navigatorHighlight.ts` · `regions/right-panel/NavigatorModePane.tsx` | `undefined`、水合的空值与显式工作区分别解释；切换模式用可控隐藏，免丢 scroll/展开 |
| 拖拽、兄弟序 | `features/workspace-file-tree/useWorkspaceTreeDnd.ts` · `shared/customOrder.ts` · `features/file-tree/childOrder.ts` · `shared/workspaceTreeOrder.ts` | 先看排序纯函数再看调用处；默认按目录/码点，已拖拽项保相对次序；Rust 与预览镜像要同义 |

### 右侧面板导航与文件树

`FileNavigatorShell` 可承载多个子视图；工具切换不等于逻辑删除，切换文件区视图要保留展开与滚动。导航高亮来自显式选择或水合后的 active workspace，不能从“当前可见树的第一项”代替。移除工作区后，其稳定 ID 不能继续成为有效高亮或持久化配置的目标。

排序辅助模块由文件树/变更树、书签/插件等复用；最后写入顺序、未建节点、重命名和同目录修改要按最新实际列表合并。`treeLazy.ts` 持有按目录加载的直接子项映射，`list_tree_children` 的返回形状与预览补齐在共用入口；不要只改主 pane 而遗漏预览、兼容整树、复制/移动的 cache invalidation。源码断言应与行为回归成对，不能只用实现中的名字证明正确性。

## 编辑、差异与回写

`features/editor/CodeEditor.tsx` 是可编辑/只读 CodeMirror 表面；`features/diff-viewer/DiffViewer.tsx` 协调内联/并排及重 diff 档。二者共用的 `sharedExtensions.ts` 与括号规则 `closeBracketsConfig.ts` 是行为配置的复用点，不把差异编辑的同一种输入行为自动当成文件编辑行为。

外壳 `regions/right-panel/EditorSurfaceShell.tsx` 与 `regions/right-panel/panels/DiffEditorSection.tsx` 依文件类型/模式选组件，承载选区、挂载、只读态、保存和返回，不应在两边分别维护一份冲突策略。对照 `editorSavePipeline.ts`、watcher action 与 `features/editor/*EditorOptions.test.ts`，确认当前文件、脏态、保存代际和回声归因；查看和冲突不是同一状态。针对真实 `EditorView` 的回归可用 `quoteInput.behavior.test.tsx`、`viewerSync.behavior.test.tsx`，最终覆盖由场景决定。

代价分档由 `classifyDiffTier` 与 `classifyDiffTier` 的真实调用点；依赖它是“预判成本、确认后 plain 双栏”，不用 `changePreviewDiffRanges` 的精确 DP 格数笼统判断所有差分成降级。新增分档前查其调用方和现有确认门。对应契约见 [工作区与检索](../../../architecture/current/workspace-and-retrieval.md)。
