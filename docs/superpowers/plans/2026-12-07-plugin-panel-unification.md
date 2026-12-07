# 插件面板统一 + 主内容区重设计 · 实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 让「插件」面板的目录/列表两模式复用文件树与书签列表的同一组组件，并按用户选定的原型重做插件主内容区。

**Architecture:** 先抽出两件通用原语（`SectionTreeShell` 多段容器、`FlatEntryList` 扁平列表），让文件/变更/浏览器三个既有面板退化为薄包装（零外观变化），插件面板改为这两件原语的消费者。主内容区按原型定稿重排为「插件面板为主体 + 宿主信息为容器」，全部复用既有 `.adl-btn` / `.adl-settings-*` / CSS token。

**Tech Stack:** React 19 + TypeScript + Zustand + 纯 CSS（`src/styles/regions/rightpanel/`）+ Vitest。

**Spec:** `docs/superpowers/specs/2026-12-07-plugin-panel-unification-design.md`

## Global Constraints

- 不改文件面板 / 变更面板 / 浏览器面板的**外观与行为**；只换内部实现来源。
- 不改插件内核、IPC、授权语义、存储 schema。
- 不引入新依赖。
- CSS 只用既有 token（`var(--…)`），不写字面色值（`check:css-globals` 强制）。
- 用户可见文案走 i18n（`zh-CN` + `en-US` 双侧），不硬编码。
- 插件树保留：拖拽重排、分类右键菜单、悬停「添加插件 / 分类操作」、任意层嵌套。
- 分支：`slot-1`，提交格式 `type(scope): summary`。

## Review Focus

1. **扁平列表分页窗口化**：书签列表 800 条时切换模式不得阻塞主线程；抽出的 `FlatEntryList` 必须保留 80 行/页 + 滚动追加。
2. **树行虚拟化**：插件目录上千个插件时 `FileTree` 的虚拟化与树干线高度计算不得塌陷；`trunkHeightMap` 依赖 `kind==='directory'` 判定。
3. **吸顶段头不透明**：`SectionTreeShell` 的段头吸顶时，半透明背景会让滚过的行透出（历史 bug）。
4. **拖拽落点判定**：插件树改用 `TreeNodeRow` 后，`data-plugin-dnd` 属性必须仍落在 DOM 行元素上，否则 `usePluginTreeDnd` 的 `closest('[data-plugin-dnd]')` 失效、拖拽静默不生效。
5. **沙箱 iframe 生命周期**：主区重排后 `PluginSandbox` 仍必须只在「插件 tab 激活 + 选中 enabled/stopped + 有 panelEntry + 有 panel.ui 授权」时挂载，切走即卸载。

---

## File Structure

**新增**

| 文件 | 职责 |
| --- | --- |
| `features/tree/SectionTreeShell.tsx` | 多段容器：段列表 + 吸顶段头 + 空态 + 点击外部清选中 + DnD 处理器插槽 |
| `features/tree/FlatEntryList.tsx` | 扁平列表：分页窗口化（80/页）+ 行图标/标签/尾随槽 + 右键 |
| `features/plugins/pluginTreeModel.ts` | 分类+插件 → `PluginTreeNode`（实现 `FileTreeRenderableNode`）的纯函数 |

**改造**

| 文件 | 改动 |
| --- | --- |
| `features/multi-workspace/MultiWorkspaceTreeShell.tsx` | 内部改为 `SectionTreeShell` 的薄包装（props 不变） |
| `features/browser-tree/BrowserTreeEntryFlatList.tsx` | 内部改为 `FlatEntryList` 的薄包装（props 不变） |
| `features/plugins/PluginCategoryTree.tsx` | 删除；改由 `PluginTree.tsx` 承担 |
| `features/plugins/PluginFlatList.tsx` | 删除；改由 `PluginList.tsx` 承担 |
| `features/plugins/PluginsPanel.tsx` | 主内容区重排（按原型定稿）；接线新组件 |
| `styles/regions/rightpanel/files-panel-core.css` | 删除 `.adl-plugin-tree__*` / `.adl-plugin-list__*`；新增主内容区样式 |

