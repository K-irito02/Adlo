import { describe, expect, it } from 'vitest';
import type { PluginCategory } from '../pluginCategorySlice';
import {
  applyPluginCategoryMove,
  categoryNodeKey,
  isDescendant,
  pluginNodeKey,
  siblingKeysFor,
  type PluginCategoryMoveState,
} from '../pluginCategoryOrder';

const categories: PluginCategory[] = [
  { id: 'tools', name: '工具', parent: null },
  { id: 'sub', name: '子目录', parent: 'tools' },
  { id: 'misc', name: '其它', parent: null },
];

function state(overrides: Partial<PluginCategoryMoveState> = {}): PluginCategoryMoveState {
  return {
    pluginCategories: categories,
    pluginCategoryByPlugin: { a: 'default', b: 'tools', c: 'tools' },
    // 同级序列是混合的（子目录 + 插件），键带 `category:` / `plugin:` 前缀。
    pluginCategoryOrder: {
      default: [pluginNodeKey('a')],
      tools: [categoryNodeKey('sub'), pluginNodeKey('b'), pluginNodeKey('c')],
    },
    pluginIds: ['a', 'b', 'c'],
    ...overrides,
  };
}

describe('isDescendant', () => {
  it('detects a nested category and rejects non-descendants', () => {
    expect(isDescendant(categories, 'sub', 'tools')).toBe(true);
    expect(isDescendant(categories, 'tools', 'sub')).toBe(false);
    expect(isDescendant(categories, 'misc', 'tools')).toBe(false);
  });
});

describe('applyPluginCategoryMove — plugin', () => {
  it('moves a plugin into another category and appends it to that order', () => {
    const result = applyPluginCategoryMove(state(), {
      kind: 'plugin',
      id: 'a',
      target: { kind: 'into', categoryId: 'tools' },
    });

    expect(result.ok).toBe(true);
    if (!result.ok) {
      return;
    }
    expect(result.state.pluginCategoryByPlugin.a).toBe('tools');
    expect(result.state.pluginCategoryOrder.tools).toEqual([
      categoryNodeKey('sub'),
      pluginNodeKey('b'),
      pluginNodeKey('c'),
      pluginNodeKey('a'),
    ]);
    // 离开默认分类后，其同级序列里也不再留下它。
    expect(result.state.pluginCategoryOrder.default).toEqual([]);
  });

  it('reorders a plugin within its category by index', () => {
    const result = applyPluginCategoryMove(state(), {
      kind: 'plugin',
      id: 'c',
      target: { kind: 'insert', categoryId: 'tools', index: 0 },
    });

    expect(result.ok).toBe(true);
    if (!result.ok) {
      return;
    }
    // index 是混合序列里的下标：插到最前 → 排在子目录之前。
    expect(result.state.pluginCategoryOrder.tools).toEqual([
      pluginNodeKey('c'),
      categoryNodeKey('sub'),
      pluginNodeKey('b'),
    ]);
  });

  it('lets a plugin be inserted above a sibling subfolder', () => {
    // 用户要求：默认子目录在前，但拖拽插入必须能改变它（与文件面板一致）。
    const result = applyPluginCategoryMove(state(), {
      kind: 'plugin',
      id: 'b',
      target: { kind: 'insert', categoryId: 'tools', index: 0 },
    });

    expect(result.ok).toBe(true);
    if (!result.ok) {
      return;
    }
    expect(result.state.pluginCategoryOrder.tools).toEqual([
      pluginNodeKey('b'),
      categoryNodeKey('sub'),
      pluginNodeKey('c'),
    ]);
  });

  it('lets a subfolder be inserted between two plugins', () => {
    const result = applyPluginCategoryMove(state(), {
      kind: 'category',
      id: 'sub',
      target: { kind: 'insert', parent: 'tools', index: 1 },
    });

    expect(result.ok).toBe(true);
    if (!result.ok) {
      return;
    }
    expect(result.state.pluginCategoryOrder.tools).toEqual([
      pluginNodeKey('b'),
      categoryNodeKey('sub'),
      pluginNodeKey('c'),
    ]);
  });

  it('rejects a missing plugin or target category', () => {
    expect(
      applyPluginCategoryMove(state(), {
        kind: 'plugin',
        id: 'ghost',
        target: { kind: 'into', categoryId: 'tools' },
      }),
    ).toEqual({ ok: false, error: 'plugin-not-found' });

    expect(
      applyPluginCategoryMove(state(), {
        kind: 'plugin',
        id: 'a',
        target: { kind: 'into', categoryId: 'nope' },
      }),
    ).toEqual({ ok: false, error: 'target-missing' });
  });
});

