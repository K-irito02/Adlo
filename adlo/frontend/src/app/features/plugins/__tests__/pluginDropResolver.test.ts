import { describe, expect, it } from 'vitest';
import {
  categoryNodeKey,
  pluginNodeKey,
  type PluginCategoryMoveState,
} from '@stores/slices/pluginCategoryOrder';
import {
  parsePluginDndTarget,
  resolvePluginDrop,
  resolvePluginGapTarget,
  type PluginDragPayload,
  type PluginDropRect,
} from '../pluginDropResolver';

const ROW: PluginDropRect = { top: 100, left: 20, width: 200, height: 40 };
const POINTER = { x: 34, y: 88 };

function baseState(overrides: Partial<PluginCategoryMoveState> = {}): PluginCategoryMoveState {
  return {
    pluginCategories: [
      { id: 'tools', name: '工具', parent: null },
      { id: 'sub', name: '子目录', parent: 'tools' },
      { id: 'deep', name: '深层', parent: 'sub' },
      { id: 'misc', name: '其它', parent: null },
    ],
    pluginCategoryByPlugin: { a: 'tools', b: 'tools' },
    pluginCategoryOrder: { tools: [pluginNodeKey('a'), pluginNodeKey('b')] },
    pluginIds: ['a', 'b'],
    ...overrides,
  };
}

const PLUGIN_A: PluginDragPayload = { kind: 'plugin', id: 'a' };
const PLUGIN_B: PluginDragPayload = { kind: 'plugin', id: 'b' };
const CATEGORY_TOOLS: PluginDragPayload = { kind: 'category', id: 'tools' };
const CATEGORY_MISC: PluginDragPayload = { kind: 'category', id: 'misc' };

describe('parsePluginDndTarget', () => {
  it('parses valid category and plugin anchors', () => {
    expect(parsePluginDndTarget('category:tools')).toEqual({ kind: 'category', id: 'tools' });
    expect(parsePluginDndTarget('plugin:a')).toEqual({ kind: 'plugin', id: 'a' });
  });

  it('returns null for empty or malformed anchors', () => {
    for (const raw of [null, undefined, '', 'category:', ':tools', 'tools', 'bogus:tools']) {
      expect(parsePluginDndTarget(raw)).toBeNull();
    }
  });
});

describe('resolvePluginGapTarget', () => {
  const rows = [
    {
      anchor: { kind: 'category' as const, id: 'tools' },
      rect: { top: 0, left: 0, width: 200, height: 40 },
    },
    {
      anchor: { kind: 'category' as const, id: 'misc' },
      rect: { top: 46, left: 0, width: 200, height: 40 },
    },
  ];

  it('picks the nearest row and inserts after when past its midpoint (ties keep document order)', () => {
    expect(resolvePluginGapTarget(43, rows)).toEqual({
      anchor: { kind: 'category', id: 'tools' },
      rect: rows[0].rect,
      zone: 'after',
    });
  });

  it('picks the closer lower row and inserts before it', () => {
    expect(resolvePluginGapTarget(44, rows)).toEqual({
      anchor: { kind: 'category', id: 'misc' },
      rect: rows[1].rect,
      zone: 'before',
    });
  });

  it('returns null inside a row, beyond one row height, or with no rows', () => {
    expect(resolvePluginGapTarget(20, rows)).toBeNull();
    expect(resolvePluginGapTarget(130, rows)).toBeNull();
    expect(resolvePluginGapTarget(43, [])).toBeNull();
  });
});

