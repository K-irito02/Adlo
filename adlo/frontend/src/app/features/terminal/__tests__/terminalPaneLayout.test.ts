import { beforeEach, describe, expect, it } from 'vitest';
import {
  autoRectForIndex,
  collectTreePaneIds,
  computeGrid,
  defaultPaneLayout,
  deriveTreeRects,
  dragTreeDivider,
  equalizeTree,
  layoutRects,
  listTreeDividers,
  normalizePaneLayout,
  normalizePaneLayoutMap,
  reconcileTreeWithPaneIds,
  removeLeaves,
  splitLeaf,
  splitPaneRect,
  swapTreeLeaves,
  terminalPaneLayoutStore,
  type PaneRect,
  type SplitBranch,
  type SplitLeaf,
  type TerminalPaneLayout,
  type TerminalSplitNode,
} from '../terminalPaneLayout';

const rect = (x: number, y: number, w: number, h: number): PaneRect => ({ x, y, w, h });
const leaf = (paneId: string | null): SplitLeaf => ({ kind: 'leaf', paneId });
const row = (ratio: number, first: TerminalSplitNode, second: TerminalSplitNode): SplitBranch => ({
  kind: 'split',
  orientation: 'row',
  ratio,
  first,
  second,
});
const col = (ratio: number, first: TerminalSplitNode, second: TerminalSplitNode): SplitBranch => ({
  kind: 'split',
  orientation: 'column',
  ratio,
  first,
  second,
});

const equal = (
  tree: TerminalSplitNode | null,
  freeRects: Record<string, PaneRect> = {},
): TerminalPaneLayout => ({
  mode: 'equal',
  tree,
  freeRects,
});
const free = (
  tree: TerminalSplitNode | null,
  freeRects: Record<string, PaneRect>,
): TerminalPaneLayout => ({
  mode: 'free',
  tree,
  freeRects,
});

describe('terminal layout tree math', () => {
  beforeEach(() => {
    terminalPaneLayoutStore.apply({});
  });

  it('computeGrid keeps row-major cols×rows and autoRectForIndex tiles the old grid', () => {
    expect(computeGrid(1)).toEqual({ cols: 1, rows: 1 });
    expect(computeGrid(2)).toEqual({ cols: 2, rows: 1 });
    expect(computeGrid(3)).toEqual({ cols: 2, rows: 2 });
    expect(computeGrid(5)).toEqual({ cols: 3, rows: 2 });
    expect(autoRectForIndex(0, 4)).toEqual(rect(0, 0, 0.5, 0.5));
    expect(autoRectForIndex(3, 4)).toEqual(rect(0.5, 0.5, 0.5, 0.5));
    expect(autoRectForIndex(2, 3)).toEqual(rect(0, 0.5, 0.5, 0.5));
  });

  it('defaultPaneLayout builds an auto-grid tree that keeps the old last-row gap as a null leaf', () => {
    const layout = defaultPaneLayout(['a', 'b', 'c']);
    expect(layout.mode).toBe('equal');
    expect(layout.freeRects).toEqual({});
    expect(layout.tree).toEqual(
      col(0.5, row(0.5, leaf('a'), leaf('b')), row(0.5, leaf('c'), leaf(null))),
    );
    expect(collectTreePaneIds(layout.tree)).toEqual(['a', 'b', 'c']);
    expect(layoutRects(layout, ['a', 'b', 'c'])).toEqual({
      a: rect(0, 0, 0.5, 0.5),
      b: rect(0.5, 0, 0.5, 0.5),
      c: rect(0, 0.5, 0.5, 0.5),
    });
    expect(defaultPaneLayout([])).toEqual({ mode: 'equal', tree: null, freeRects: {} });
  });

  it('deriveTreeRects derives non-uniform geometry from ratios and orientations', () => {
    const tree = row(0.52, leaf('a'), col(0.56, leaf('b'), leaf('c')));
    expect(deriveTreeRects(tree)).toEqual({
      a: rect(0, 0, 0.52, 1),
      b: rect(0.52, 0, 0.48, 0.56),
      c: rect(0.52, 0.56, 0.48, 0.44),
    });
  });

  it('listTreeDividers emits one segment per split node with node paths and region coverage', () => {
    const tree = row(0.6, leaf('a'), col(0.4, leaf('b'), leaf('c')));
    expect(listTreeDividers(tree)).toEqual([
      {
        id: 'd-r',
        path: 'r',
        orientation: 'vertical',
        position: 0.6,
        start: 0,
        end: 1,
      },
      {
        id: 'd-r.1',
        path: 'r.1',
        orientation: 'horizontal',
        position: 0.4,
        start: 0.6,
        end: 1,
      },
    ]);
    expect(listTreeDividers(leaf('a'))).toEqual([]);
    expect(listTreeDividers(null)).toEqual([]);
  });
});

