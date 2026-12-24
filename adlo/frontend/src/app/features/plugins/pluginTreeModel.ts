import type { FileTreeRenderableNode } from '@features/file-tree';
import type { BuiltinPluginEntry, PluginSummary } from '@shared/ipc/plugin';
import {
  DEFAULT_PLUGIN_CATEGORY,
  type PluginCategory,
  type PluginStatusFilter,
} from '@stores/slices/pluginCategorySlice';
import {
  CATEGORY_NODE_KEY_PREFIX,
  PLUGIN_NODE_KEY_PREFIX,
  categoryNodeKey,
  pluginNodeKey,
  siblingKeysFor,
  type PluginCategoryMoveState,
} from '@stores/slices/pluginCategoryOrder';

/**
 * 插件目录树的节点：分类是目录、插件是文件。
 *
 * 这样它就能直接喂给 `FileTree`（文件面板同一套层级行），插件面板因此
 * 与「文件面板 → 文件树」共用同一份实现与观感，而不是自建一套行组件。
 */
export interface PluginTreeNode extends FileTreeRenderableNode {
  kind: 'directory' | 'file';
  children: PluginTreeNode[];
  nodeType: 'category' | 'plugin';
  /** 分类节点：分类 id。 */
  categoryId?: string;
  /** 插件节点：插件 id。 */
  pluginId?: string;
  /** 分类节点：该分类下的直接插件数（与段头右侧计数一致）。 */
  pluginCount?: number;
  /** 插件节点：用于行内状态点与徽标。 */
  status?: PluginSummary['status'];
  version?: string;
  /** 已卸载的内置插件（墓碑）：状态点灰、不可拖拽、主区只显示「恢复」。 */
  removed?: boolean;
}

/** 已卸载内置插件（墓碑）：不在登记表里，但固定挂在默认分类下。 */
export interface RemovedBuiltinEntry {
  id: string;
  name: string;
  version: string;
}

interface PluginNavigationInput {
  /** 用户分类（不含默认分类）。 */
  categories: PluginCategory[];
  plugins: PluginSummary[];
  categoryByPlugin: Record<string, string>;
  categoryOrder?: Record<string, string[]>;
  defaultCategoryName: string;
  /**
   * 被卸载的内置插件（墓碑）——它们不在 `plugins` 里，但仍要出现在树中：
   * 固定在默认分类下，状态点显示为「已卸载」。
   *
   * 用户 2026-12-08 明确要求：内置插件被卸载后不要从左侧边栏消失，且回到默认分类。
   */
  removedBuiltins?: RemovedBuiltinEntry[];
}

/** 分类节点路径前缀，保证与插件节点（`plugin:`）不冲突。 */
export const CATEGORY_NODE_PREFIX = CATEGORY_NODE_KEY_PREFIX;
/** 插件节点路径前缀。 */
export const PLUGIN_NODE_PREFIX = PLUGIN_NODE_KEY_PREFIX;

interface PluginNavigationContext {
  allCategories: PluginCategory[];
  knownCategoryIds: ReadonlySet<string>;
  categoryOf: (pluginId: string) => string;
  siblingKeys: (categoryId: string) => string[];
  pluginsInCategory: (categoryId: string) => PluginSummary[];
}

function resolveCategoryId(
  assigned: string | undefined,
  knownCategoryIds: ReadonlySet<string>,
): string {
  const candidate = assigned ?? DEFAULT_PLUGIN_CATEGORY;
  return knownCategoryIds.has(candidate) ? candidate : DEFAULT_PLUGIN_CATEGORY;
}

/**
 * 分类归属、同级顺序与直接插件的单一规则源。
 *
 * 树、列表都从同一份上下文派生：归属悬空回默认分类；同级顺序复用 store 的
 * `siblingKeysFor`（拖拽写入的混合顺序表），未列入的同级项按默认顺序插入同类区域
 * （插件按登记表顺序定位；已拖拽混合顺序保持不变）。
 */