**删除**

`PluginCategoryTree.tsx` / `PluginFlatList.tsx` / `.adl-plugin-tree__*` / `.adl-plugin-list__*` 样式块。

---

## Task 0: 三套主内容区原型（先做，用户挑）

**Files:**
- Create: `adlo/frontend/prototype/plugin-detail/{index.html,variant-a.css,variant-b.css,variant-c.css}`

**Interfaces:**
- Produces: 用户选定的变体编号（A / B / C）与"要保留哪几处"的清单，供 Task 5 落地。

- [ ] **Step 1: 建原型目录与三套结构**

单个 `index.html`，`?variant=a|b|c` 切换，底部固定切换条（←/标签/→），复用 `../../src/styles/index.css` 的 token 与 `.adl-btn` / `.adl-settings-toggle` / `.adl-settings-card`。

- [ ] **Step 2: 用户挑选并记录结论**

在进度文件「事项 2 · 决策」写入选定变体与理由。

- [ ] **Step 3: 提交**

```bash
git add adlo/frontend/prototype/plugin-detail
git commit -m "docs(frontend): add plugin detail prototype variants"
```

---

## Task 1: `SectionTreeShell`（多段容器）

**Files:**
- Create: `adlo/frontend/src/app/features/tree/SectionTreeShell.tsx`
- Create: `adlo/frontend/src/app/features/tree/__tests__/SectionTreeShell.test.tsx`
- Modify: `adlo/frontend/src/app/features/multi-workspace/MultiWorkspaceTreeShell.tsx`

**Interfaces:**
- Consumes: `WorkspaceTreeDndHandlers`（可选）
- Produces:
  ```ts
  export interface SectionTreeShellProps<TSection extends { id: string }> {
    sections: readonly TSection[];
    expandedState: Record<string, boolean>;
    emptyText: React.ReactNode;
    onClearSelection: () => void;
    renderSection: (section: TSection, isExpanded: boolean) => React.ReactNode;
    stickyHeaders?: boolean;
    dndHandlers?: WorkspaceTreeDndHandlers;
    className?: string;
    ariaLabel?: string;
  }
  export function SectionTreeShell<TSection extends { id: string }>(
    props: SectionTreeShellProps<TSection>,
  ): React.ReactElement;
  ```

- [ ] **Step 1: 写失败测试**

```tsx
// SectionTreeShell.test.tsx
it('renders every section and forwards the expand flag', () => {
  render(<SectionTreeShell sections={[{ id: 'a' }, { id: 'b' }]} expandedState={{ a: true }}
    emptyText="空" onClearSelection={() => {}}
    renderSection={(section, isExpanded) => <div data-testid={section.id}>{String(isExpanded)}</div>} />);
  expect(screen.getByTestId('a')).toHaveTextContent('true');
  expect(screen.getByTestId('b')).toHaveTextContent('false');
});

it('shows emptyText when there are no sections', () => {
  render(<SectionTreeShell sections={[]} expandedState={{}} emptyText="空" onClearSelection={() => {}} renderSection={() => null} />);
  expect(screen.getByText('空')).toBeInTheDocument();
});
```

- [ ] **Step 2: 跑测试确认失败**

Run: `pnpm --dir frontend run vitest run src/app/features/tree/__tests__/SectionTreeShell.test.tsx`
Expected: FAIL — `Cannot find module '../SectionTreeShell'`.

- [ ] **Step 3: 实现**

把 `MultiWorkspaceTreeShell.tsx` 现有实现泛化：`visibleWorkspaces` → `sections`（`{ id }`），`expandedState[ws.id]` → `expandedState[section.id]`，`renderContent(ws, expanded)` → `renderSection(section, expanded)`。容器类名拼接保留 `adl-multitree` / `adl-multitree--sticky-headers` / `adl-multitree--dnd`；点击外部清选中的 mousedown 监听原样搬过来。

