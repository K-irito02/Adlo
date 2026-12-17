import { describe, expect, it } from 'vitest';
import {
  categoryNodeKey,
  pluginNodeKey,
  type PluginCategoryMoveState,
} from '@stores/slices/pluginCategoryOrder';
import {
  resolvePluginDrop,
  type PluginDragPayload,
  type PluginDropRect,
} from '../pluginDropResolver';

const ROW: PluginDropRect = { top: 0, left: 0, width: 180, height: 40 };
const POINTER = { x: 0, y: 0 };

const SUB = categoryNodeKey('sub');
const PLUG = pluginNodeKey('p');
const CATEGORY_SUB: PluginDragPayload = { kind: 'category', id: 'sub' };
const PLUGIN_P: PluginDragPayload = { kind: 'plugin', id: 'p' };

function nestedState(order: Record<string, string[]>): PluginCategoryMoveState {
  return {
    pluginCategories: [
      { id: 'top', name: '顶层', parent: null },
      { id: 'sub', name: '子目录', parent: 'top' },
    ],
    pluginCategoryByPlugin: { p: 'top' },
    pluginCategoryOrder: order,
    pluginIds: ['p'],
  };
}

describe('same-level folder vs plugin insert matrix', () => {
  const cases: {
    label: string;
    order: Record<string, string[]>;
    payload: PluginDragPayload;
    anchor: PluginDragPayload;
    zone: 'before' | 'after';
    expectIndex: number;
  }[] = [
    {
      label: 'plugin → before folder (default order)',
      order: {},
      payload: PLUGIN_P,
      anchor: CATEGORY_SUB,
      zone: 'before',
      expectIndex: 0,
    },
    {
      label: 'plugin → after folder (default order) = already there',
      order: {},
      payload: PLUGIN_P,
      anchor: CATEGORY_SUB,
      zone: 'after',
      expectIndex: 1,
    },
    {
      label: 'folder → before plugin (explicit order [folder, plugin]) = already there',
      order: { top: [SUB, PLUG] },
      payload: CATEGORY_SUB,
      anchor: PLUGIN_P,
      zone: 'before',
      expectIndex: 0,
    },
    {
      label: 'folder → after plugin (explicit order [folder, plugin])',
      order: { top: [SUB, PLUG] },
      payload: CATEGORY_SUB,
      anchor: PLUGIN_P,
      zone: 'after',
      expectIndex: 1,
    },
    {
      label: 'folder → before plugin (explicit order [plugin, folder])',
      order: { top: [PLUG, SUB] },
      payload: CATEGORY_SUB,
      anchor: PLUGIN_P,
      zone: 'before',
      expectIndex: 0,
    },
    {
      label: 'plugin → before folder (explicit order [plugin, folder])',
      order: { top: [PLUG, SUB] },
      payload: PLUGIN_P,
      anchor: CATEGORY_SUB,
      zone: 'before',
      expectIndex: 0,
    },
    {
      label: 'plugin → after folder (explicit order [plugin, folder]) requires index correction',
      order: { top: [PLUG, SUB] },
      payload: PLUGIN_P,
      anchor: CATEGORY_SUB,
      zone: 'after',
      expectIndex: 1,
    },
  ];

  for (const c of cases) {
    it(c.label, () => {
      const result = resolvePluginDrop(nestedState(c.order), c.payload, c.anchor, c.zone, {
        rect: ROW,
        pointer: POINTER,
      });
      const expectedMove =
        c.payload.kind === 'category'
          ? {
              kind: 'category',
              id: c.payload.id,
              target: { kind: 'insert', parent: 'top', index: c.expectIndex },
            }
          : {
              kind: 'plugin',
              id: c.payload.id,
              target: { kind: 'insert', categoryId: 'top', index: c.expectIndex },
            };

      expect(result?.move).toEqual(expectedMove);
      expect(result?.indicator.kind).toBe('insert');
    });
  }
});