function createNavigationContext(input: PluginNavigationInput): PluginNavigationContext {
  const allCategories: PluginCategory[] = [
    { id: DEFAULT_PLUGIN_CATEGORY, name: input.defaultCategoryName, parent: null },
    ...input.categories,
  ];
  const knownCategoryIds = new Set(allCategories.map((category) => category.id));
  const orderState: PluginCategoryMoveState = {
    pluginCategories: input.categories,
    pluginCategoryByPlugin: input.categoryByPlugin,
    pluginCategoryOrder: input.categoryOrder ?? {},
    pluginIds: input.plugins.map((plugin) => plugin.id),
  };
  const categoryOf = (pluginId: string) =>
    resolveCategoryId(input.categoryByPlugin[pluginId], knownCategoryIds);
  const pluginsInCategory = (categoryId: string): PluginSummary[] => {
    const members = input.plugins.filter((plugin) => categoryOf(plugin.id) === categoryId);
    if (members.length === 0) {
      return members;
    }
    const rank = new Map(
      siblingKeysFor(orderState, categoryId)
        .filter((key) => key.startsWith(PLUGIN_NODE_KEY_PREFIX))
        .map((key, index) => [key, index] as const),
    );
    return [...members].sort(
      (left, right) =>
        (rank.get(pluginNodeKey(left.id)) ?? Number.MAX_SAFE_INTEGER) -
        (rank.get(pluginNodeKey(right.id)) ?? Number.MAX_SAFE_INTEGER),
    );
  };
  return {
    allCategories,
    knownCategoryIds,
    categoryOf,
    siblingKeys: (categoryId) => siblingKeysFor(orderState, categoryId),
    pluginsInCategory,
  };
}

function categoryNameChain(
  byId: ReadonlyMap<string, PluginCategory>,
  categoryId: string | null,
  guard: ReadonlySet<string> = new Set(),
): string[] {
  if (categoryId === null) {
    return [];
  }
  const category = byId.get(categoryId);
  if (!category || guard.has(categoryId)) {
    return [];
  }
  const nextGuard = new Set(guard);
  nextGuard.add(categoryId);
  return [...categoryNameChain(byId, category.parent ?? null, nextGuard), category.name];
}

function categoryPathOf(
  categories: readonly PluginCategory[],
  categoryId: string,
  defaultName: string,
): string {
  if (categoryId === DEFAULT_PLUGIN_CATEGORY) {
    return defaultName;
  }
  const byId = new Map(categories.map((category) => [category.id, category]));
  if (!byId.has(categoryId)) {
    return defaultName;
  }
  return categoryNameChain(byId, categoryId).join(' / ') || defaultName;
}

/** 插件所属分类路径：`A / B`；未归属或归属悬空时回落默认分类名。 */
export function pluginCategoryPath(
  categories: readonly PluginCategory[],
  categoryByPlugin: Record<string, string>,
  pluginId: string,
  defaultName: string,
): string {
  const knownCategoryIds = new Set(categories.map((category) => category.id));
  knownCategoryIds.add(DEFAULT_PLUGIN_CATEGORY);
  const start = resolveCategoryId(categoryByPlugin[pluginId], knownCategoryIds);
  return categoryPathOf(categories, start, defaultName);
}

/**
 * 分类 + 插件 → `FileTree` 可渲染的节点树。
 *
 * 语义基线如下，其中标注为本轮差异的两处相对改造前的 `PluginCategoryTree` 有意改动：
 * - 默认分类固定存在且排在最前，承接未归属与归属悬空的插件；
 * - 用户分类也渲染——**空分类也保留**（用户新建的空目录在其它分类被选中时仍可见，
 *   否则「建了又消失」；改前按「无插件且无子分类就丢弃」隐藏）← 差异之一；
 * - 分类内插件按 `siblingKeysFor` 的混合顺序渲染，未列入的按登记表默认顺序插入插件区（已拖拽混合顺序保持不变）← 差异之二；
 * - 自环 / 重复访问的分类跳过（防无限递归）；父分类不存在的孤立分类提升为顶层。
 */
