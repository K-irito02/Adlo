import { describe, expect, it } from 'vitest';
import type { PluginCategory } from '../pluginCategorySlice';
import {
  deletePluginCategory,
  pluginCategoryCascadeIds,
  pluginCategoryDescendants,
} from '../pluginCategoryDelete';
import { categoryNodeKey, pluginNodeKey } from '../pluginCategoryOrder';

const categories: PluginCategory[] = [
  { id: 'tools', name: '工具', parent: null },
  { id: 'api', name: 'API', parent: 'tools' },
  { id: 'deep', name: '深层', parent: 'api' },
  { id: 'other', name: '其它', parent: null },
];

describe('pluginCategoryDescendants', () => {
  it('collects every nested descendant in breadth-first order', () => {
    expect(pluginCategoryDescendants(categories, 'tools')).toEqual(['api', 'deep']);
    expect(pluginCategoryDescendants(categories, 'deep')).toEqual([]);
  });

  it('terminates on a cyclic parent graph instead of looping forever', () => {
    const cyclic: PluginCategory[] = [
      { id: 'a', name: 'A', parent: 'b' },
      { id: 'b', name: 'B', parent: 'a' },
    ];
    expect(pluginCategoryDescendants(cyclic, 'a')).toEqual(['b']);
  });
});

describe('pluginCategoryCascadeIds', () => {
  it('includes the target itself plus every nested category', () => {
    expect(pluginCategoryCascadeIds(categories, 'tools')).toEqual(['tools', 'api', 'deep']);
  });
});

describe('deletePluginCategory', () => {
  it('removes the category and every nested subcategory', () => {
    const result = deletePluginCategory(
      {
        pluginCategories: categories,
        pluginCategoryByPlugin: {},
        pluginCategoryOrder: {},
      },
      'tools',
    );

    expect(result.ok).toBe(true);
    if (!result.ok) {
      return;
    }
    expect(result.state.pluginCategories.map((category) => category.id)).toEqual(['other']);
    expect(result.removedCategoryIds).toEqual(['tools', 'api', 'deep']);
  });

  it('moves plugins in removed categories back to the default category', () => {
    const result = deletePluginCategory(
      {
        pluginCategories: categories,
        pluginCategoryByPlugin: {
          'dev.example.tool': 'tools',
          'dev.example.deep': 'deep',
          'dev.example.other': 'other',
        },
        pluginCategoryOrder: {
          tools: [pluginNodeKey('dev.example.tool')],
          deep: [pluginNodeKey('dev.example.deep')],
          other: [pluginNodeKey('dev.example.other')],
        },
      },
      'tools',
    );

    expect(result.ok).toBe(true);
    if (!result.ok) {
      return;
    }
    // 被删分类下的归属清空（缺省即默认分类）；其它分类保留。
    expect(result.state.pluginCategoryByPlugin).toEqual({ 'dev.example.other': 'other' });
    expect(result.state.pluginCategoryOrder).toEqual({
      other: [pluginNodeKey('dev.example.other')],
    });
  });

  it('drops the removed category key from its parent sibling order', () => {
    // 回归：序列元素是混合节点键；只按裸 id 过滤会漏掉 `category:<id>`，
    // 父级表里会长期残留被删分类的死键。
    const result = deletePluginCategory(
      {
        pluginCategories: categories,
        pluginCategoryByPlugin: {},
        pluginCategoryOrder: {
          tools: [
            categoryNodeKey('api'),
            pluginNodeKey('dev.example.tool'),
            categoryNodeKey('other'),
          ],
        },
      },
      'api',
    );

    expect(result.ok).toBe(true);
    if (!result.ok) {
      return;
    }
    expect(result.state.pluginCategoryOrder.tools).toEqual([
      pluginNodeKey('dev.example.tool'),
      categoryNodeKey('other'),
    ]);
  });

  it('drops the plugin keys of a removed category from unrelated sibling orders', () => {
    // 回归：被删分类里的插件会回到默认分类，但它们原先挂在被删分类下的
    // `plugin:<id>` 键可能残留在别的同级序列里（脏数据 / 历史顺序表）。
    // 删除时必须一并摘除，否则渲染层靠 `siblingKeysFor` 失效剔除遮住，
    // 落盘数据却持续累积死键。
    const result = deletePluginCategory(
      {
        pluginCategories: categories,
        pluginCategoryByPlugin: { 'dev.example.tool': 'tools' },
        pluginCategoryOrder: {
          tools: [pluginNodeKey('dev.example.tool')],
          // 其它分类的表里混进了被删分类插件的键。
          other: [pluginNodeKey('dev.example.tool'), pluginNodeKey('dev.example.other')],
        },
      },
      'tools',
    );

    expect(result.ok).toBe(true);
    if (!result.ok) {
      return;
    }
    // tools 表整体丢弃；other 表里指向被删分类插件的键被摘掉，其余保留。
    expect(result.state.pluginCategoryOrder.other).toEqual([pluginNodeKey('dev.example.other')]);
  });

  it('refuses to delete the default category', () => {
    const result = deletePluginCategory(
      {
        pluginCategories: categories,
        pluginCategoryByPlugin: {},
        pluginCategoryOrder: {},
      },
      'default',
    );

    expect(result.ok).toBe(false);
    if (!result.ok) {
      expect(result.error).toBe('default-category');
    }
  });

  it('reports an unknown category without changing anything', () => {
    const result = deletePluginCategory(
      {
        pluginCategories: categories,
        pluginCategoryByPlugin: { 'dev.example.tool': 'tools' },
        pluginCategoryOrder: { tools: ['dev.example.tool'] },
      },
      'ghost',
    );

    expect(result.ok).toBe(false);
    if (!result.ok) {
      expect(result.error).toBe('category-not-found');
    }
  });
});
