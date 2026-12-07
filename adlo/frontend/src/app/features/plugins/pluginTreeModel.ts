import type { FileTreeRenderableNode } from '@features/file-tree';
import type { PluginSummary } from '@shared/ipc/plugin';
import { DEFAULT_PLUGIN_CATEGORY, type PluginCategory } from '@stores/slices/pluginCategorySlice';
import {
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
  /** 分类节点：该分类下的直接插件数（与吸顶头右侧计数一致）。 */
  pluginCount?: number;
  /** 插件节点：用于行内状态点与徽标。 */
  status?: PluginSummary['status'];
  version?: string;
}

export interface BuildPluginTreeInput {
  /** 用户分类（不含默认分类）。 */
  categories: PluginCategory[];
  plugins: PluginSummary[];
  categoryByPlugin: Record<string, string>;
  categoryOrder: Record<string, string[]>;
  defaultCategoryName: string;
}

/** 分类节点路径前缀，保证与插件节点（`plugin:`）不冲突。 */
export const CATEGORY_NODE_PREFIX = 'category:';
/** 插件节点路径前缀。 */
export const PLUGIN_NODE_PREFIX = 'plugin:';

/**
 * 分类 + 插件 → `FileTree` 可渲染的节点树。
 *
 * 语义与改造前的 `PluginCategoryTree` 完全一致（逐条沿用，避免行为漂移）：
 * - 默认分类固定存在且排在最前，承接未归属与归属悬空的插件；
 * - 用户分类始终渲染——**空分类也保留**（用户刚建的空目录必须一直看得见，
 *   否则「建了又消失」；曾按「无插件且无子分类就丢弃」隐藏，见下方 keep 规则）；
 * - 分类内插件按 `categoryOrder` 排序，未列入的按登记表顺序追加在后；
 * - 自环 / 重复访问的分类跳过（防无限递归）；父分类不存在的孤立分类提升为顶层。
 */
export function buildPluginTree(input: BuildPluginTreeInput): PluginTreeNode[] {
  const allCategories: PluginCategory[] = [
    { id: DEFAULT_PLUGIN_CATEGORY, name: input.defaultCategoryName, parent: null },
    ...input.categories,
  ];
  const knownCategoryIds = new Set(allCategories.map((category) => category.id));

  const categoryOf = (pluginId: string) => {
    const assigned = input.categoryByPlugin[pluginId] ?? DEFAULT_PLUGIN_CATEGORY;
    return knownCategoryIds.has(assigned) ? assigned : DEFAULT_PLUGIN_CATEGORY;
  };

  /**
   * 同级顺序的解析复用 store 那份模型（单一真源）：没存过顺序时是「子目录在前、
   * 插件在后」，拖拽写过之后以顺序表为准。这样渲染与拖拽判定不会各算一套。
   */
  const orderState: PluginCategoryMoveState = {
    pluginCategories: input.categories,
    pluginCategoryByPlugin: input.categoryByPlugin,
    pluginCategoryOrder: input.categoryOrder,
    pluginIds: input.plugins.map((plugin) => plugin.id),
  };

  const pluginsOf = (categoryId: string): PluginSummary[] => {
    const members = input.plugins.filter((plugin) => categoryOf(plugin.id) === categoryId);
    if (members.length === 0) {
      return members;
    }
    // 以同级序列里的次序为准；未出现在序列里的插件按登记表顺序追加在后。
    const sequence = siblingKeysFor(orderState, categoryId).filter((key) =>
      key.startsWith('plugin:'),
    );
    const rank = new Map(sequence.map((key, index) => [key, index]));
    return [...members].sort((a, b) => {
      const ai = rank.get(pluginNodeKey(a.id)) ?? Number.MAX_SAFE_INTEGER;
      const bi = rank.get(pluginNodeKey(b.id)) ?? Number.MAX_SAFE_INTEGER;
      return ai - bi;
    });
  };

  const buildGroup = (
    category: PluginCategory,
    depth: number,
    visited: ReadonlySet<string>,
  ): PluginTreeNode | null => {
    const nextVisited = new Set(visited);
    nextVisited.add(category.id);
    const childCategories = allCategories.filter((candidate) => candidate.parent === category.id);
    const plugins = pluginsOf(category.id);
    const childGroups = childCategories
      .filter((candidate) => !nextVisited.has(candidate.id))
      .map((candidate) => buildGroup(candidate, depth + 1, nextVisited))
      .filter((candidate): candidate is PluginTreeNode => candidate !== null);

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
    for (const key of siblingKeysFor(orderState, category.id)) {
      const node = categoryNodeOf.get(key) ?? pluginNodeOf.get(key);
      if (node) {
        children.push(node);
      }
    }

    const node: PluginTreeNode = {
      path: `${CATEGORY_NODE_PREFIX}${category.id}`,
      name: category.name,
      kind: 'directory',
      nodeType: 'category',
      categoryId: category.id,
      pluginCount: plugins.length,
      children,
    };
    // 空分类也占位：用户新建的分类必须一直可见。此前「无插件且无子分类就整枝丢弃」
    // 会让刚建好的空目录在选中别的分类后消失（用户反馈）。分类是用户自建的组织结构，
    // 是否为空由用户决定，宿主不代为隐藏。
    return node;
  };

  const topCategories = allCategories.filter((category) => {
    if (category.parent === null) {
      return true;
    }
    // 父分类不存在 → 提升为顶层，避免插件凭空消失。
    return !allCategories.some((candidate) => candidate.id === category.parent);
  });

  return topCategories
    .map((category) => buildGroup(category, 0, new Set()))
    .filter((node): node is PluginTreeNode => node !== null);
}

/** 收集树中全部目录节点路径（供「全部展开 / 折叠」）。 */
export function collectCategoryPaths(nodes: PluginTreeNode[]): string[] {
  const paths: string[] = [];
  const visit = (items: PluginTreeNode[]) => {
    items.forEach((item) => {
      if (item.kind === 'directory') {
        paths.push(item.path);
        visit(item.children);
      }
    });
  };
  visit(nodes);
  return paths;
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
 * 语义与 `buildPluginTree` 完全一致（同一套归属 / 自环 / 孤儿 / 空分类规则）。
 */
export function buildPluginSections(input: BuildPluginTreeInput): PluginSection[] {
  return buildPluginTree(input).map((node) => ({
    id: node.categoryId ?? node.path,
    name: node.name,
    nodes: node.children,
    pluginCount: node.pluginCount ?? 0,
  }));
}
