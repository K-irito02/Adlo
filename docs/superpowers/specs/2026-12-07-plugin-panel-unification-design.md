# 插件面板统一与主内容区重设计 — 设计说明（2026-12-07）

> 状态：待用户批准。批准后进入实现（事项 1）与原型（事项 2）。
> 关联进度：`docs/root-cause-to-close/2026-12/progress-2026-12-07-130800.md`

## 1. 意图与原因

右侧面板的「插件」工具有两处与其它面板不一致：

1. **左栏三处「树/列表」是三套独立实现**，观感各写各的：插件目录 26px 自建行、文件树 24px + 34px 工作区头、书签列表 34px 分类头 + 28px 扁平行。用户要求插件目录 ≡ 文件树、插件列表 ≡ 书签列表，且必须是**同一套实现**而不是"看起来像"。
2. **插件主内容区结构倒置**：插件自己的面板被压成 320px 的 iframe 缝，宿主元信息占据整屏；同一状态重复出现四次（徽标 / 按钮高亮 / 「当前状态」文案 / 摘要）；详情区大量内联样式与原生 `<ul><input type=checkbox>`，与设计系统脱节。

## 2. 目标 / 非目标

**目标**

- 两个面板（文件、浏览器）与插件面板共用同一组树/列表组件；改一处，三处一致。
- 插件主内容区按"宿主信息是插件的容器"重新组织，用户可在浏览器里对比 3 套原型后选定。

**非目标**

- 不改文件面板、浏览器面板的**行为与外观**（只改内部实现来源）。
- 不改插件内核、IPC、授权语义、存储。
- 不引入新依赖。

**反目标（判定失败）**

- 三处仍需各自维护一份行样式 / 行 DOM。
- 原型只换配色而不是结构。
- 为了统一而让插件树丢掉拖拽重排、分类右键、悬停「添加插件」。

## 3. 现状证据

| 面板 | 顶层结构 | 行组件 | 行高 |
| --- | --- | --- | --- |
| 文件-文件树 | `.adl-multitree-entry__header`（工作区头，吸顶 34px） | `FileTree` + `TreeNodeRow` | 24px |
| 浏览器-书签列表 | `.adl-browser-category__label`（20px）+ `MultiTreeEntryShell` 34px | `BrowserTreeEntryFlatList` | 28px |
| 插件-目录 | 自建 `.adl-plugin-tree__head`（26px，吸顶，逐层 sticky） | 自建 `.adl-plugin-tree__plugin` | 26px |
| 插件-列表 | 无 | 自建 `.adl-plugin-list__row`（两行：名称 + 分类路径） | 28px |

`PluginCategoryTree.tsx` 自行递归、自行吸顶、自行画行；`files-panel-core.css:429-720` 是它专属的样式块。这是"三套实现"的直接证据。

## 4. 方案（事项 1，已选 B）

把已有的三块半成品抽象成**一套通用组件**，三个面板都变成消费者：

```
features/tree/                      ← 通用层（新增/改造）
  SectionTreeShell.tsx              ← 多段容器：段列表 + 吸顶头 + 空态 + 点击外部清选中 + DnD 处理器插槽
  SectionHeader.tsx (= 现有 MultiTreeEntryShell，补 data 属性透传)
  FlatEntryList.tsx                 ← 扁平列表（分页窗口化），从 BrowserTreeEntryFlatList 抽出
features/file-tree/                 ← 已有，不动
  FileTree / TreeNodeRow            ← 层级行（24px，chevron/图标/名称/计数/meta）
```

映射关系：

| 通用概念 | 文件面板 | 浏览器列表 | 插件目录 | 插件列表 |
| --- | --- | --- | --- | --- |
| 段（Section） | 工作区 | 工作区目录 / 自建目录 / 历史目录 | 顶层分类 | 顶层分类 |
| 段头 | 工作区头 34px | 34px 目录头 | 分类头 | 分类头 |
| 层级行（目录） | 子目录 | — | 嵌套子分类 | — |
| 叶行（文件） | 文件（类型图标） | 书签（favicon） | 插件（插件 Logo） | 插件（插件 Logo） |
| 扁平叶子 | — | 扁平书签行 28px | — | 扁平插件行 28px |

落地步骤：

1. `SectionTreeShell` 由 `MultiWorkspaceTreeShell` 泛化而来（`items: readonly { id: string }[]`），`MultiWorkspaceTreeShell` 退化为薄包装，文件/变更面板零改动。
2. `FlatEntryList` 由 `BrowserTreeEntryFlatList` 抽出：`items: { key, icon, label, trailing?, onActivate, onContextMenu }[]`，保留分页窗口化（80 行/页）。
3. 插件目录 = `SectionTreeShell` + `SectionHeader` + `FileTree`：分类 → 节点树，插件 → file 节点，`renderIconBefore` = `PluginLogo`（你指定的「插件 Logo ≡ 文件类型图标 ≡ 书签 favicon」），`renderCount` = 插件数，`renderMeta` = 状态点 / 版本。
4. 插件列表 = `SectionTreeShell` + `SectionHeader` + `FlatEntryList`。
5. 保留：插件树的拖拽重排（`usePluginTreeDnd`，通过 `TreeNodeRow` 新增的行属性透传 `data-plugin-dnd`）、分类右键、悬停「添加插件 / 分类操作」。
6. 删除：`PluginCategoryTree.tsx`、`PluginFlatList.tsx` 及 `.adl-plugin-tree__*` / `.adl-plugin-list__*` 样式块（由通用组件承担）。

## 5. 方案（事项 2，待原型选定）

三套结构性不同原型，共用底部切换条，跑在 `pnpm run prototype:serve`（5200）：

- **A｜宿主优先**：插件面板占满主区；宿主元信息收进顶部紧凑条 + 可折叠「详情与权限」抽屉。
- **B｜上下分栏**：上=插件面板（最小高度可拖），下=宿主信息；状态与操作合成一条。
- **C｜档案式**：主区是一张纵向档案页：大标题 + 一行状态 + 插件面板作为区块 + 权限为列表行。

约束（三套共同）：复用项目既有控件（`.adl-btn`、`.adl-settings-toggle`、`.adl-settings-card/-row`、`MultiTreeEntryShell` 观感），插件面板高度自适应、主区单一滚动，不删任何功能项。

## 6. 验证

- 事项 1：三面板 DOM 快照对比（同一行组件产物一致）；插件树拖拽/右键/悬停按钮的既有用例全绿；`check:changed`。
- 事项 2：原型由用户挑选；落地后用 `ui-probe.mjs` 读亮/暗两套计算样式；主观验收由用户完成。

## 7. 留给实现者的决定

- 插件分类在目录模式下是否仍支持「三层以上嵌套」——保留，`FileTree` 支持任意层。
- 树行内是否显示版本号——`renderMeta` 承载，默认 `v0.1.0` 弱化色，可在实现时按原型定稿。