describe('four-way split geometry & tree split', () => {
  it('splitPaneRect splits the active rect in all four directions and enforces minimum half size', () => {
    const base = rect(0.5, 0, 0.5, 1);
    expect(splitPaneRect(base, 'right')).toEqual({
      existing: rect(0.5, 0, 0.25, 1),
      added: rect(0.75, 0, 0.25, 1),
    });
    expect(splitPaneRect(base, 'left')).toEqual({
      existing: rect(0.75, 0, 0.25, 1),
      added: rect(0.5, 0, 0.25, 1),
    });
    expect(splitPaneRect(base, 'down')).toEqual({
      existing: rect(0.5, 0, 0.5, 0.5),
      added: rect(0.5, 0.5, 0.5, 0.5),
    });
    expect(splitPaneRect(base, 'up')).toEqual({
      existing: rect(0.5, 0.5, 0.5, 0.5),
      added: rect(0.5, 0, 0.5, 0.5),
    });
    expect(splitPaneRect(rect(0, 0, 0.24, 1), 'right')).toBeNull();
    expect(splitPaneRect(rect(0, 0, 1, 0.22), 'down')).toBeNull();
    expect(splitPaneRect(rect(0, 0, 0.28, 1), 'left')).not.toBeNull();
  });

  it('splitLeaf replaces the target leaf with a 0.5-ratio split honoring first/second order', () => {
    expect(splitLeaf(leaf('a'), 'a', 'b', 'right')).toEqual(row(0.5, leaf('a'), leaf('b')));
    expect(splitLeaf(leaf('a'), 'a', 'b', 'left')).toEqual(row(0.5, leaf('b'), leaf('a')));
    expect(splitLeaf(leaf('a'), 'a', 'b', 'down')).toEqual(col(0.5, leaf('a'), leaf('b')));
    expect(splitLeaf(leaf('a'), 'a', 'b', 'up')).toEqual(col(0.5, leaf('b'), leaf('a')));
    expect(splitLeaf(leaf('a'), 'missing', 'b', 'right')).toBeNull();
    expect(splitLeaf(leaf('a'), 'a', 'a', 'right')).toBeNull();
    expect(splitLeaf(row(0.4, leaf('a'), leaf('b')), 'a', 'b', 'right')).toBeNull();
  });

  it('splitLeaf / splitPaneRect produce the expected nested geometry (right then down)', () => {
    let tree: TerminalSplitNode | null = leaf('a');
    tree = splitLeaf(tree, 'a', 'b', 'right');
    tree = splitLeaf(tree, 'b', 'c', 'down');
    expect(deriveTreeRects(tree)).toEqual({
      a: rect(0, 0, 0.5, 1),
      b: rect(0.5, 0, 0.5, 0.5),
      c: rect(0.5, 0.5, 0.5, 0.5),
    });
  });

  it('swapTreeLeaves exchanges pane identities (positions swap) and ignores missing/same ids', () => {
    const tree = row(0.52, leaf('a'), col(0.56, leaf('b'), leaf('c')));
    const swapped = swapTreeLeaves(tree, 'a', 'c');
    expect(deriveTreeRects(swapped)).toEqual({
      a: rect(0.52, 0.56, 0.48, 0.44),
      b: rect(0.52, 0, 0.48, 0.56),
      c: rect(0, 0, 0.52, 1),
    });
    expect(swapTreeLeaves(tree, 'a', 'a')).toBe(tree);
    expect(swapTreeLeaves(tree, 'a', 'missing')).toBe(tree);
  });

  it('removeLeaves removes the target and collapses its parent to the sibling', () => {
    const tree = row(0.52, leaf('a'), col(0.56, leaf('b'), leaf('c')));
    expect(removeLeaves(tree, new Set(['b']))).toEqual(row(0.52, leaf('a'), leaf('c')));
    expect(removeLeaves(tree, new Set(['a']))).toEqual(col(0.56, leaf('b'), leaf('c')));
    expect(removeLeaves(tree, new Set(['a', 'b', 'c']))).toBeNull();
    // null 占位叶不属于任何 paneId，不被删除
    const withGap = col(0.5, leaf('a'), leaf(null));
    expect(removeLeaves(withGap, new Set(['a']))).toEqual(leaf(null));
  });

  it('reconcileTreeWithPaneIds prunes removed panes, fills null slots first, then splits an anchor', () => {
    const withGap = col(0.5, leaf('a'), leaf(null));
    // 缺失的新窗格优先填 null 占位
    expect(reconcileTreeWithPaneIds(withGap, ['a', 'b'])).toEqual(col(0.5, leaf('a'), leaf('b')));
    // 无占位叶时在最左锚点右侧分出 0.5（逐个补入）
    const grown = reconcileTreeWithPaneIds(row(0.4, leaf('a'), leaf('b')), ['a', 'b', 'c', 'd']);
    expect(collectTreePaneIds(grown).sort()).toEqual(['a', 'b', 'c', 'd']);
    expect(grown).toEqual(row(0.4, row(0.5, row(0.5, leaf('a'), leaf('d')), leaf('c')), leaf('b')));
    // 剪掉已不再属于当前标签的窗格
    expect(reconcileTreeWithPaneIds(row(0.4, leaf('a'), leaf('gone')), ['a', 'b'])).toEqual(
      row(0.5, leaf('a'), leaf('b')),
    );
    expect(reconcileTreeWithPaneIds(null, ['a'])).toEqual(leaf('a'));
  });
});