describe('resolvePluginDrop', () => {
  it('moves a plugin into a category when dropped on its middle band', () => {
    const result = resolvePluginDrop(baseState(), PLUGIN_A, CATEGORY_MISC, 'middle', {
      rect: ROW,
      pointer: POINTER,
    });

    expect(result?.move).toEqual({
      kind: 'plugin',
      id: 'a',
      target: { kind: 'into', categoryId: 'misc' },
    });
    expect(result?.indicator).toEqual({ kind: 'into', ...ROW });
  });

  it('accepts the synthesized default category as an into target', () => {
    const result = resolvePluginDrop(
      baseState(),
      PLUGIN_A,
      { kind: 'category', id: 'default' },
      'middle',
      { rect: ROW, pointer: POINTER },
    );

    expect(result?.move).toEqual({
      kind: 'plugin',
      id: 'a',
      target: { kind: 'into', categoryId: 'default' },
    });
    expect(result?.indicator.kind).toBe('into');
  });

  it('nests a category into another category when dropped on its middle band', () => {
    const result = resolvePluginDrop(baseState(), CATEGORY_MISC, CATEGORY_TOOLS, 'middle', {
      rect: ROW,
      pointer: POINTER,
    });

    expect(result?.move).toEqual({
      kind: 'category',
      id: 'misc',
      target: { kind: 'into', categoryId: 'tools' },
    });
    expect(result?.indicator).toEqual({ kind: 'into', ...ROW });
  });

  it('rejects the middle of a plugin row because there is no "into plugin" target', () => {
    const result = resolvePluginDrop(baseState(), CATEGORY_MISC, PLUGIN_A, 'middle', {
      rect: ROW,
      pointer: POINTER,
    });

    expect(result?.move).toBeUndefined();
    expect(result?.indicator).toEqual({ kind: 'invalid', ...ROW });
  });

  it('rejects dropping a category onto itself or a descendant in the middle band', () => {
    const onSelf = resolvePluginDrop(baseState(), CATEGORY_TOOLS, CATEGORY_TOOLS, 'middle', {
      rect: ROW,
      pointer: POINTER,
    });
    const onDescendant = resolvePluginDrop(
      baseState(),
      CATEGORY_TOOLS,
      { kind: 'category', id: 'sub' },
      'middle',
      { rect: ROW, pointer: POINTER },
    );

    expect(onSelf?.move).toBeUndefined();
    expect(onSelf?.indicator.kind).toBe('invalid');
    expect(onDescendant?.move).toBeUndefined();
    expect(onDescendant?.indicator.kind).toBe('invalid');
  });

  it('rejects dropping a category beside its own row or inside itself via an edge anchor', () => {
    const onOwnEdge = resolvePluginDrop(baseState(), CATEGORY_TOOLS, CATEGORY_TOOLS, 'before', {
      rect: ROW,
      pointer: POINTER,
    });
    const insideSelf = resolvePluginDrop(baseState(), CATEGORY_TOOLS, PLUGIN_A, 'before', {
      rect: ROW,
      pointer: POINTER,
    });

    expect(onOwnEdge?.move).toBeUndefined();
    expect(onOwnEdge?.indicator).toEqual({ kind: 'invalid', ...ROW });
    expect(insideSelf?.move).toBeUndefined();
    expect(insideSelf?.indicator.kind).toBe('invalid');
  });

  it('rejects inserting a category beside a deeper descendant anchor row', () => {
    const result = resolvePluginDrop(
      baseState(),
      CATEGORY_TOOLS,
      { kind: 'category', id: 'deep' },
      'before',
      { rect: ROW, pointer: POINTER },
    );

    expect(result?.move).toBeUndefined();
    expect(result?.indicator.kind).toBe('invalid');
  });

  it('rejects moves for unknown plugins and unknown anchors', () => {
    const unknownPlugin = resolvePluginDrop(
      baseState(),
      { kind: 'plugin', id: 'ghost' },
      CATEGORY_MISC,
      'middle',
      { rect: ROW, pointer: POINTER },
    );
    const unknownCategoryAnchor = resolvePluginDrop(
      baseState(),
      PLUGIN_A,
      { kind: 'category', id: 'ghost' },
      'middle',
      { rect: ROW, pointer: POINTER },
    );
    const unknownPluginAnchor = resolvePluginDrop(
      baseState(),
      CATEGORY_MISC,
      { kind: 'plugin', id: 'ghost' },
      'before',
      { rect: ROW, pointer: POINTER },
    );
    const emptyAnchor = resolvePluginDrop(
      baseState(),
      PLUGIN_A,
      { kind: 'category', id: '' },
      'middle',
      { rect: ROW, pointer: POINTER },
    );

    for (const result of [unknownPlugin, unknownCategoryAnchor, unknownPluginAnchor, emptyAnchor]) {
      expect(result?.move).toBeUndefined();
      expect(result?.indicator.kind).toBe('invalid');
    }
  });

  it('returns null when an anchored drop has no measured rect', () => {
    expect(
      resolvePluginDrop(baseState(), PLUGIN_A, CATEGORY_MISC, 'middle', { pointer: POINTER }),
    ).toBeNull();
  });

  it('reorders a plugin before another plugin row in the same category', () => {
    const result = resolvePluginDrop(baseState(), PLUGIN_B, PLUGIN_A, 'before', {
      rect: ROW,
      pointer: POINTER,
    });

    expect(result?.move).toEqual({
      kind: 'plugin',
      id: 'b',
      target: { kind: 'insert', categoryId: 'tools', index: 1 },
    });
  });

  it('inserts a plugin into a top-level category when dropped on its edge', () => {
    const state = baseState({
      pluginCategories: [
        { id: 'tools', name: '工具', parent: null },
        { id: 'misc', name: '其它', parent: null },
      ],
      pluginCategoryOrder: { tools: [pluginNodeKey('a'), pluginNodeKey('b')] },
    });
    const before = resolvePluginDrop(state, PLUGIN_B, CATEGORY_TOOLS, 'before', {
      rect: ROW,
      pointer: POINTER,
    });
    const after = resolvePluginDrop(state, PLUGIN_B, CATEGORY_TOOLS, 'after', {
      rect: ROW,
      pointer: POINTER,
    });

    expect(before?.move).toEqual({
      kind: 'plugin',
      id: 'b',
      target: { kind: 'insert', categoryId: 'tools', index: 0 },
    });
    expect(after?.move).toEqual({
      kind: 'plugin',
      id: 'b',
      target: { kind: 'insert', categoryId: 'tools', index: 1 },
    });
    expect(before?.indicator).toEqual({
      kind: 'insert',
      top: ROW.top,
      left: ROW.left,
      width: ROW.width,
      height: 2,
    });
    expect(after?.indicator).toEqual({
      kind: 'insert',
      top: ROW.top + ROW.height,
      left: ROW.left,
      width: ROW.width,
      height: 2,
    });
  });

  it('resolves a dangling plugin parent to the default category when anchoring on its row', () => {
    const state = baseState({
      pluginCategories: [
        { id: 'tools', name: '工具', parent: null },
        { id: 'misc', name: '其它', parent: null },
      ],
      pluginCategoryByPlugin: { a: 'gone' },
      pluginCategoryOrder: {},
      pluginIds: ['a'],
    });

    const result = resolvePluginDrop(state, CATEGORY_MISC, PLUGIN_A, 'before', {
      rect: ROW,
      pointer: POINTER,
    });

    expect(result?.move).toEqual({
      kind: 'category',
      id: 'misc',
      target: { kind: 'insert', parent: 'default', index: 0 },
    });
  });

  it('corrects the insertion index when moving an item before the anchor', () => {
    // 同级序列默认把子目录 sub 放在插件前：[sub, a, b, c] 里把 a 放到 b 之后：
    // 移除 a 后目标下标应为 2，不做修正会落到 3。
    const state = baseState({
      pluginCategoryByPlugin: { a: 'tools', b: 'tools', c: 'tools' },
      pluginCategoryOrder: {
        tools: [pluginNodeKey('a'), pluginNodeKey('b'), pluginNodeKey('c')],
      },
      pluginIds: ['a', 'b', 'c'],
    });

    const result = resolvePluginDrop(state, PLUGIN_A, { kind: 'plugin', id: 'b' }, 'after', {
      rect: ROW,
      pointer: POINTER,
    });

    expect(result?.move).toEqual({
      kind: 'plugin',
      id: 'a',
      target: { kind: 'insert', categoryId: 'tools', index: 2 },
    });
  });

  it('keeps category and plugin anchors distinct when their ids collide', () => {
    const state = baseState({
      pluginCategories: [
        { id: 'same', name: '同名分类', parent: null },
        { id: 'tools', name: '工具', parent: null },
      ],
      pluginCategoryByPlugin: { same: 'tools' },
      pluginCategoryOrder: {},
      pluginIds: ['same'],
    });

    const result = resolvePluginDrop(
      state,
      { kind: 'category', id: 'same' },
      { kind: 'plugin', id: 'same' },
      'before',
      { rect: ROW, pointer: POINTER },
    );

    expect(result?.move).toEqual({
      kind: 'category',
      id: 'same',
      target: { kind: 'insert', parent: 'tools', index: 0 },
    });
  });

  it('resolves dropping a plugin back on its own row edge to its current index', () => {
    const state = baseState({
      pluginCategoryOrder: { tools: [pluginNodeKey('a'), pluginNodeKey('b')] },
    });

    for (const zone of ['before', 'after'] as const) {
      const result = resolvePluginDrop(state, PLUGIN_B, PLUGIN_B, zone, {
        rect: ROW,
        pointer: POINTER,
      });
      expect(result?.move).toEqual({
        kind: 'plugin',
        id: 'b',
        target: { kind: 'insert', categoryId: 'tools', index: 2 },
      });
    }
  });

  it('resolves a gap insert against the nearest row and keeps invalid gap targets invalid', () => {
    const rows = [
      {
        anchor: { kind: 'category' as const, id: 'tools' },
        rect: { top: 0, left: 0, width: 200, height: 40 },
      },
      {
        anchor: { kind: 'category' as const, id: 'misc' },
        rect: { top: 46, left: 0, width: 200, height: 40 },
      },
    ];
    const gap = resolvePluginGapTarget(43, rows);
    const gapState = baseState({
      pluginCategories: [
        { id: 'tools', name: '工具', parent: null },
        { id: 'misc', name: '其它', parent: null },
      ],
      pluginCategoryOrder: { tools: [pluginNodeKey('a'), pluginNodeKey('b')] },
    });
    const insert =
      gap === null
        ? null
        : resolvePluginDrop(gapState, PLUGIN_B, gap.anchor, gap.zone, {
            rect: gap.rect,
            pointer: POINTER,
          });

    expect(gap?.anchor).toEqual(CATEGORY_TOOLS);
    expect(insert?.move).toEqual({
      kind: 'plugin',
      id: 'b',
      target: { kind: 'insert', categoryId: 'tools', index: 1 },
    });

    const nestedState = baseState({
      pluginCategories: [
        { id: 'tools', name: '工具', parent: null },
        { id: 'sub', name: '子目录', parent: 'tools' },
      ],
      pluginCategoryByPlugin: {},
      pluginCategoryOrder: { tools: [categoryNodeKey('sub')] },
      pluginIds: [],
    });
    const invalidGapRows = [
      {
        anchor: { kind: 'category' as const, id: 'sub' },
        rect: { top: 100, left: 0, width: 200, height: 40 },
      },
      {
        anchor: { kind: 'category' as const, id: 'tools' },
        rect: { top: 150, left: 0, width: 200, height: 40 },
      },
    ];
    const invalidGap = resolvePluginGapTarget(145, invalidGapRows);
    const invalid =
      invalidGap === null
        ? null
        : resolvePluginDrop(
            nestedState,
            { kind: 'category', id: 'sub' },
            invalidGap.anchor,
            invalidGap.zone,
            { rect: invalidGap.rect, pointer: POINTER },
          );

    expect(invalidGap?.zone).toBe('after');
    expect(invalid?.move).toBeUndefined();
    expect(invalid?.indicator).toEqual({ kind: 'invalid', ...invalidGapRows[0].rect });
  });

  it('promotes a category to the end of the top level when dropped on empty tree space', () => {
    const result = resolvePluginDrop(baseState(), { kind: 'category', id: 'sub' }, null, null, {
      pointer: POINTER,
    });

    expect(result?.move).toEqual({
      kind: 'category',
      id: 'sub',
      target: { kind: 'new-root', index: 2 },
    });
    expect(result?.indicator).toEqual({
      kind: 'insert',
      top: POINTER.y,
      left: POINTER.x,
      width: 80,
      height: 2,
    });
  });

  it('ignores a plugin or unknown category dropped on empty tree space', () => {
    expect(resolvePluginDrop(baseState(), PLUGIN_A, null, null, { pointer: POINTER })).toBeNull();
    expect(
      resolvePluginDrop(baseState(), { kind: 'category', id: 'ghost' }, null, null, {
        pointer: POINTER,
      }),
    ).toBeNull();
  });
});
