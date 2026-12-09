import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { useAppStore } from '@stores/slicedStore';
import { usePluginTreeDnd } from '../usePluginTreeDnd';

function Harness() {
  const dnd = usePluginTreeDnd();
  return (
    <div className="adl-plugin-tree" {...dnd.handlers} data-testid="root">
      <div data-plugin-dnd="category:tools" data-testid="cat-tools">
        工具
      </div>
      <div data-plugin-dnd="category:misc" data-testid="cat-misc">
        其它
      </div>
      <div data-plugin-dnd="category:extra" data-testid="cat-extra">
        额外
      </div>
    </div>
  );
}

function setRectAt(element: HTMLElement, top: number, height = 40): void {
  element.getBoundingClientRect = () =>
    ({
      top,
      left: 0,
      right: 200,
      bottom: top + height,
      width: 200,
      height,
      x: 0,
      y: top,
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

function dragAndDrop(source: HTMLElement, target: HTMLElement, clientY: number): void {
  withPoint(target, () => {
    fireEvent.pointerDown(source, { button: 0, clientX: 0, clientY: 200, pointerId: 1 });
  });
  withPoint(target, () => {
    fireEvent.pointerMove(window, { clientX: 0, clientY, pointerId: 1 });
  });
  withPoint(target, () => {
    fireEvent.pointerUp(window, { clientX: 0, clientY, pointerId: 1 });
  });
}

describe('top-level category reorder by drag', () => {
  it('moves a top-level category after another one when dropped on its bottom edge', () => {
    const move = vi.fn().mockReturnValue(null);
    useAppStore.setState({
      pluginCategories: [
        { id: 'tools', name: '工具', parent: null },
        { id: 'misc', name: '其它', parent: null },
        { id: 'extra', name: '额外', parent: null },
      ],
      pluginCategoryByPlugin: {},
      pluginCategoryOrder: {},
      plugins: [],
      movePluginCategoryNode: move,
    });

    render(<Harness />);
    const source = screen.getByTestId('cat-extra');
    const target = screen.getByTestId('cat-tools');
    setRectAt(source, 200);
    setRectAt(target, 0);

    // y=36 落在 tools 行下缘（75% 之后）→ 插到 tools 之后。
    dragAndDrop(source, target, 36);

    expect(move).toHaveBeenCalledWith({
      kind: 'category',
      id: 'extra',
      target: { kind: 'insert', parent: null, index: 1 },
    });
  });

  it('moves a top-level category before another one when dropped on its top edge', () => {
    const move = vi.fn().mockReturnValue(null);
    useAppStore.setState({
      pluginCategories: [
        { id: 'tools', name: '工具', parent: null },
        { id: 'misc', name: '其它', parent: null },
        { id: 'extra', name: '额外', parent: null },
      ],
      pluginCategoryByPlugin: {},
      pluginCategoryOrder: {},
      plugins: [],
      movePluginCategoryNode: move,
    });

    render(<Harness />);
    const source = screen.getByTestId('cat-extra');
    const target = screen.getByTestId('cat-misc');
    setRectAt(source, 200);
    setRectAt(target, 100);

    // y=104 落在 misc 行上缘 → 插到 misc 之前（下标 1）。
    dragAndDrop(source, target, 104);

    expect(move).toHaveBeenCalledWith({
      kind: 'category',
      id: 'extra',
      target: { kind: 'insert', parent: null, index: 1 },
    });
  });

  it('keeps "into" semantics in the middle of a top-level category row', () => {
    const move = vi.fn().mockReturnValue(null);
    useAppStore.setState({
      pluginCategories: [
        { id: 'tools', name: '工具', parent: null },
        { id: 'misc', name: '其它', parent: null },
      ],
      pluginCategoryByPlugin: {},
      pluginCategoryOrder: {},
      plugins: [],
      movePluginCategoryNode: move,
    });

    render(<Harness />);
    const source = screen.getByTestId('cat-misc');
    const target = screen.getByTestId('cat-tools');
    setRectAt(source, 200);
    setRectAt(target, 0);

    dragAndDrop(source, target, 20);

    expect(move).toHaveBeenCalledWith({
      kind: 'category',
      id: 'misc',
      target: { kind: 'into', categoryId: 'tools' },
    });
  });
});