describe('equalizeTree & divider dragging', () => {
  it('equalizeTree preserves topology/orientations and sets every split ratio to 0.5', () => {
    // Image 6 → Image 7 场景：A 在上，B/C 在下左右（比例不均）
    const uneven = col(0.3, leaf('a'), row(0.68, leaf('b'), leaf('c')));
    const even = equalizeTree(uneven);
    expect(even).toEqual(col(0.5, leaf('a'), row(0.5, leaf('b'), leaf('c'))));
    expect(deriveTreeRects(even)).toEqual({
      a: rect(0, 0, 1, 0.5),
      b: rect(0, 0.5, 0.5, 0.5),
      c: rect(0.5, 0.5, 0.5, 0.5),
    });
    // 3 窗格 L 形（旧版自动网格含 null 占位）保持 L 形与空位
    const lShape = col(0.3, row(0.7, leaf('a'), leaf('b')), row(0.5, leaf('c'), leaf(null)));
    expect(deriveTreeRects(equalizeTree(lShape))).toEqual({
      a: rect(0, 0, 0.5, 0.5),
      b: rect(0.5, 0, 0.5, 0.5),
      c: rect(0, 0.5, 0.5, 0.5),
    });
    expect(equalizeTree(null)).toBeNull();
  });

  it('dragTreeDivider updates only the targeted node ratio and reports applied pixel delta', () => {
    const tree = row(0.52, leaf('a'), col(0.56, leaf('b'), leaf('c')));
    const rootDrag = dragTreeDivider(tree, 'r', 80, 1000, 500, 0.2, 0.2);
    expect(rootDrag?.deltaPx).toBeCloseTo(80);
    expect(rootDrag?.tree).toEqual(row(0.6, leaf('a'), col(0.56, leaf('b'), leaf('c'))));
    expect(deriveTreeRects(rootDrag!.tree)).toEqual({
      a: rect(0, 0, 0.6, 1),
      b: rect(0.6, 0, 0.4, 0.56),
      c: rect(0.6, 0.56, 0.4, 0.44),
    });

    const childDrag = dragTreeDivider(tree, 'r.1', 20, 1000, 500, 0.2, 0.2);
    // 子节点区域高度 = 1 * 500px；+20px = ratio + 0.04
    expect(childDrag?.deltaPx).toBeCloseTo(20);
    expect(childDrag?.tree).toEqual(row(0.52, leaf('a'), col(0.6, leaf('b'), leaf('c'))));
    expect(deriveTreeRects(childDrag!.tree).b).toEqual(rect(0.52, 0, 0.48, 0.6));
  });

  it('dragTreeDivider clamps so both sides keep the minimum pane size', () => {
    const tree = row(0.5, leaf('a'), leaf('b'));
    const right = dragTreeDivider(tree, 'r', 1000, 1000, 500, 0.25, 0.2);
    expect((right?.tree as SplitBranch).ratio).toBeCloseTo(0.75);
    expect(right?.deltaPx).toBeCloseTo(250);
    const left = dragTreeDivider(tree, 'r', -1000, 1000, 500, 0.25, 0.2);
    expect((left?.tree as SplitBranch).ratio).toBeCloseTo(0.25);
    expect(left?.deltaPx).toBeCloseTo(-250);
    // 两侧都需要的下限之和超过 1 时无法移动：保持原树、位移 0（不把已偏小的窗格再压小）
    const blocked = dragTreeDivider(tree, 'r', 10, 1000, 500, 0.6, 0.2);
    expect(blocked?.tree).toBe(tree);
    expect(blocked?.deltaPx).toBe(0);
  });

  it('dragTreeDivider triggers no movement on leaf/invalid paths and returns zero delta for tiny moves', () => {
    const tree = row(0.5, leaf('a'), leaf('b'));
    expect(dragTreeDivider(tree, 'r.0', 50, 1000, 500, 0.2, 0.2)).toBeNull();
    expect(dragTreeDivider(tree, 'bad', 50, 1000, 500, 0.2, 0.2)).toBeNull();
    const tiny = dragTreeDivider(tree, 'r', 0.0001, 1000, 500, 0.2, 0.2);
    expect(tiny?.deltaPx).toBeCloseTo(0);
    expect(tiny?.tree).toBe(tree);
  });

  it('dragTreeDivider keeps ratio strictly inside (0,1) when one side is a null placeholder leaf', () => {
    const ids = ['a', 'b', 'c'];
    const base = defaultPaneLayout(ids);
    const moved = dragTreeDivider(base.tree, 'r.1', 5000, 1000, 600, 0.25, 0.2);
    expect(moved).not.toBeNull();
    const child = (moved!.tree as SplitBranch).second as SplitBranch;
    expect(child.ratio).toBeGreaterThan(0.99);
    expect(child.ratio).toBeLessThan(1);
    // 落盘后重新读取/归一化仍保留原树与比例，不回退自动网格
    const normalized = normalizePaneLayout(
      { mode: 'equal', tree: moved!.tree, freeRects: {} },
      ids,
    );
    expect(normalized.tree).toEqual(moved!.tree);
    expect((normalized.tree as SplitBranch).second).toEqual(child);
  });
});