describe('applyPluginCategoryMove — category', () => {
  it('nests a category into another category', () => {
    const result = applyPluginCategoryMove(state(), {
      kind: 'category',
      id: 'misc',
      target: { kind: 'into', categoryId: 'tools' },
    });

    expect(result.ok).toBe(true);
    if (!result.ok) {
      return;
    }
    expect(result.state.pluginCategories.find((c) => c.id === 'misc')?.parent).toBe('tools');
  });

  it('promotes a nested category back to the top level', () => {
    const result = applyPluginCategoryMove(state(), {
      kind: 'category',
      id: 'sub',
      target: { kind: 'new-root' },
    });

    expect(result.ok).toBe(true);
    if (!result.ok) {
      return;
    }
    expect(result.state.pluginCategories.find((c) => c.id === 'sub')?.parent).toBeNull();
  });

  it('rejects nesting a parent into its own descendant (cycle)', () => {
    expect(
      applyPluginCategoryMove(state(), {
        kind: 'category',
        id: 'tools',
        target: { kind: 'into', categoryId: 'sub' },
      }),
    ).toEqual({ ok: false, error: 'category-into-descendant' });
  });

  it('rejects nesting a category into itself', () => {
    expect(
      applyPluginCategoryMove(state(), {
        kind: 'category',
        id: 'tools',
        target: { kind: 'into', categoryId: 'tools' },
      }),
    ).toEqual({ ok: false, error: 'category-into-self' });
  });

  it('rejects an insert that would move a category under its own descendant', () => {
    // 把 tools 插入到 sub（tools 的后代）之下同样构成循环。
    expect(
      applyPluginCategoryMove(
        state({
          pluginCategories: [
            { id: 'tools', name: '工具', parent: null },
            { id: 'sub', name: '子目录', parent: 'tools' },
          ],
        }),
        { kind: 'category', id: 'tools', target: { kind: 'insert', parent: 'sub', index: 0 } },
      ),
    ).toEqual({ ok: false, error: 'category-into-descendant' });
  });

  it('moves a plugin down within a category without shifting extras', () => {
    // [sub, b, c]：把 b 插到 c 之后。
    const result = applyPluginCategoryMove(state(), {
      kind: 'plugin',
      id: 'b',
      target: { kind: 'insert', categoryId: 'tools', index: 2 },
    });
    expect(result.ok).toBe(true);
    if (!result.ok) {
      return;
    }
    expect(result.state.pluginCategoryOrder.tools).toEqual([
      categoryNodeKey('sub'),
      pluginNodeKey('c'),
      pluginNodeKey('b'),
    ]);
  });

  it('inserts newly discovered siblings by default order instead of appending after plugins', () => {
    // 存过顺序但后来新增了成员：本夹具未拖拽混合顺序，新子目录按默认序落回子目录区域（仍在插件前），
    // 新插件 b 按登记表序排在已列 c 之前（均不再追加到末尾）。
    const custom = state({
      pluginCategoryOrder: { tools: [pluginNodeKey('c')] },
    });
    expect(siblingKeysFor(custom, 'tools')).toEqual([
      categoryNodeKey('sub'),
      pluginNodeKey('b'),
      pluginNodeKey('c'),
    ]);
  });

  it('keeps a newly created subfolder in the folder group before plugins', () => {
    const extended = state({
      pluginCategories: [...categories, { id: 'extra', name: '扩展', parent: 'tools' }],
      pluginCategoryOrder: {
        default: [pluginNodeKey('a')],
        tools: [categoryNodeKey('sub'), pluginNodeKey('b'), pluginNodeKey('c')],
      },
    });
    expect(siblingKeysFor(extended, 'tools')).toEqual([
      categoryNodeKey('sub'),
      categoryNodeKey('extra'),
      pluginNodeKey('b'),
      pluginNodeKey('c'),
    ]);
  });

  it('drops stale keys from a stored sibling order', () => {
    // 分类被删 / 插件换了归属后，顺序表里的死键不能再渲染出来。
    const stale = state({
      pluginCategoryOrder: {
        tools: [categoryNodeKey('gone'), pluginNodeKey('ghost'), pluginNodeKey('b')],
      },
    });
    expect(siblingKeysFor(stale, 'tools')).toEqual([
      categoryNodeKey('sub'),
      pluginNodeKey('b'),
      pluginNodeKey('c'),
    ]);
  });

  it('defaults to subfolders before plugins when no order is stored', () => {
    const bare = state({ pluginCategoryOrder: {} });
    expect(siblingKeysFor(bare, 'tools')).toEqual([
      categoryNodeKey('sub'),
      pluginNodeKey('b'),
      pluginNodeKey('c'),
    ]);
  });

  it('does not mutate the input state on an invalid move', () => {
    const input = state();
    const snapshot = JSON.stringify(input);
    applyPluginCategoryMove(input, {
      kind: 'category',
      id: 'tools',
      target: { kind: 'into', categoryId: 'sub' },
    });
    expect(JSON.stringify(input)).toBe(snapshot);
  });
});
