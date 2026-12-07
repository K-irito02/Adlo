import { describe, expect, it } from 'vitest';
import {
  applyPluginCategoryMove,
  categoryNodeKey,
  pluginNodeKey,
  siblingKeysFor,
  type PluginCategoryMoveState,
} from '../pluginCategoryOrder';

/**
 * 同级「子目录 ↔ 插件」重排的完整组合矩阵。
 *
 * 背景：用户反馈「子目录下的子目录与插件之间拖拽插入改不了顺序」。
 * 拖拽层（`usePluginTreeDnd`）与渲染层（`pluginTreeModel`）都读
 * `siblingKeysFor` / `applyPluginCategoryMove`，因此这两处的组合必须全部正确，
 * 否则表现为「落点有指示、松手后顺序不变」。
 */

const MID = 'mid';
const DEEP = 'deep';

const base: PluginCategoryMoveState = {
  pluginCategories: [
    { id: MID, name: '中层', parent: null },
    { id: DEEP, name: '深层', parent: MID },
  ],
  pluginCategoryByPlugin: { p: MID },
  pluginCategoryOrder: {},
  pluginIds: ['p'],
};

const SUB = categoryNodeKey(DEEP);
const PLUG = pluginNodeKey('p');

describe('same-level sibling reorder (subfolder vs plugin)', () => {
  const cases: {
    label: string;
    order: string[];
    move: Parameters<typeof applyPluginCategoryMove>[1];
    expectAfter: string[];
  }[] = [
    {
      label: 'plugin before folder — order table only lists the folder',
      order: [SUB],
      move: { kind: 'plugin', id: 'p', target: { kind: 'insert', categoryId: MID, index: 0 } },
      expectAfter: [PLUG, SUB],
    },
    {
      label: 'plugin before folder — full order table, plugin second',
      order: [SUB, PLUG],
      move: { kind: 'plugin', id: 'p', target: { kind: 'insert', categoryId: MID, index: 0 } },
      expectAfter: [PLUG, SUB],
    },
    {
      label: 'plugin after folder — full order table, plugin first',
      order: [PLUG, SUB],
      move: { kind: 'plugin', id: 'p', target: { kind: 'insert', categoryId: MID, index: 2 } },
      expectAfter: [SUB, PLUG],
    },
    {
      label: 'folder before plugin — full order table, folder second',
      order: [PLUG, SUB],
      move: { kind: 'category', id: DEEP, target: { kind: 'insert', parent: MID, index: 0 } },
      expectAfter: [SUB, PLUG],
    },
    {
      label: 'folder after plugin — full order table, folder first',
      order: [SUB, PLUG],
      move: { kind: 'category', id: DEEP, target: { kind: 'insert', parent: MID, index: 2 } },
      expectAfter: [PLUG, SUB],
    },
    {
      label: 'plugin before folder — empty order table (default is folder first)',
      order: [],
      move: { kind: 'plugin', id: 'p', target: { kind: 'insert', categoryId: MID, index: 0 } },
      expectAfter: [PLUG, SUB],
    },
  ];

  for (const testCase of cases) {
    it(testCase.label, () => {
      const state: PluginCategoryMoveState = {
        ...base,
        pluginCategoryOrder: { [MID]: testCase.order },
      };
      const result = applyPluginCategoryMove(state, testCase.move);
      expect(result.ok).toBe(true);
      if (!result.ok) {
        return;
      }
      expect(result.state.pluginCategoryOrder[MID]).toEqual(testCase.expectAfter);
      // 关键：渲染层读到的序列必须与写入一致，否则界面不会变。
      expect(siblingKeysFor(result.state, MID)).toEqual(testCase.expectAfter);
    });
  }
});