export function buildPluginTree(input: PluginNavigationInput): PluginTreeNode[] {
  const navigation = createNavigationContext(input);
  const removedBuiltins = input.removedBuiltins ?? [];

  /**
   * 已卸载的内置插件：只在「默认分类」下出现，状态点用中性灰。
   *
   * 它们不在 `plugins` 里（登记表已删行），因此单独构造节点；`removed` 让界面把它
   * 与普通插件区分开（不可拖拽、主区显示「恢复」而不是插件详情）。
   */
  const removedNodesOf = (categoryId: string): PluginTreeNode[] =>
    categoryId === DEFAULT_PLUGIN_CATEGORY
      ? removedBuiltins.map((entry) => ({
          path: `${PLUGIN_NODE_PREFIX}${entry.id}`,
          name: entry.name,
          kind: 'file' as const,
          nodeType: 'plugin' as const,
          pluginId: entry.id,
          version: entry.version,
          removed: true,
          children: [] as PluginTreeNode[],
        }))
      : [];

  const buildGroup = (category: PluginCategory, visited: ReadonlySet<string>): PluginTreeNode => {
    const nextVisited = new Set(visited);
    nextVisited.add(category.id);
    const childCategories = navigation.allCategories.filter(
      (candidate) => candidate.parent === category.id,
    );
    const plugins = navigation.pluginsInCategory(category.id);
    const childGroups = childCategories
      .filter((candidate) => !nextVisited.has(candidate.id))
      .map((candidate) => buildGroup(candidate, nextVisited));

    const categoryNodeOf = new Map(
      childGroups.map((node) => [categoryNodeKey(node.categoryId ?? ''), node]),
    );
    const pluginNodeOf = new Map(
      plugins.map((plugin) => [
        pluginNodeKey(plugin.id),
        {
          path: `${PLUGIN_NODE_PREFIX}${plugin.id}`,
          name: plugin.name,
          kind: 'file' as const,
          nodeType: 'plugin' as const,
          pluginId: plugin.id,
          status: plugin.status,
          version: plugin.version,
          children: [] as PluginTreeNode[],
        },
      ]),
    );

    // 按同级序列拼装：子目录与插件共用一条顺序，因此「插件在子目录之上」这种
    // 拖拽结果能被如实渲染。序列里出现但本轮没构建出的键直接跳过。
    const children: PluginTreeNode[] = [];
    for (const key of navigation.siblingKeys(category.id)) {
      const node = categoryNodeOf.get(key) ?? pluginNodeOf.get(key);
      if (node) {
        children.push(node);
      }
    }
    // 已卸载的内置插件固定追加在默认分类末尾：它们不在同级序列里（登记表已删行，
    // 序列中的键会失效被剔除），也不该参与拖拽排序。
    const removedNodes = removedNodesOf(category.id);
    children.push(...removedNodes);

    const node: PluginTreeNode = {
      path: `${CATEGORY_NODE_PREFIX}${category.id}`,
      name: category.name,
      kind: 'directory',
      nodeType: 'category',
      categoryId: category.id,
      pluginCount: plugins.length + removedNodes.length,
      children,
    };
    // 空分类也占位（见 pluginTreeModel.test.ts 的 "keeps a category that has neither plugins nor
    // children" 用例）：此前「无插件且无子分类就整枝丢弃」
    // 会让刚建好的空目录在选中别的分类后消失（用户反馈）。分类是用户自建的组织结构，
    // 是否为空由用户决定，宿主不代为隐藏。
    return node;
  };

  const topCategories = navigation.allCategories.filter((category) => {
    if (category.parent === null) {
      return true;
    }
    // 父分类不存在 → 提升为顶层，避免插件凭空消失。
    return !navigation.knownCategoryIds.has(category.parent);
  });

  return topCategories.map((category) => buildGroup(category, new Set()));
}

