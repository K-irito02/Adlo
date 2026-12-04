import { describe, expect, it } from 'vitest';
import type { PluginCategory } from '../pluginCategorySlice';
import {
  deletePluginCategory,
  pluginCategoryCascadeIds,
  pluginCategoryDescendants,
} from '../pluginCategoryDelete';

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
          tools: ['dev.example.tool'],
          deep: ['dev.example.deep'],
          other: ['dev.example.other'],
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
    expect(result.state.pluginCategoryOrder).toEqual({ other: ['dev.example.other'] });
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