- [ ] **Step 4: 跑测试确认通过**

Run: `pnpm --dir frontend run vitest run src/app/features/tree/__tests__/SectionTreeShell.test.tsx`
Expected: PASS

- [ ] **Step 5: `MultiWorkspaceTreeShell` 退化为薄包装**

```tsx
export const MultiWorkspaceTreeShell = React.memo(function MultiWorkspaceTreeShell(
  props: MultiWorkspaceTreeShellProps,
) {
  return (
    <SectionTreeShell
      sections={props.visibleWorkspaces}
      expandedState={props.expandedState}
      emptyText={props.emptyText}
      onClearSelection={props.onClearSelection}
      renderSection={(ws, expanded) => props.renderContent(ws, expanded)}
      stickyHeaders={props.stickyHeaders}
      dndHandlers={props.dndHandlers}
    />
  );
});
```

- [ ] **Step 6: 跑既有面板用例确认零回归**

Run: `pnpm --dir frontend run vitest run src/app/regions/right-panel src/app/features/workspace-file-tree`
Expected: 全 PASS（外观由 CSS 决定，DOM 结构不变）。

- [ ] **Step 7: 提交**

```bash
git add adlo/frontend/src/app/features/tree adlo/frontend/src/app/features/multi-workspace
git commit -m "refactor(frontend): extract SectionTreeShell from MultiWorkspaceTreeShell"
```

---

## Task 2: `FlatEntryList`（扁平列表）

**Files:**
- Create: `adlo/frontend/src/app/features/tree/FlatEntryList.tsx`
- Create: `adlo/frontend/src/app/features/tree/__tests__/FlatEntryList.test.tsx`
- Modify: `adlo/frontend/src/app/features/browser-tree/BrowserTreeEntryFlatList.tsx`

**Interfaces:**
- Consumes: `CustomScrollArea` 的静默滚动容器（不需要）
- Produces:
  ```ts
  export interface FlatEntry<TSource> {
    key: string;
    icon: React.ReactNode;
    label: string;
    /** 行末常驻、悬停时让位给 actions 的角标（如状态点）。 */
    trailing?: React.ReactNode;
    /** 悬停/聚焦时显示的动作按钮。 */
    actions?: React.ReactNode;
    /** 行内附加内容（如分类路径副标题）。 */
    subtitle?: React.ReactNode;
    /** 参与分页窗口化的稳定标识（用于滚动续渲染）。 */
    source: TSource;
  }
  export interface FlatEntryListProps<TSource> {
    entries: readonly FlatEntry<TSource>[];
    selectedKey: string | null;
    onActivate: (entry: FlatEntry<TSource>) => void;
    onContextMenu: (entry: FlatEntry<TSource>, position: { x: number; y: number }) => void;
    ariaLabel: string;
    listClassName?: string;
    rowClassName?: string;
    emptyText?: string;
  }
  export const FLAT_LIST_PAGE_SIZE = 80;
  export function FlatEntryList<TSource>(props: FlatEntryListProps<TSource>): React.ReactElement;
  ```

- [ ] **Step 1: 写失败测试**

```tsx
it('renders only the first page and appends on scroll near the end', () => {
  const entries = Array.from({ length: 200 }, (_, i) => ({ key: `k${i}`, icon: null, label: `行 ${i}`, source: i }));
  render(<FlatEntryList entries={entries} selectedKey={null} onActivate={() => {}} onContextMenu={() => {}} ariaLabel="列表" />);
  expect(screen.getAllByRole('button').filter((b) => b.className.includes('adl-filetree__label'))).toHaveLength(FLAT_LIST_PAGE_SIZE);
});

it('marks the selected row', () => {
  // entries 1 条，selectedKey = 'k0' → 行容器带 is-selected
});
```

- [ ] **Step 2: 跑测试确认失败**