/** 顶层分类段：段头 = 顶层分类，段内 = 嵌套子分类 + 插件。 */
export interface PluginSection {
  /** 分类 id（段身份）。 */
  id: string;
  /** 分类名（段头标题）。 */
  name: string;
  /** 段内节点：直接插件行 + 嵌套子分类。 */
  nodes: PluginTreeNode[];
  /** 该分类下的直接插件数（段头右侧计数）。 */
  pluginCount: number;
}

/**
 * 分类 + 插件 → 段（顶层分类）+ 段内节点。
 *
 * 这是插件目录模式的主入口：顶层分类渲染成「段头」（与文件面板的工作区文件夹同构），
 * 段内才是 `FileTree` 的层级行，因此「顶层插件目录 ≡ 顶层工作区文件夹」。
 * 段来自 `buildPluginTree` 的直接映射，归属 / 自环 / 孤儿 / 空分类规则只在那一处定义。
 */
export function buildPluginSections(input: PluginNavigationInput): PluginSection[] {
  return buildPluginTree(input).map((node) => ({
    id: node.categoryId ?? node.path,
    name: node.name,
    nodes: node.children,
    pluginCount: node.pluginCount ?? 0,
  }));
}

/** 列表模式的一个分类组（组序为分类树深度优先，组内行序与目录模式同源）。 */
interface PluginListGroup {
  categoryId: string;
  /** 组的显示路径（默认分类名或 `父 / 子`）。 */
  path: string;
  /** 组内直接插件，已按同级混合序列排序。 */
  plugins: PluginSummary[];
  /** 已卸载内置插件（墓碑），只挂在默认分类。 */
  removedBuiltins: RemovedBuiltinEntry[];
}

interface BuildPluginListGroupsInput extends PluginNavigationInput {
  /**
   * 是否包含空分类组：列表模式默认跳过空组；目录模式保留空分类由
   * `buildPluginTree` / `buildPluginSections` 负责，两者共用同一套分类顺序。
   */
  includeEmptyGroups?: boolean;
}

function orderedCategoryIds(
  navigation: PluginNavigationContext,
  categories: readonly PluginCategory[],
): string[] {
  const ordered: string[] = [];
  const visited = new Set<string>();
  const visit = (categoryId: string) => {
    if (visited.has(categoryId)) {
      return;
    }
    visited.add(categoryId);
    ordered.push(categoryId);
    navigation
      .siblingKeys(categoryId)
      .filter((key) => key.startsWith(CATEGORY_NODE_KEY_PREFIX))
      .forEach((key) => visit(key.slice(CATEGORY_NODE_KEY_PREFIX.length)));
  };
  visit(DEFAULT_PLUGIN_CATEGORY);
  categories
    .filter(
      (category) => category.parent === null || !navigation.knownCategoryIds.has(category.parent),
    )
    .forEach((category) => visit(category.id));
  return ordered;
}

/**
 * 分类 + 插件 → 列表模式的分组行（扁平，组序为深度优先）。
 *
 * 与目录模式共用同一份归属回退、同级顺序与墓碑规则；只有空分类的呈现不同：
 * 列表默认跳过空组（`includeEmptyGroups` 显式打开时保留）。
 */
export function buildPluginListGroups(input: BuildPluginListGroupsInput): PluginListGroup[] {
  const navigation = createNavigationContext(input);
  const removedBuiltins = input.removedBuiltins ?? [];
  const includeEmptyGroups = input.includeEmptyGroups ?? false;
  return orderedCategoryIds(navigation, input.categories).flatMap((categoryId) => {
    const plugins = navigation.pluginsInCategory(categoryId);
    const tombstones: RemovedBuiltinEntry[] =
      categoryId === DEFAULT_PLUGIN_CATEGORY ? removedBuiltins : [];
    if (!includeEmptyGroups && plugins.length === 0 && tombstones.length === 0) {
      return [];
    }
    return [
      {
        categoryId,
        path: categoryPathOf(input.categories, categoryId, input.defaultCategoryName),
        plugins,
        removedBuiltins: tombstones,
      },
    ];
  });
}

