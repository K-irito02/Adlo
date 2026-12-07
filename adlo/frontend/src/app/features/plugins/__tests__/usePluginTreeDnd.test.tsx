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

/** 指定纵向位置的 rect：用于构造「两行之间的缝隙」。 */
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
    // 同级序列是混合键（`category:` / `plugin:`）。若只写裸插件 id，`siblingKeysFor`
    // 会把它当成失效键剔除、下标恒退化为 0，测试就测不到真实路径。
    pluginCategoryOrder: { tools: ['plugin:a', 'plugin:b'] },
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
      {
        id: 'b',
        name: 'B',
        version: '1.0.0',
        status: 'disabled',
        consented: false,
        builtin: false,
        grants: [],
        capabilities: [],
        origins: [],
        panelEntry: 'panel/index.html',
        icon: null,
        installDir: '/plugins/b',
        installedAt: '2026-12-03T00:00:00Z',
      },
    ],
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

  it('drags a category onto the gap between two rows and inserts there', () => {
    // 回归（用户反馈）：拖到「插件 / 其它目录」之间时，缝隙此前命中段包装 →
    // 被判成「放入整个分类」，插入触发不了。现在按最近行判定插入。
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);

    render(<Harness />);
    const source = screen.getByTestId('plugin-a');
    const above = screen.getByTestId('cat-tools');
    const below = screen.getByTestId('cat-misc');
    // 给两行真实 rect：above 在 0–40，below 在 46–86，中间 40–46 是真实缝隙。
    setRectAt(above, 0, 40);
    setRectAt(below, 46, 40);
    setRectAt(source, 200, 40);

    // 树容器本身（行间缝隙）：光标落在两行之间的空白，不属于任何行。
    const gap = screen.getByTestId('root');
    withElementFromPoint(gap, () => {
      fireEvent.pointerDown(source, { button: 0, clientX: 0, clientY: 200, pointerId: 1 });
      fireEvent.pointerMove(window, { clientX: 0, clientY: 43, pointerId: 1 });
      fireEvent.pointerUp(window, { clientX: 0, clientY: 43, pointerId: 1 });
    });

    // 必须落到相邻行所在的这一级，且是插入而不是放入/恢复顶层。
    expect(move).toHaveBeenCalledTimes(1);
    const arg = move.mock.calls[0][0];
    expect(arg.kind).toBe('plugin');
    expect(arg.target.kind).toBe('insert');
    // 目标分类是插件 a 的归属（tools）。
    expect(arg.target.categoryId).toBe('tools');
  });

  it('treats the middle of a row as "into" and only the edges as insert', () => {
    // 用户要求与文件面板 / 浏览器面板同一触发点：拖到行上=放入，拖到行与行之间=插入。
    // 行高 40px：y=20 落在中间 50%（10..30）→ 放入。
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);

    render(<Harness />);
    const source = screen.getByTestId('cat-misc');
    setRect(source);
    const target = screen.getByTestId('cat-tools');
    setRect(target, 40);

    moveTo(source, target, 20);
    dropAt(target, 20);

    expect(move).toHaveBeenCalledWith({
      kind: 'category',
      id: 'misc',
      target: { kind: 'into', categoryId: 'tools' },
    });
  });

  it('inserts when the pointer is at the top edge of a category row', () => {
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);

    render(<Harness />);
    const source = screen.getByTestId('cat-misc');
    setRect(source);
    const target = screen.getByTestId('cat-tools');
    setRect(target, 40);

    // 40px 行高：y=8 落在上 25%（≤10）→ 插入而不是放入。
    moveTo(source, target, 8);
    dropAt(target, 8);

    expect(move).toHaveBeenCalledWith({
      kind: 'category',
      id: 'misc',
      target: { kind: 'insert', parent: null, index: 0 },
    });
  });

  it('rejects a drop on the middle of a plugin row (no "into plugin" semantics)', () => {
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);

    render(<Harness />);
    const source = screen.getByTestId('cat-misc');
    setRect(source);
    const target = screen.getByTestId('plugin-a');
    setRect(target, 40);

    moveTo(source, target, 20);
    dropAt(target, 20);

    expect(move).not.toHaveBeenCalled();
  });

  it('rejects dropping a category onto a plugin row inside itself', () => {
    // 回归（用户反馈）：把分类 A 拖到 A 内部某个插件行的上下缘，原先会画出合法
    // 插入线，但 store 的 `category-into-self` 静默拒绝 → 「有落点、顺序不变」。
    const move = vi.fn().mockReturnValue(null);
    seedStore(move);

    render(<Harness />);
    const source = screen.getByTestId('cat-tools');
    const target = screen.getByTestId('plugin-a');
    setRect(source);
    setRect(target);

    // 拖到插件行上缘（插入带）
    moveTo(source, target, 4);
    dropAt(target, 4);

    expect(move).not.toHaveBeenCalled();
  });

  it('rejects dropping a category onto the middle of itself or a descendant', () => {
    // 回归：中间带「放入」分支此前完全不校验环。把分类拖到自身 / 后代分类行的
    // 中央会亮「放入」高亮，松手被 store 拒绝 → 用户看到「有落点、没有变化」。
    const move = vi.fn().mockReturnValue(null);
    useAppStore.setState({
      pluginCategories: [
        { id: 'tools', name: '工具', parent: null },
        { id: 'sub', name: '子目录', parent: 'tools' },
        { id: 'misc', name: '其它', parent: null },
      ],
      pluginCategoryByPlugin: {},
      pluginCategoryOrder: {},
      plugins: [],
      movePluginCategoryNode: move,
    });

    render(<Harness />);
    const target = screen.getByTestId('cat-tools');
    setRect(target);

    // ① 拖到自己身上（中间带）
    {
      const source = screen.getByTestId('cat-tools');
      setRect(source);
      moveTo(source, target, 20);
      dropAt(target, 20);
    }
    // ② 拖到后代分类上（中间带）——本例后代是 sub，用同一行冒充后代层级
    {
      const source = screen.getByTestId('cat-tools');
      const child = screen.getByTestId('cat-misc');
      // misc 是顶层；这里把 target 换成 sub 的标记以保证语义正确。
      child.setAttribute('data-plugin-dnd', 'category:sub');
      setRect(child);
      moveTo(source, child, 20);
      dropAt(child, 20);
      child.setAttribute('data-plugin-dnd', 'category:misc');
    }

    expect(move).not.toHaveBeenCalled();
  });

  it('keeps an invalid gap drop invalid instead of falling back to "restore to top"', () => {
    // 回归：缝隙兜底把「最近行」算成非法落点（环）后，旧实现会丢弃结果继续走到
    // 「树外空白」，把嵌套分类静默提升为顶层。现在必须原样保留 invalid。
    const move = vi.fn().mockReturnValue(null);
    useAppStore.setState({
      pluginCategories: [
        { id: 'tools', name: '工具', parent: null },
        { id: 'sub', name: '子目录', parent: 'tools' },
      ],
      pluginCategoryByPlugin: {},
      pluginCategoryOrder: { tools: ['category:sub'] },
      plugins: [],
      movePluginCategoryNode: move,
    });

    render(<Harness />);
    // 让 sub 这一行成为「最近行」，且 source 就是 sub 本身：算出的 insert 是环。
    const row = screen.getByTestId('cat-tools');
    row.setAttribute('data-plugin-dnd', 'category:sub');
    const source = row;
    const below = screen.getByTestId('cat-misc');
    // 构造真实缝隙：sub 行 100–140，misc 行 150–190，光标 145 落在两行之间。
    setRectAt(row, 100, 40);
    setRectAt(below, 150, 40);

    const gap = screen.getByTestId('root');
    withElementFromPoint(gap, () => {
      fireEvent.pointerDown(source, { button: 0, clientX: 0, clientY: 200, pointerId: 1 });
      fireEvent.pointerMove(window, { clientX: 0, clientY: 145, pointerId: 1 });
      fireEvent.pointerUp(window, { clientX: 0, clientY: 145, pointerId: 1 });
    });

    // 缝隙把 sub 解析成「插到 sub 的父级 tools 里」= 自我环，必须保持 invalid，
    // 不能回落成 new-root（把 sub 静默提升为顶层）。
    expect(move).not.toHaveBeenCalled();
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
