import { describe, expect, it, vi, beforeEach } from 'vitest';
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
      <div data-plugin-dnd="plugin:a" data-testid="plugin-a">
        A
      </div>
      <div data-plugin-dnd="plugin:b" data-testid="plugin-b">
        B
      </div>
      {dnd.indicator ? <div data-testid="indicator" /> : null}
    </div>
  );
}

function setRect(element: HTMLElement, height = 40): void {
  element.getBoundingClientRect = () =>
    ({
      top: 0,
      left: 0,
      right: 200,
      bottom: height,
      width: 200,
      height,
      x: 0,
      y: 0,
      toJSON: () => ({}),
    }) as DOMRect;
}

type ElementFromPointDocument = Document & {
  elementFromPoint?: (x: number, y: number) => Element | null;
};

function withElementFromPoint<T>(target: HTMLElement, run: () => T): T {
  const doc = document as ElementFromPointDocument;
  const original = doc.elementFromPoint;
  doc.elementFromPoint = () => target;
  try {
    return run();
  } finally {
    doc.elementFromPoint = original;
  }
}

function moveTo(source: HTMLElement, target: HTMLElement, clientY: number): void {
  withElementFromPoint(target, () => {
    fireEvent.pointerDown(source, { button: 0, clientX: 0, clientY: 0, pointerId: 1 });
    fireEvent.pointerMove(window, { clientX: 0, clientY, pointerId: 1 });
  });
}

function dropAt(target: HTMLElement, clientY: number): void {
  withElementFromPoint(target, () => {
    fireEvent.pointerUp(window, { clientX: 0, clientY, pointerId: 1 });
  });
}

function seedStore(move: ReturnType<typeof vi.fn>) {
  useAppStore.setState({
    pluginCategories: [
      { id: 'tools', name: '工具', parent: null },
      { id: 'misc', name: '其它', parent: null },
    ],
    pluginCategoryByPlugin: { a: 'tools', b: 'tools' },
    pluginCategoryOrder: { tools: ['a', 'b'] },
    plugins: [],
    movePluginCategoryNode: move,
  });
}

describe('usePluginTreeDnd', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  it('drags a plugin into a category head (middle zone) and commits "into"', () => {
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);

    render(<Harness />);
    const source = screen.getByTestId('plugin-a');
    const target = screen.getByTestId('cat-tools');
    setRect(source);
    setRect(target);

    moveTo(source, target, 20); // 中段 → 放入分类
    dropAt(target, 20);

    expect(move).toHaveBeenCalledWith({
      kind: 'plugin',
      id: 'a',
      target: { kind: 'into', categoryId: 'tools' },
    });
    expect(document.querySelector('.adl-plugin-dnd-indicator')).toBeNull();
  });

  it('drags a plugin onto another plugin to reorder within its category', () => {
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);

    render(<Harness />);
    const source = screen.getByTestId('plugin-b');
    const target = screen.getByTestId('plugin-a');
    setRect(source);
    setRect(target);

    moveTo(source, target, 5); // 上缘 → 插到 a 之前
    dropAt(target, 5);

    expect(move).toHaveBeenCalledWith({
      kind: 'plugin',
      id: 'b',
      target: { kind: 'insert', categoryId: 'tools', index: 0 },
    });
  });

  it('does not commit when the pointer never exceeds the drag threshold', () => {
    const move = vi.fn();
    seedStore(move);

    render(<Harness />);
    const source = screen.getByTestId('plugin-a');
    fireEvent.pointerDown(source, { button: 0, clientX: 0, clientY: 0, pointerId: 1 });
    fireEvent.pointerUp(window, { clientX: 0, clientY: 0, pointerId: 1 });

    expect(move).not.toHaveBeenCalled();
  });

  it('nests a category into another category head', () => {
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);

    render(<Harness />);
    const source = screen.getByTestId('cat-misc');
    const target = screen.getByTestId('cat-tools');
    setRect(source);
    setRect(target);

    moveTo(source, target, 20);
    dropAt(target, 20);

    expect(move).toHaveBeenCalledWith({
      kind: 'category',
      id: 'misc',
      target: { kind: 'into', categoryId: 'tools' },
    });
  });

  it('promotes a nested category back to the top when dropped outside any row', () => {
    const move = vi.fn().mockReturnValue(null);
    useAppStore.setState({
      pluginCategories: [
        { id: 'tools', name: '工具', parent: null },
        { id: 'sub', name: '子目录', parent: 'tools' },
      ],
      pluginCategoryByPlugin: {},
      pluginCategoryOrder: {},
      plugins: [],
      movePluginCategoryNode: move,
    });

    render(<Harness />);
    const source = screen.getByTestId('cat-misc'); // 任意可拖行，语义以 payload 为准
    setRect(source);

    // 命中根容器（无 data-plugin-dnd）→ 视为树外空白。
    const outside = screen.getByTestId('root');
    withElementFromPoint(outside, () => {
      fireEvent.pointerDown(source, { button: 0, clientX: 0, clientY: 0, pointerId: 1 });
      fireEvent.pointerMove(window, { clientX: 0, clientY: 20, pointerId: 1 });
      fireEvent.pointerUp(window, { clientX: 0, clientY: 20, pointerId: 1 });
    });

    expect(move).toHaveBeenCalledWith({
      kind: 'category',
      id: 'misc',
      target: { kind: 'new-root', index: 1 },
    });
  });
});