describe('normalizePaneLayout (legacy migration & repair)', () => {
  it('migrates legacy equal grid fractions into a grid tree with exact fractions and last-row gap', () => {
    const legacy = {
      mode: 'equal',
      colFractions: [0.3, 0.7],
      rowFractions: [0.4, 0.6],
      rects: {},
    };
    const layout = normalizePaneLayout(legacy, ['a', 'b', 'c']);
    expect(layout.mode).toBe('equal');
    expect(layout.freeRects).toEqual({});
    expect(layout.legacyColFractions).toBeUndefined();
    expect(layoutRects(layout, ['a', 'b', 'c'])).toEqual({
      a: rect(0, 0, 0.3, 0.4),
      b: rect(0.3, 0, 0.7, 0.4),
      c: rect(0, 0.4, 0.3, 0.6),
    });
    // 布局树保留原网格的行列结构与末行空位；均分后仍是同一拓扑
    expect(layout.tree).toEqual(
      col(0.4, row(0.3, leaf('a'), leaf('b')), row(0.3, leaf('c'), leaf(null))),
    );
    expect(deriveTreeRects(equalizeTree(layout.tree))).toEqual({
      a: rect(0, 0, 0.5, 0.5),
      b: rect(0.5, 0, 0.5, 0.5),
      c: rect(0, 0.5, 0.5, 0.5),
    });
  });

  it('migrates legacy free layout: keeps freeRects and builds the equal tree from legacy fractions', () => {
    const legacy = {
      mode: 'free',
      colFractions: [0.3, 0.7],
      rowFractions: [1],
      rects: { a: { x: 0.2, y: 0.3, w: 0.4, h: 0.4 } },
    };
    const map = normalizePaneLayoutMap({ legacyTab: legacy });
    const layout = normalizePaneLayout(map?.legacyTab, ['a', 'b']);
    expect(layout.mode).toBe('free');
    expect(layout.freeRects).toEqual({
      a: rect(0.2, 0.3, 0.4, 0.4),
      b: autoRectForIndex(1, 2),
    });
    expect(layoutRects(layout, ['a', 'b'])).toEqual(layout.freeRects);
    // 原本均分模式布局（legacy fractions）保存在 tree 中；切回均分会回到它
    expect(deriveTreeRects(layout.tree)).toEqual({
      a: rect(0, 0, 0.3, 1),
      b: rect(0.3, 0, 0.7, 1),
    });
  });

  it('accepts new-format tree/freeRects and falls back to auto tree for bad input', () => {
    const tree = row(0.4, leaf('a'), leaf('b'));
    expect(
      normalizePaneLayout({ mode: 'equal', tree, freeRects: { stale: rect(0, 0, 1, 1) } }, [
        'a',
        'b',
      ]),
    ).toEqual({ mode: 'equal', tree, freeRects: {} });
    expect(normalizePaneLayout({ mode: 'equal', tree: 'bad', freeRects: {} }, ['a', 'b'])).toEqual(
      defaultPaneLayout(['a', 'b']),
    );
    expect(normalizePaneLayout('nope', ['a', 'b'])).toEqual(defaultPaneLayout(['a', 'b']));
    // 无 tree/freeRects 的 rect-only 条目不再被当作布局接受
    expect(
      normalizePaneLayoutMap({ rectOnly: { mode: 'free', rects: { a: rect(0, 0, 1, 1) } } }),
    ).toEqual({});
  });

  it('normalizePaneLayoutMap keeps old/new entries and drops malformed legacy fractions', () => {
    const tree = row(0.5, leaf('a'), leaf('b'));
    const map = normalizePaneLayoutMap({
      old: { mode: 'equal', colFractions: [0.3, 0.7], rowFractions: [1], rects: {} },
      oldFree: {
        mode: 'free',
        colFractions: [1],
        rowFractions: [1],
        rects: { a: { x: 0.1, y: 0.2, w: 0.3, h: 0.4 } },
      },
      bad: { mode: 'equal', colFractions: [-1, 1], rowFractions: [1], rects: {} },
      fresh: { mode: 'equal', tree, freeRects: {} },
      nope: 42,
    });
    expect(Object.keys(map ?? {})).toEqual(['old', 'oldFree', 'fresh']);
    expect(map?.old.legacyColFractions).toEqual([0.3, 0.7]);
    expect(normalizePaneLayout(map?.old, ['a', 'b']).tree).toEqual(row(0.3, leaf('a'), leaf('b')));
    expect(map?.fresh).toEqual({ mode: 'equal', tree, freeRects: {} });
    expect(normalizePaneLayoutMap('nope')).toBeUndefined();
    expect(normalizePaneLayoutMap(null)).toBeUndefined();
    expect(normalizePaneLayoutMap([])).toBeUndefined();
  });
});

