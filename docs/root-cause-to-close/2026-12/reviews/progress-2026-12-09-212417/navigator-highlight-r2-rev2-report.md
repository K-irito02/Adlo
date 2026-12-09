## 范围

- scope：navigator-highlight
- phase：r2
- rev：2
- 快照：`.review-diffs/manifest-r2-rev2.md`（4 个文件）
  - `adlo/frontend/src/app/regions/right-panel/FileNavigatorShell.tsx`
  - `adlo/frontend/src/app/regions/right-panel/navigatorHighlight.ts`
  - `adlo/frontend/src/app/regions/right-panel/navigatorHighlight.test.ts`
  - `adlo/frontend/src/app/regions/right-panel/panels/ChangesTreePanel.tsx`

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 [low][文档] `FileNavigatorShell.tsx:213-215`：「点空白不改变检索绑定」与跟随模式回退 derived 的事实不符 → **已关闭**。
  - 旧表述已删除：全目录检索 `不改变检索绑定 / 点空白只关闭高亮` 零命中（`grep` 于 `adlo/frontend/src/app/regions/right-panel`）。
  - 新注释逐句对照实现：
    - 「显式选择（检索设置可切换）优先；缺省/陈旧时取面板的 `activeWorkspaceId`」← `FileNavigatorShell.tsx:216-219`：`searchTargetWorkspaceId` 有效且在可见列表时优先，否则取 `activeWorkspaceId`；`SearchSettingsDialog.tsx:192-195` 的绑定保存确实写 `setSearchTargetWorkspaceId`。
    - 「标题高亮可被点空白关闭」← `FileNavigatorShell.tsx:206-211` 经 `resolveNavigatorHighlightWorkspaceId`，`undefined` 直接返回 `undefined`；`editorSlice.ts:278-298`（`clearFileTreeClickedNode`）确把该字段置 `undefined`。
    - 「检索目标仍取该值（清除后回退到后端当前激活工作区）」← `FileNavigatorShell.tsx:205`：`storedActiveWorkspaceId` 在 raw 为 `undefined` 时为 `undefined`，`activeWorkspaceId` 由 `derivedActiveWorkspaceId`（后端 `currentWorkspace` 派生）补位；绑定 effect `FileNavigatorShell.tsx:623-645` 跟随模式取 `activeWorkspaceId`，清除后即绑定该回退值。
    - 「两者相互独立」← 高亮解析入口与检索目标状态分别来自 `fileNavigatorActiveWorkspaceId` 与 `searchTargetWorkspaceId`，仅共享 `activeWorkspaceId` 作缺省值；清除态下二者分离。
    - 括号「（事项 3：默认绑定"高亮竖线 + 常驻灰色背景"的工作区）」：`默认` 限定在未显式清除的常态；该态下 `activeWorkspaceId` 同时是 `isCurrent` 来源（`MultiWorkspaceFileTree.tsx:112` → `.is-current` 灰底 + 3px 竖线，见 `file-tree-core.css:144-170` 注释），故与常态行为相符；清除例外已由同句前半明确写出，不构成新的错误断言。
  - 其余改动注释同步核对：`FileNavigatorShell.tsx:435-439`「缺省跟随选中工作区；无则回退后端」与 `searchScopeWorkspaceName` 的 `?? appInfo?.currentWorkspace?.name` 一致；`FileNavigatorShell.tsx:620-622`「跟随/固定」与 `623-645` effect 分支一致；`ChangesTreePanel.tsx:156-160` 与共用解析器一致；`navigatorHighlight.ts:7-19` 三态与 `editorSlice.ts:109-111`、`registry.ts:731-744`（fallback `null`、清除落盘 `null`）一致。

## 新增发现

- 无。定向复核未见本次修复引入的回归或契约错误：
  - 解析结果仅作树 `activeWorkspaceId` 传递，两个树组件均只用它计算 `isCurrent`（`MultiWorkspaceFileTree.tsx:112`、`MultiWorkspaceChangesTree.tsx:104`），未影响新建目标 / 检索绑定 / 预览目标。
  - `ChangesTreePanel` 新增的原始三态订阅是解析器所必需（`activeWorkspaceId` prop 已被折叠为派生值）；生产代码没有自动路径把这两个导航字段置 `undefined`（`setFileNavigatorActiveWorkspace` 仅在用户点击处调用，`FileNavigatorShell.tsx:221-226`；`setChangesNavigatorActiveWorkspace` 仅测试调用；`clearEditorState` 当前无调用方）。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