Run: `pnpm --dir frontend run vitest run src/app/features/tree/__tests__/FlatEntryList.test.tsx`
Expected: FAIL — 模块不存在。

- [ ] **Step 3: 实现**

把 `BrowserTreeEntryFlatList.tsx` 的 DOM（`<ul class="adl-filetree">` + `li.adl-filetree__item` + `div.adl-filetree__row` + `span.adl-filetree__indent--flat` + 图标 + `button.adl-filetree__label`）与分页逻辑（`visibleCount` 状态 + `FLAT_LIST_PAGE_SIZE` + `IntersectionObserver` 哨兵）整体搬入，把 `BrowserTreeNode` 换成泛型 `FlatEntry<TSource>`。`icon` 直接渲染（书签传 `<BrowserFavicon …/>`，插件传 `<PluginLogo …/>`）。

- [ ] **Step 4: 跑测试确认通过**

Run: `pnpm --dir frontend run vitest run src/app/features/tree/__tests__/FlatEntryList.test.tsx`
Expected: PASS

- [ ] **Step 5: `BrowserTreeEntryFlatList` 退化为薄包装**

```tsx
export const BrowserTreeEntryFlatList = React.memo(function BrowserTreeEntryFlatList(props) {
  const entries = props.flatItems.map((item) =>
    item.type === 'separator'
      ? { key: `sep:${item.label}`, icon: null, label: item.label, source: item, isSeparator: true }
      : { key: item.node.path, icon: <BrowserFavicon {...faviconPropsForNode(item.node)} />,
          label: item.node.name, actions: <RowActions node={item.node} …/>, source: item },
  );
  return <FlatEntryList entries={entries} … />;
});
```

- [ ] **Step 6: 跑书签列表既有用例**

Run: `pnpm --dir frontend run vitest run src/app/features/browser-tree`
Expected: 全 PASS。

- [ ] **Step 7: 提交**

```bash
git add adlo/frontend/src/app/features/tree adlo/frontend/src/app/features/browser-tree
git commit -m "refactor(frontend): extract FlatEntryList from BrowserTreeEntryFlatList"
```

---

## Task 3: 插件树模型（分类+插件 → FileTree 节点）

**Files:**
- Create: `adlo/frontend/src/app/features/plugins/pluginTreeModel.ts`
- Create: `adlo/frontend/src/app/features/plugins/pluginTreeModel.test.ts`

**Interfaces:**
- Consumes: `PluginCategory[]`、`PluginSummary[]`、`pluginCategoryByPlugin`、`pluginCategoryOrder`、`DEFAULT_PLUGIN_CATEGORY`
- Produces:
  ```ts
  export interface PluginTreeNode extends FileTreeRenderableNode {
    kind: 'directory' | 'file';
    children: PluginTreeNode[];
    nodeType: 'category' | 'plugin';
    pluginId?: string;
    categoryId?: string;
    depthHint?: number;
  }
  export function buildPluginTree(input: {
    categories: PluginCategory[];
    plugins: PluginSummary[];
    categoryByPlugin: Record<string, string>;
    categoryOrder: Record<string, string[]>;
    defaultCategoryName: string;
    selectedCategoryId: string | null;
  }): PluginTreeNode[];
  ```

- [ ] **Step 1: 写失败测试**

```ts
it('puts the default category first and keeps nesting', () => {
  const tree = buildPluginTree({ categories: [{ id: 'c1', name: '本地 API', parent: null }],
    plugins: [p({ id: 'p1' }), p({ id: 'p2' })],
    categoryByPlugin: { p2: 'c1' }, categoryOrder: {}, defaultCategoryName: '默认分类',
    selectedCategoryId: null });
  expect(tree.map((n) => n.name)).toEqual(['默认分类', '本地 API']);
  expect(tree[0].children.map((n) => n.path)).toEqual(['plugin:p1']);
});

it('keeps an empty selected category visible', () => {
  // categories: [{id:'c2',name:'空',parent:null}], selectedCategoryId:'c2' → tree 含 c2
});

it('hoists orphans whose parent no longer exists', () => {
  // categories: [{id:'c3',name:'孤儿',parent:'gone'}] → 出现在顶层
});

it('never recurses infinitely on a self-parented category', () => {
  // categories: [{id:'x',name:'自环',parent:'x'}] → 不出现 / 不挂死
});
```

