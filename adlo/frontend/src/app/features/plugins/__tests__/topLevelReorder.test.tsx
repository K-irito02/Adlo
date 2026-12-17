import { describe, expect, it } from 'vitest';
import type { PluginCategoryMoveState } from '@stores/slices/pluginCategoryOrder';
import { resolvePluginDrop, type PluginDropRect } from '../pluginDropResolver';

const ROW: PluginDropRect = { top: 0, left: 0, width: 200, height: 40 };
const POINTER = { x: 0, y: 0 };

function topLevelState(): PluginCategoryMoveState {
  return {
    pluginCategories: [
      { id: 'tools', name: '工具', parent: null },
      { id: 'misc', name: '其它', parent: null },
      { id: 'extra', name: '额外', parent: null },
    ],
    pluginCategoryByPlugin: {},
    pluginCategoryOrder: {},
    pluginIds: [],
  };
}

describe('top-level category reorder by drag', () => {
  it('moves a top-level category after another one when dropped on its bottom edge', () => {
    const result = resolvePluginDrop(
      topLevelState(),
      { kind: 'category', id: 'extra' },
      { kind: 'category', id: 'tools' },
      'after',
      { rect: ROW, pointer: POINTER },
    );

    expect(result?.move).toEqual({
      kind: 'category',
      id: 'extra',
      target: { kind: 'insert', parent: null, index: 1 },
    });
    expect(result?.indicator).toEqual({
      kind: 'insert',
      top: ROW.top + ROW.height,
      left: ROW.left,
      width: ROW.width,
      height: 2,
    });
  });

  it('moves a top-level category before another one when dropped on its top edge', () => {
    const result = resolvePluginDrop(
      topLevelState(),
      { kind: 'category', id: 'extra' },
      { kind: 'category', id: 'misc' },
      'before',
      { rect: ROW, pointer: POINTER },
    );

    expect(result?.move).toEqual({
      kind: 'category',
      id: 'extra',
      target: { kind: 'insert', parent: null, index: 1 },
    });
  });

  it('corrects the insertion index when moving a top-level category past a later sibling', () => {
    // 把排在前面的 tools 放到 misc 之后：移除 tools 后下标应为 1（不做修正会落到 2）。
    const result = resolvePluginDrop(
      topLevelState(),
      { kind: 'category', id: 'tools' },
      { kind: 'category', id: 'misc' },
      'after',
      { rect: ROW, pointer: POINTER },
    );

    expect(result?.move).toEqual({
      kind: 'category',
      id: 'tools',
      target: { kind: 'insert', parent: null, index: 1 },
    });
  });

  it('keeps "into" semantics in the middle of a top-level category row', () => {
    const result = resolvePluginDrop(
      topLevelState(),
      { kind: 'category', id: 'misc' },
      { kind: 'category', id: 'tools' },
      'middle',
      { rect: ROW, pointer: POINTER },
    );

    expect(result?.move).toEqual({
      kind: 'category',
      id: 'misc',
      target: { kind: 'into', categoryId: 'tools' },
    });
    expect(result?.indicator).toEqual({ kind: 'into', ...ROW });
  });
});