describe('layoutRects & store', () => {
  it('layoutRects picks derived tree rects in equal mode and freeRects with fallback in free mode', () => {
    const tree = row(0.5, leaf('a'), leaf('b'));
    expect(layoutRects(equal(tree), ['a', 'b'])).toEqual({
      a: rect(0, 0, 0.5, 1),
      b: rect(0.5, 0, 0.5, 1),
    });
    expect(layoutRects(equal(null), ['a', 'b'])).toEqual({
      a: autoRectForIndex(0, 2),
      b: autoRectForIndex(1, 2),
    });
    expect(layoutRects(free(tree, { a: rect(0.1, 0.1, 0.3, 0.3) }), ['a', 'b'])).toEqual({
      a: rect(0.1, 0.1, 0.3, 0.3),
      b: autoRectForIndex(1, 2),
    });
  });

  it('saves and loads layouts per tab', () => {
    const layout = defaultPaneLayout(['a', 'b']);
    terminalPaneLayoutStore.saveForTab('terminal-1', layout);
    expect(terminalPaneLayoutStore.loadForTab('terminal-1')).toEqual(layout);
    expect(terminalPaneLayoutStore.loadForTab(undefined)).toBeUndefined();
    expect(terminalPaneLayoutStore.loadAll()).toEqual({ 'terminal-1': layout });
  });

  it('treats constructor / __proto__ pane ids and tab ids as own record keys', () => {
    const ids = ['constructor', '__proto__'];
    const derived = deriveTreeRects(defaultPaneLayout(ids).tree);
    expect(Object.hasOwn(derived, 'constructor')).toBe(true);
    expect(derived['constructor']).toEqual(rect(0, 0, 0.5, 1));
    expect(Object.hasOwn(derived, '__proto__')).toBe(true);
    expect(derived['__proto__']).toEqual(rect(0.5, 0, 0.5, 1));
    expect(Object.getPrototypeOf(derived)).toBe(Object.prototype);

    const fallback = layoutRects(equal(leaf('x')), ['x', 'constructor', '__proto__']);
    expect(Object.hasOwn(fallback, 'constructor')).toBe(true);
    expect(fallback['constructor']).toEqual(autoRectForIndex(1, 3));
    expect(fallback['__proto__']).toEqual(autoRectForIndex(2, 3));

    const rawLayout = JSON.parse(
      '{"mode":"free","tree":{"kind":"split","orientation":"row","ratio":0.5,"first":{"kind":"leaf","paneId":"constructor"},"second":{"kind":"leaf","paneId":"__proto__"}},"freeRects":{"__proto__":{"x":0.1,"y":0.2,"w":0.3,"h":0.4},"constructor":{"x":0.5,"y":0.5,"w":0.5,"h":0.5}}}',
    );
    const normalized = normalizePaneLayout(rawLayout, ids);
    expect(Object.hasOwn(normalized.freeRects, '__proto__')).toBe(true);
    expect(normalized.freeRects['__proto__']).toEqual(rect(0.1, 0.2, 0.3, 0.4));
    expect(normalized.freeRects['constructor']).toEqual(rect(0.5, 0.5, 0.5, 0.5));
    expect(Object.getPrototypeOf(normalized.freeRects)).toBe(Object.prototype);

    const rawMap = JSON.parse(
      '{"__proto__":{"mode":"equal","tree":{"kind":"leaf","paneId":"a"},"freeRects":{}}}',
    );
    const map = normalizePaneLayoutMap(rawMap);
    expect(Object.hasOwn(map!, '__proto__')).toBe(true);
    expect(map!['__proto__'].tree).toEqual(leaf('a'));

    expect(terminalPaneLayoutStore.loadForTab('constructor')).toBeUndefined();
    expect(terminalPaneLayoutStore.loadForTab('__proto__')).toBeUndefined();
    const saved = equal(leaf('__proto__'));
    terminalPaneLayoutStore.saveForTab('__proto__', saved);
    expect(terminalPaneLayoutStore.loadForTab('__proto__')).toEqual(saved);
    expect(Object.hasOwn(terminalPaneLayoutStore.loadAll(), '__proto__')).toBe(true);
  });
});
