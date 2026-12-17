import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { useAppStore } from '@stores/slicedStore';
import type * as PluginDropResolverModule from '../pluginDropResolver';
import { resolvePluginDrop } from '../pluginDropResolver';
import { usePluginTreeDnd } from '../usePluginTreeDnd';

vi.mock('../pluginDropResolver', async (importOriginal) => {
  const actual = await importOriginal<typeof PluginDropResolverModule>();
  return { ...actual, resolvePluginDrop: vi.fn(actual.resolvePluginDrop) };
});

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

function setRectAt(element: HTMLElement, top: number, height: number): void {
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

function pluginSummary(id: string) {
  return {
    id,
    name: id.toUpperCase(),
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

function seedStore(move: ReturnType<typeof vi.fn>) {
  useAppStore.setState({
    pluginCategories: [
      { id: 'tools', name: '工具', parent: null },
      { id: 'misc', name: '其它', parent: null },
    ],
    pluginCategoryByPlugin: { a: 'tools', b: 'tools' },
    pluginCategoryOrder: { tools: ['plugin:a', 'plugin:b'] },
    plugins: [pluginSummary('a'), pluginSummary('b')],
    movePluginCategoryNode: move,
  });
}

function drag(source: HTMLElement, target: HTMLElement, clientY: number): void {
  withElementFromPoint(target, () => {
    fireEvent.pointerDown(source, { button: 0, clientX: 0, clientY: 0, pointerId: 1 });
    fireEvent.pointerMove(window, { clientX: 0, clientY, pointerId: 1 });
    fireEvent.pointerUp(window, { clientX: 0, clientY, pointerId: 1 });
  });
}

describe('usePluginTreeDnd DOM adapter', () => {
  beforeEach(() => {
    vi.mocked(resolvePluginDrop).mockClear();
  });

  it('wires a category middle drop through the resolver, commits the move and cleans up', () => {
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);
    render(<Harness />);
    const source = screen.getByTestId('plugin-a');
    const target = screen.getByTestId('cat-tools');
    setRect(source);
    setRect(target, 40);

    withElementFromPoint(target, () => {
      fireEvent.pointerDown(source, { button: 0, clientX: 0, clientY: 0, pointerId: 1 });
      fireEvent.pointerMove(window, { clientX: 0, clientY: 20, pointerId: 1 });
    });
    expect(vi.mocked(resolvePluginDrop)).toHaveBeenCalled();
    expect(screen.getByTestId('indicator')).toBeInTheDocument();
    expect(document.body.classList.contains('adl-plugin-dnd-dragging')).toBe(true);

    withElementFromPoint(target, () => {
      fireEvent.pointerUp(window, { clientX: 0, clientY: 20, pointerId: 1 });
    });
    expect(move).toHaveBeenCalledWith({
      kind: 'plugin',
      id: 'a',
      target: { kind: 'into', categoryId: 'tools' },
    });
    expect(screen.queryByTestId('indicator')).toBeNull();
    expect(document.body.classList.contains('adl-plugin-dnd-dragging')).toBe(false);
    expect(document.body.classList.contains('adl-plugin-dnd-not-allowed')).toBe(false);
    expect(document.querySelector('.adl-browser-dnd-lift')).toBeNull();
  });

  it('treats 22.5% of a 40px row as insert band (25% threshold, not 20%)', () => {
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);
    render(<Harness />);
    const source = screen.getByTestId('cat-misc');
    const target = screen.getByTestId('cat-tools');
    setRect(source);
    setRect(target, 40);

    drag(source, target, 9);

    expect(vi.mocked(resolvePluginDrop).mock.calls[0]?.[3]).toBe('before');
    expect(move).toHaveBeenCalledWith({
      kind: 'category',
      id: 'misc',
      target: { kind: 'insert', parent: null, index: 0 },
    });
  });

  it('treats 75% of a 40px row as insert-after band', () => {
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);
    render(<Harness />);
    const source = screen.getByTestId('cat-misc');
    const target = screen.getByTestId('cat-tools');
    setRect(source);
    setRect(target, 40);

    drag(source, target, 30);

    expect(vi.mocked(resolvePluginDrop).mock.calls[0]?.[3]).toBe('after');
    expect(move).toHaveBeenCalledWith({
      kind: 'category',
      id: 'misc',
      target: { kind: 'insert', parent: null, index: 1 },
    });
  });

  it('falls back to the nearest measured row for a gap between rows', () => {
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);
    render(<Harness />);
    const source = screen.getByTestId('plugin-a');
    const above = screen.getByTestId('cat-tools');
    const below = screen.getByTestId('cat-misc');
    setRectAt(above, 0, 40);
    setRectAt(below, 46, 40);
    setRectAt(source, 200, 40);
    setRectAt(screen.getByTestId('plugin-b'), 300, 40);

    const root = screen.getByTestId('root');
    withElementFromPoint(root, () => {
      fireEvent.pointerDown(source, { button: 0, clientX: 0, clientY: 200, pointerId: 1 });
      fireEvent.pointerMove(window, { clientX: 0, clientY: 43, pointerId: 1 });
      fireEvent.pointerUp(window, { clientX: 0, clientY: 43, pointerId: 1 });
    });

    expect(move).toHaveBeenCalledWith({
      kind: 'plugin',
      id: 'a',
      target: { kind: 'insert', categoryId: 'tools', index: 1 },
    });
  });

  it('does not commit when the pointer never exceeds the drag threshold', () => {
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);
    render(<Harness />);
    const source = screen.getByTestId('plugin-a');
    const target = screen.getByTestId('cat-tools');
    setRect(source);
    setRect(target, 40);

    withElementFromPoint(target, () => {
      fireEvent.pointerDown(source, { button: 0, clientX: 0, clientY: 0, pointerId: 1 });
      fireEvent.pointerMove(window, { clientX: 0, clientY: 2, pointerId: 1 });
      fireEvent.pointerUp(window, { clientX: 0, clientY: 2, pointerId: 1 });
    });

    expect(vi.mocked(resolvePluginDrop)).not.toHaveBeenCalled();
    expect(move).not.toHaveBeenCalled();
  });

  it('cleans up ghost, indicator and body classes on pointer cancel', () => {
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);
    render(<Harness />);
    const source = screen.getByTestId('cat-misc');
    const target = screen.getByTestId('cat-tools');
    setRect(source);
    setRect(target, 40);

    withElementFromPoint(target, () => {
      fireEvent.pointerDown(source, { button: 0, clientX: 0, clientY: 0, pointerId: 1 });
      fireEvent.pointerMove(window, { clientX: 0, clientY: 20, pointerId: 1 });
    });
    expect(screen.getByTestId('indicator')).toBeInTheDocument();
    expect(document.querySelector('.adl-browser-dnd-lift')).not.toBeNull();

    fireEvent.pointerCancel(window, { pointerId: 1 });

    expect(move).not.toHaveBeenCalled();
    expect(screen.queryByTestId('indicator')).toBeNull();
    expect(document.querySelector('.adl-browser-dnd-lift')).toBeNull();
    expect(document.body.classList.contains('adl-plugin-dnd-dragging')).toBe(false);
    expect(document.body.classList.contains('adl-plugin-dnd-not-allowed')).toBe(false);
  });
});
