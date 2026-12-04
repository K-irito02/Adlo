import type { PluginCategory } from '@stores/slices/pluginCategorySlice';
import { DEFAULT_PLUGIN_CATEGORY } from '@stores/slices/pluginCategorySlice';

/**
 * 插件所属分类路径：`A / B`；未归属或归属悬空时回落默认分类名。
 *
 * 与树/列表共用的纯函数，抽到独立文件避免与组件同文件触发 react-refresh 限制。
 */
export function categoryPath(
  categories: PluginCategory[],
  categoryByPlugin: Record<string, string>,
  pluginId: string,
  defaultName: string,
): string {
  const byId = new Map(categories.map((category) => [category.id, category]));
  const start = categoryByPlugin[pluginId] ?? DEFAULT_PLUGIN_CATEGORY;
  if (start === DEFAULT_PLUGIN_CATEGORY || !byId.has(start)) {
    return defaultName;
  }
  const names: string[] = [];
  let cursor: string | null = start;
  const guard = new Set<string>();
  while (cursor !== null) {
    if (guard.has(cursor)) {
      break;
    }
    guard.add(cursor);
    const category = byId.get(cursor);
    if (!category) {
      break;
    }
    names.unshift(category.name);
    cursor = category.parent ?? null;
  }
  return names.join(' / ') || defaultName;
}