- [ ] **Step 2: 跑测试确认失败**

Run: `pnpm --dir frontend run vitest run src/app/features/plugins/pluginTreeModel.test.ts`
Expected: FAIL — 模块不存在。

- [ ] **Step 3: 实现**

搬 `PluginCategoryTree.tsx:54-118` 的 `buildGroups` / `pluginsOf` / `categoryOf` 逻辑，输出 `PluginTreeNode[]`；`path` 用稳定前缀：分类 `category:<id>`、插件 `plugin:<id>`。保留既有防御语义（缺省归属回落默认分类、自环跳过、父不存在提升为顶层、空分类仅选中时可见）。

- [ ] **Step 4: 跑测试确认通过**

Run: `pnpm --dir frontend run vitest run src/app/features/plugins/pluginTreeModel.test.ts`
Expected: PASS

- [ ] **Step 5: 提交**

```bash
git add adlo/frontend/src/app/features/plugins/pluginTreeModel.ts adlo/frontend/src/app/features/plugins/pluginTreeModel.test.ts
git commit -m "feat(frontend): add plugin tree model adapter"
```

---

## Task 4: 插件目录模式改用 `FileTree`（含拖拽/右键/悬停）

**Files:**
- Create: `adlo/frontend/src/app/features/plugins/PluginTree.tsx`
- Delete: `adlo/frontend/src/app/features/plugins/PluginCategoryTree.tsx` 及其测试改写
- Modify: `adlo/frontend/src/app/features/plugins/usePluginTreeDnd.ts`（若需改数据属性名）

**Interfaces:**
- Consumes: `buildPluginTree`、`FileTree`、`TreeNodeRow`
- Produces: `PluginTreeProps`（与现 `PluginCategoryTreeProps` 同名同义，便于 PluginsPanel 直接替换）

- [ ] **Step 1: 先改测试为断言新 DOM**

`PluginCategoryTree.test.tsx` → `PluginTree.test.tsx`，断言改为：分类行为 `role="treeitem"` 的 `FileTree` 节点、插件行仍是 `role="treeitem"` 且 `data-plugin-dnd="plugin:<id>"`、点击插件触发 `onSelectPlugin`。

- [ ] **Step 2: 跑测试确认失败**

Run: `pnpm --dir frontend run vitest run src/app/features/plugins/PluginTree.test.tsx`
Expected: FAIL。

- [ ] **Step 3: 实现 `PluginTree.tsx`**

`CustomScrollArea` + `FileTree<PluginTreeNode>`；`renderIconBefore` = `<PluginLogo plugin={plugin} />`；`renderCount` = 分类的插件总数；`renderMeta` = 状态点（`.is-ok/.is-warn/.is-off` 复用现有类）；`getContextMenuItems` 分类 → 分类菜单、插件 → 生命周期菜单；`getNodeClassName` 输出 `data-plugin-dnd` 所需的类或通过 `TreeNodeRow` 新增的 `dataAttributes` prop 透传。

> 若 `TreeNodeRow` 无法透传 `data-plugin-dnd`，新增可选 prop：
> ```ts
> dataAttributes?: Record<`data-${string}`, string>;
> ```

- [ ] **Step 4: 跑测试确认通过**

