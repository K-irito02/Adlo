import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { useAppStore } from '@stores/slicedStore';
import { usePluginTreeDnd } from '../usePluginTreeDnd';

function Harness() {
  const dnd = usePluginTreeDnd();
  return (
    <div className="adl-plugin-tree" {...dnd.handlers} data-testid="root">
      <div data-plugin-dnd="category:top" data-testid="cat-top">
        顶层
      </div>
      <div data-plugin-dnd="category:sub" data-testid="cat-sub">
        子目录
      </div>
      <div data-plugin-dnd="plugin:p" data-testid="plugin-p">
        插件
      </div>
    </div>
  );
}

const ROW_H = 40;

function pluginSummary(id: string) {
  return {
    id,
    name: id,
    version: '1.0.0',
    status: 'disabled' as const,
    consented: false,
    builtin: false,
    grants: [],
    capabilities: [],
    origins: [],
    panelEntry: 'panel/index.html',
    icon: null,
    installDir: `/plugins/${id}`,
    installedAt: '2026-12-03T00:00:00Z',
  };
}

function setRect(el: HTMLElement): void {
  el.getBoundingClientRect = () =>
    ({
      top: 0,
      left: 0,
      right: 180,
      bottom: ROW_H,
      width: 180,
      height: ROW_H,
      x: 0,
      y: 0,
      toJSON: () => ({}),
    }) as DOMRect;
}

type Doc = Document & { elementFromPoint?: (x: number, y: number) => Element | null };

function withPoint<T>(target: HTMLElement, run: () => T): T {
  const doc = document as Doc;
  const original = doc.elementFromPoint;
  doc.elementFromPoint = () => target;
  try {
    return run();
  } finally {
    doc.elementFromPoint = original;
  }
}

/** 拖拽并返回本次 move 参数（未提交则 null）。 */
function dragAndCapture(
  move: ReturnType<typeof vi.fn>,
  source: HTMLElement,
  target: HTMLElement,
  clientY: number,
) {
  setRect(source);
  setRect(target);
  move.mockClear();
  withPoint(target, () => {
    fireEvent.pointerDown(source, { button: 0, clientX: 0, clientY: 0, pointerId: 1 });
    // 先越过 4px 阈值，再移到目标 y
    fireEvent.pointerMove(window, { clientX: 0, clientY: 10, pointerId: 1 });
    fireEvent.pointerMove(window, { clientX: 0, clientY, pointerId: 1 });
  });
  withPoint(target, () => {
    fireEvent.pointerUp(window, { clientX: 0, clientY, pointerId: 1 });
  });
  return move.mock.calls[0]?.[0] ?? null;
}

function seed(move: ReturnType<typeof vi.fn>, order: Record<string, string[]>) {
  useAppStore.setState({
    pluginCategories: [
      { id: 'top', name: '顶层', parent: null },
      { id: 'sub', name: '子目录', parent: 'top' },
    ],
    pluginCategoryByPlugin: { p: 'top' },
    pluginCategoryOrder: order,
    // `pluginIds` 来自登记表：空表会让 siblingKeysFor 认为该插件不存在，
    // 于是默认序列里没有它、锚点下标算成 -1（夹具曾因此给出错误结论）。
    plugins: [pluginSummary('p')],
    movePluginCategoryNode: move,
  });
}

const SUB = 'category:sub';
const PLUG = 'plugin:p';

describe('same-level folder vs plugin insert matrix', () => {
  const cases: {
    label: string;
    order: Record<string, string[]>;
    sourceTestId: string;
    targetTestId: string;
    y: number;
    expectMove: null | { kind: string; parent: string | null; index: number };
  }[] = [
    {
      label: 'plugin → before folder (default order)',
      order: {},
      sourceTestId: 'plugin-p',
      targetTestId: 'cat-sub',
      y: 4,
      expectMove: { kind: 'plugin', parent: 'top', index: 0 },
    },
    {
      label: 'plugin → after folder (default order) = already there',
      order: {},
      sourceTestId: 'plugin-p',
      targetTestId: 'cat-sub',
      y: 36,
      expectMove: { kind: 'plugin', parent: 'top', index: 1 },
    },
    {
      label: 'folder → before plugin (explicit order [folder, plugin]) = already there',
      order: { top: [SUB, PLUG] },
      sourceTestId: 'cat-sub',
      targetTestId: 'plugin-p',
      y: 4,
      expectMove: { kind: 'category', parent: 'top', index: 0 },
    },
    {
      label: 'folder → after plugin (explicit order [folder, plugin])',
      order: { top: [SUB, PLUG] },
      sourceTestId: 'cat-sub',
      targetTestId: 'plugin-p',
      y: 36,
      expectMove: { kind: 'category', parent: 'top', index: 1 },
    },
    {
      label: 'folder → before plugin (explicit order [plugin, folder])',
      order: { top: [PLUG, SUB] },
      sourceTestId: 'cat-sub',
      targetTestId: 'plugin-p',
      y: 4,
      expectMove: { kind: 'category', parent: 'top', index: 0 },
    },
    {
      label: 'plugin → before folder (explicit order [plugin, folder])',
      order: { top: [PLUG, SUB] },
      sourceTestId: 'plugin-p',
      targetTestId: 'cat-sub',
      y: 4,
      expectMove: { kind: 'plugin', parent: 'top', index: 0 },
    },
  ];

  for (const c of cases) {
    it(c.label, () => {
      const move = vi.fn().mockReturnValue(null);
      seed(move, c.order);
      render(<Harness />);
      const arg = dragAndCapture(
        move,
        screen.getByTestId(c.sourceTestId),
        screen.getByTestId(c.targetTestId),
        c.y,
      );
      if (c.expectMove === null) {
        expect(arg).toBeNull();
        return;
      }
      expect(arg).not.toBeNull();
      expect(arg.kind).toBe(c.expectMove.kind);
      const parent =
        arg.target.kind === 'insert' ? (arg.target.parent ?? arg.target.categoryId) : null;
      expect(parent).toBe(c.expectMove.parent);
      expect(arg.target.index).toBe(c.expectMove.index);
    });
  }
});
