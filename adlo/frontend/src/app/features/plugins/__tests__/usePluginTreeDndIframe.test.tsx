import { describe, expect, it, vi, beforeEach } from 'vitest';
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
      { id: 'misc', name: '其它', parent: null },
    ],
    pluginCategoryByPlugin: { a: 'tools' },
    pluginCategoryOrder: { tools: ['plugin:a'] },
    plugins: [
      {
        id: 'a',
        name: 'A',
        version: '1.0.0',
        status: 'disabled',
        consented: false,
        builtin: false,
        grants: [],
        capabilities: [],
        origins: [],
        panelEntry: 'panel/index.html',
        icon: null,
        installDir: '/plugins/a',
        installedAt: '2026-12-03T00:00:00Z',
      },
    ],
    movePluginCategoryNode: move,
  });
}

describe('usePluginTreeDnd', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    stubDefaultElementFromPoint();
  });

  it('ignores a drop that lands on the plugin surface iframe', () => {
    // 回归（用户反馈 2026-12-08）：从「插件目录」把分类拖到主内容区的插件界面
    // （sandbox iframe）上方时，旧实现按「树外空白」把它恢复成顶层目录，副本也
    // 因为宿主收不到 iframe 内的指针事件而卡住。语义改为「拖到插件界面 = 忽略」。
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);
    // misc 是 tools 下的嵌套分类：拖出若仍按「恢复顶层」处理，会把它静默提升，
    // 正是这次要避免的副作用。
    useAppStore.setState({
      pluginCategories: [
        { id: 'tools', name: '工具', parent: null },
        { id: 'misc', name: '子目录', parent: 'tools' },
      ],
      pluginCategoryByPlugin: {},
      pluginCategoryOrder: {},
      movePluginCategoryNode: move,
    });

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
    // iframe 是独立文档：不设指针捕获时宿主文档收不到 pointermove/pointerup，
    // 副本停在边界、松手也不收尾。文件树 / 书签树都设了捕获，插件树此前漏了。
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
    // 副本存在且随指针移动（over iframe 仍然可见）。
    expect(document.querySelector('.adl-browser-dnd-lift')).not.toBeNull();
  });
});
