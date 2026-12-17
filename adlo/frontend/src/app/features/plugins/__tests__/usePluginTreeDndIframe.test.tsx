import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { useAppStore } from '@stores/slicedStore';
import { usePluginTreeDnd } from '../usePluginTreeDnd';

function Harness() {
  const dnd = usePluginTreeDnd();
  return (
    <>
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
      </div>
      {/* 主内容区的插件界面：真实布局里在导航树之外，是独立文档的 sandbox iframe。 */}
      <iframe title="插件界面" data-testid="plugin-surface" />
    </>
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

/** jsdom 没有 `elementFromPoint`：默认返回 body，避免未显式桩定时抛异常。 */
function stubDefaultElementFromPoint(): void {
  const doc = document as ElementFromPointDocument;
  if (typeof doc.elementFromPoint !== 'function') {
    doc.elementFromPoint = () => document.body;
  }
}

function seedStore(move: ReturnType<typeof vi.fn>) {
  useAppStore.setState({
    pluginCategories: [
      { id: 'tools', name: '工具', parent: null },
      { id: 'misc', name: '其它', parent: 'tools' },
    ],
    pluginCategoryByPlugin: {},
    pluginCategoryOrder: {},
    plugins: [],
    movePluginCategoryNode: move,
  });
}

describe('usePluginTreeDnd iframe integration', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    stubDefaultElementFromPoint();
  });

  it('ignores a drop that lands on the plugin surface iframe', () => {
    // 拖到树外（主内容区插件界面 iframe）不做改动、不画落点；嵌套分类不能被恢复成顶层。
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);
    render(<Harness />);
    const source = screen.getByTestId('cat-misc');
    setRect(source);
    const surface = screen.getByTestId('plugin-surface');

    withElementFromPoint(surface, () => {
      fireEvent.pointerDown(source, { button: 0, clientX: 0, clientY: 0, pointerId: 1 });
      fireEvent.pointerMove(window, { clientX: 0, clientY: 12, pointerId: 1 });
      fireEvent.pointerUp(window, { clientX: 0, clientY: 12, pointerId: 1 });
    });

    expect(move).not.toHaveBeenCalled();
    expect(document.querySelector('.adl-browser-dnd-lift')).toBeNull();
    expect(document.body.classList.contains('adl-plugin-dnd-dragging')).toBe(false);
  });

  it('captures the pointer so the lifted copy keeps following over the iframe', () => {
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);
    render(<Harness />);
    const source = screen.getByTestId('cat-misc');
    setRect(source);
    const capture = vi.fn();
    source.setPointerCapture = capture;
    const surface = screen.getByTestId('plugin-surface');

    withElementFromPoint(surface, () => {
      fireEvent.pointerDown(source, { button: 0, clientX: 0, clientY: 0, pointerId: 7 });
      fireEvent.pointerMove(window, { clientX: 0, clientY: 12, pointerId: 7 });
    });

    expect(capture).toHaveBeenCalledWith(7);
    expect(document.querySelector('.adl-browser-dnd-lift')).not.toBeNull();
  });
});
