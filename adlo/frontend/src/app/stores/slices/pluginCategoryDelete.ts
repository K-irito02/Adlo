import type { PluginCategory } from './pluginCategorySlice';
import { DEFAULT_PLUGIN_CATEGORY } from './pluginCategorySlice';
import { CATEGORY_NODE_KEY_PREFIX, PLUGIN_NODE_KEY_PREFIX } from './pluginCategoryOrder';

/**
 * 删除分类的级联模型（票 16）。
 *
 * 语义（与目录右键「删除分类」的 `!` 说明卡严格一致）：
 * - 该分类及其所有嵌套子目录一并删除；
 * - 这些分类下的插件**不删除**，全部移入默认分类；
 * - 操作不可撤销。
 *
 * 默认分类不可删除；未知分类 id 返回 `category-not-found`，不改动任何数据。
 */

export type PluginCategoryDeleteError = 'default-category' | 'category-not-found';

export interface PluginCategoryDeleteState {
  pluginCategories: PluginCategory[];
  /** 插件 → 分类归属；缺省视为默认分类。 */
  pluginCategoryByPlugin: Record<string, string>;
  /** 同级顺序（键 = 分类 id，值 = `category:<id>` / `plugin:<id>` 混合节点键序列）。 */
  pluginCategoryOrder: Record<string, string[]>;
}

export type PluginCategoryDeleteResult =
  | { ok: true; state: PluginCategoryDeleteState; removedCategoryIds: string[] }
  | { ok: false; error: PluginCategoryDeleteError };

/** 某个分类的全部子孙分类 id（不含自身），防御损坏数据里的环。 */
export function pluginCategoryDescendants(
  categories: PluginCategory[],
  categoryId: string,
): string[] {
  const out: string[] = [];
  const guard = new Set<string>([categoryId]);
  const queue = [categoryId];
  while (queue.length > 0) {
    const current = queue.shift() as string;
    for (const category of categories) {
      if (category.parent !== current || guard.has(category.id)) {
        continue;
      }
      guard.add(category.id);
      out.push(category.id);
      queue.push(category.id);
    }
  }
  return out;
}

/** 一次删除的分类（自身 + 全部嵌套子目录），供界面提示「影响 N 个分类」。 */
export function pluginCategoryCascadeIds(
  categories: PluginCategory[],
  categoryId: string,
): string[] {
  return [categoryId, ...pluginCategoryDescendants(categories, categoryId)];
}

export function deletePluginCategory(
  state: PluginCategoryDeleteState,
  categoryId: string,
): PluginCategoryDeleteResult {
  if (categoryId === DEFAULT_PLUGIN_CATEGORY) {
    return { ok: false, error: 'default-category' };
  }
  if (!state.pluginCategories.some((category) => category.id === categoryId)) {
    return { ok: false, error: 'category-not-found' };
  }

  const removedCategoryIds = pluginCategoryCascadeIds(state.pluginCategories, categoryId);
  const removed = new Set(removedCategoryIds);

  // 分类：移除级联范围内的全部条目（其余分类与顺序保持）。
  const pluginCategories = state.pluginCategories.filter((category) => !removed.has(category.id));

  // 归属：落在被删分类（含子目录）里的插件清掉映射，缺省即默认分类。
  const pluginCategoryByPlugin: Record<string, string> = {};
  for (const [pluginId, assigned] of Object.entries(state.pluginCategoryByPlugin)) {
    if (!removed.has(assigned)) {
      pluginCategoryByPlugin[pluginId] = assigned;
    }
  }

  // 顺序：这些分类的顺序表一并丢弃；父级序列里指向被删分类的兄弟键也要摘掉。
  //
  // 序列元素是混合节点键（`category:<id>` / `plugin:<id>`）。只按裸 id 过滤
  // （`removed.has(entry)`）匹配不到 `category:<id>`，被删分类会在父级表里
  // 留下长期死键——渲染靠 `siblingKeysFor` 的失效剔除遮住，但落盘数据会累积。
  const removedCategoryKeys = new Set(
    removedCategoryIds.map((id) => `${CATEGORY_NODE_KEY_PREFIX}${id}`),
  );
  // 被删分类里的插件会回到默认分类，它们原本挂在被删分类下的顺序条目也应移除。
  const removedPluginKeys = new Set(
    Object.entries(state.pluginCategoryByPlugin)
      .filter(([, assigned]) => removed.has(assigned))
      .map(([pluginId]) => `${PLUGIN_NODE_KEY_PREFIX}${pluginId}`),
  );
  const pluginCategoryOrder: Record<string, string[]> = {};
  for (const [key, list] of Object.entries(state.pluginCategoryOrder)) {
    if (removed.has(key)) {
      continue;
    }
    pluginCategoryOrder[key] = list.filter(
      (entry) => !removedCategoryKeys.has(entry) && !removedPluginKeys.has(entry),
    );
  }

  return {
    ok: true,
    removedCategoryIds,
    state: { pluginCategories, pluginCategoryByPlugin, pluginCategoryOrder },
  };
}