Run: `pnpm --dir frontend run vitest run src/app/features/plugins/PluginTree.test.tsx src/app/features/plugins/__tests__/usePluginTreeDnd.test.tsx`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add adlo/frontend/src/app/features/plugins
git commit -m "refactor(frontend): render plugin directory with the shared FileTree"
```

---

## Task 5: 插件列表模式改用 `FlatEntryList`

**Files:**
- Create: `adlo/frontend/src/app/features/plugins/PluginList.tsx`
- Delete: `adlo/frontend/src/app/features/plugins/PluginFlatList.tsx`
- Modify: `PluginSearchMode.tsx`（结果行改用 `PluginList`）

**Interfaces:**
- Consumes: `FlatEntryList`
- Produces: `PluginListProps`（与 `PluginFlatListProps` 同名同义）

- [ ] **Step 1: 改测试**

`PluginFlatList.test.tsx` → `PluginList.test.tsx`：断言行内由 logo + 名称 + 分类路径组成、行末状态点、悬停更多。

- [ ] **Step 2: 跑测试确认失败**

Run: `pnpm --dir frontend run vitest run src/app/features/plugins/PluginList.test.tsx`
Expected: FAIL。

- [ ] **Step 3: 实现**

`entries` = 每个插件 → `{ key: plugin.id, icon: <PluginLogo … />, label: plugin.name, subtitle: categoryPath(...), trailing: <状态点/>, actions: <更多按钮/> }`。

- [ ] **Step 4: 跑测试确认通过**

Run: `pnpm --dir frontend run vitest run src/app/features/plugins/PluginList.test.tsx src/app/features/plugins/PluginSearchMode.test.tsx`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add adlo/frontend/src/app/features/plugins
git commit -m "refactor(frontend): render plugin list with the shared FlatEntryList"
```

---

## Task 6: 主内容区按原型定稿重排

**Files:**
- Modify: `adlo/frontend/src/app/features/plugins/PluginsPanel.tsx`
- Modify: `adlo/frontend/src/styles/regions/rightpanel/files-panel-core.css`

**Interfaces:**
- Consumes: Task 0 选定变体
- Produces: 无（终态）

- [ ] **Step 1: 写 DOM 契约测试**

```tsx
it('mounts the plugin panel before the host detail and keeps one scroll container', () => {
  renderPanel('list');
  const primary = document.querySelector('.adl-tool-primary--scrollable')!;
  const kids = Array.from(primary.children).map((el) => el.className);
  expect(kids.findIndex((c) => c.includes('adl-plugin-sandbox'))).toBeLessThan(
    kids.findIndex((c) => c.includes('adl-plugin-detail')),
  );
  expect(getComputedStyle(primary).overflowY).toBe('auto');
});
```

- [ ] **Step 2: 跑测试确认失败**

Run: `pnpm --dir frontend run vitest run src/app/features/plugins/PluginsPanel.test.tsx`
Expected: FAIL（顺序或滚动属性不符）。

- [ ] **Step 3: 重排 JSX + 抽内联样式**

把 `PluginsPanel.tsx:1013-1177` 的内联样式全部移入 CSS 类；按选定变体组织主区；状态只在**一处**表达（状态徽标或动作条其一）。删除 `.adl-plugin-tree__*` / `.adl-plugin-list__*` 样式块。

- [ ] **Step 4: 跑测试确认通过**

Run: `pnpm --dir frontend run vitest run src/app/features/plugins`
Expected: PASS。

- [ ] **Step 5: 计算样式取证（亮/暗两套）**

Run: `pnpm --dir adlo run dev:preview -- --log-level trace`
用 `ui-probe.mjs` 读 `.adl-tool-primary--scrollable` 与 `.adl-plugin-detail` 的 `overflow-y` / `background-color` / `color`，把结果写入进度文件。

- [ ] **Step 6: 提交**

```bash
git add adlo/frontend/src/app/features/plugins adlo/frontend/src/styles
git commit -m "refactor(frontend): restructure plugin panel primary area"
```

---

## Task 7: 收尾门禁

- [ ] **Step 1:** `pnpm --dir frontend run check:review`
- [ ] **Step 2:** `pnpm run check:rust:changed`（若触及 Rust，本次未触及则跳过并记录）
- [ ] **Step 3:** `pnpm --dir frontend run check:changed`
- [ ] **Step 4:** 提交（若有门禁修复）