type PluginStatusTone = 'is-ok' | 'is-warn' | 'is-off' | 'is-removed';

export interface PluginStatusLabels {
  statusEnabled: string;
  statusStopped: string;
  statusDisabled: string;
  statusRemoved: string;
}

interface PluginStatusPresentation {
  tone: PluginStatusTone;
  label: string;
}

/** 搜索模式的状态筛选计数：只统计 enabled / stopped / disabled 三档。 */
export function pluginStatusCounts(
  plugins: readonly PluginSummary[],
): Record<PluginStatusFilter, number> {
  const counts: Record<PluginStatusFilter, number> = {
    enabled: 0,
    stopped: 0,
    disabled: 0,
  };
  for (const plugin of plugins) {
    counts[plugin.status] += 1;
  }
  return counts;
}

/** 搜索模式结果：空查询返回空数组；非空按名称/标识（大小写不敏感）与状态筛选匹配。 */
export function filterPluginSearchResults(
  plugins: readonly PluginSummary[],
  query: string,
  statusFilter: ReadonlySet<PluginStatusFilter>,
): PluginSummary[] {
  const needle = query.trim().toLowerCase();
  if (!needle) {
    return [];
  }
  return plugins.filter(
    (plugin) =>
      (plugin.name.toLowerCase().includes(needle) || plugin.id.toLowerCase().includes(needle)) &&
      (statusFilter.size === 0 || statusFilter.has(plugin.status)),
  );
}

/** 目录 / 列表 / 搜索共用的状态点配色与文案映射；墓碑经 `pluginStatusPresentation('removed', …)` 显示为已卸载。 */
export function pluginStatusPresentation(
  status: PluginSummary['status'] | 'removed',
  labels: PluginStatusLabels,
): PluginStatusPresentation {
  if (status === 'removed') {
    return { tone: 'is-removed', label: labels.statusRemoved };
  }
  if (status === 'enabled') {
    return { tone: 'is-ok', label: labels.statusEnabled };
  }
  if (status === 'stopped') {
    return { tone: 'is-warn', label: labels.statusStopped };
  }
  return { tone: 'is-off', label: labels.statusDisabled };
}

interface RemovedBuiltinDisplay {
  id: string;
  name: string;
  version: string;
  removed: true;
  /** 最小 Logo 来源：墓碑没有图标，不伪造完整的 `PluginSummary`。 */
  logo: { id: string; icon: null };
}

/** 已卸载内置插件的展示摘要：树与列表共用，避免把墓碑强制转换成完整插件摘要。 */
export function removedBuiltinDisplay(entry: RemovedBuiltinEntry): RemovedBuiltinDisplay {
  return {
    id: entry.id,
    name: entry.name,
    version: entry.version,
    removed: true,
    logo: { id: entry.id, icon: null },
  };
}

/**
 * 从内置插件目录派生墓碑列表：只保留已卸载且仍不在登记表里的条目。
 *
 * 登记表优先：若内置目录与登记表刷新不同步（登记表仍有行），不生成重复墓碑，
 * 避免树 / 列表同 key 出现两行。
 */
export function restorableRemovedBuiltins(
  builtins: readonly BuiltinPluginEntry[],
  plugins: readonly Pick<PluginSummary, 'id'>[],
): RemovedBuiltinEntry[] {
  const registeredIds = new Set(plugins.map((plugin) => plugin.id));
  return builtins
    .filter((entry) => entry.dismissed && !entry.installed && !registeredIds.has(entry.id))
    .map((entry) => ({ id: entry.id, name: entry.name, version: entry.version }));
}
