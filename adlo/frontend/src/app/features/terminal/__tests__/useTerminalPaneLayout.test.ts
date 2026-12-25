import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it } from 'vitest';
import { act, renderHook } from '@testing-library/react';
import type { RefObject } from 'react';
import { flushCrossSliceWrites } from '@stores/storageHelpers';
import {
  defaultPaneLayout,
  deriveTreeRects,
  layoutRects,
  listTreeDividers,
  terminalPaneLayoutStore,
  type SplitBranch,
  type SplitLeaf,
  type TerminalSplitNode,
} from '../terminalPaneLayout';
import { useTerminalPaneLayout, measureGridContent } from '../useTerminalPaneLayout';

if (typeof window.PointerEvent === 'undefined') {
  throw new Error('test-setup.ts should provide a global PointerEvent polyfill');
}

const RAF_ORIGINAL = globalThis.requestAnimationFrame;
const CAF_ORIGINAL = globalThis.cancelAnimationFrame;
let rafQueue = new Map<number, FrameRequestCallback>();
let rafSeq = 0;
function flushRaf() {
  const pending = [...rafQueue.values()];
  rafQueue.clear();
  for (const cb of pending) {
    cb(0);
  }
}
beforeAll(() => {
  globalThis.requestAnimationFrame = (cb: FrameRequestCallback) => {
    rafSeq += 1;
    rafQueue.set(rafSeq, cb);
    return rafSeq;
  };
  globalThis.cancelAnimationFrame = (id: number) => {
    rafQueue.delete(id);
  };
});
afterAll(() => {
  globalThis.requestAnimationFrame = RAF_ORIGINAL;
  globalThis.cancelAnimationFrame = CAF_ORIGINAL;
});
beforeEach(() => {
  localStorage.clear();
  terminalPaneLayoutStore.apply({});
  rafQueue = new Map();
  rafSeq = 0;
});
afterEach(() => {
  localStorage.clear();
});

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

/** 左 a 全高 + 右 b/c 上下：root row .52；右列 column .56。 */
const THREE_TREE = row(0.52, leaf('a'), col(0.56, leaf('b'), leaf('c')));

function makeContainer(paneIds: string[], width = 800, height = 600): HTMLDivElement {
  const container = document.createElement('div');
  container.className = 'adl-terminal-pane-grid';
  for (const id of paneIds) {
    const wrap = document.createElement('div');
    wrap.className = 'adl-terminal-pane';
    const pane = document.createElement('div');
    pane.className = 'adl-terminal-live';
    pane.dataset.paneId = id;
    wrap.appendChild(pane);
    container.appendChild(wrap);
  }
  container.getBoundingClientRect = () =>
    ({ width, height, left: 0, top: 0, right: width, bottom: height }) as DOMRect;
  return container;
}

interface InitialProps {
  activeTabId: string | undefined;
  paneIds: string[];
}
interface Harness {
  container: HTMLDivElement;
  rerender: (props: InitialProps) => void;
  unmount: () => void;
  current: () => ReturnType<typeof useTerminalPaneLayout>;
}
function renderLayout(initial: InitialProps & { container?: HTMLDivElement }): Harness {
  const container = initial.container ?? makeContainer(initial.paneIds);
  const containerRef = { current: container } as RefObject<HTMLDivElement | null>;
  const { result, rerender, unmount } = renderHook(
    (props: InitialProps) =>
      useTerminalPaneLayout({
        containerRef,
        activeTabId: props.activeTabId,
        paneIds: props.paneIds,
      }),
    { initialProps: { activeTabId: initial.activeTabId, paneIds: initial.paneIds } },
  );
  return {
    container,
    rerender: (props) => rerender(props),
    unmount: () => unmount(),
    current: () => result.current,
  };
}
function fakePointerDown(
  target: HTMLElement,
  point: { clientX: number; clientY: number },
  pointerId = 1,
): React.PointerEvent {
  return {
    preventDefault: () => {},
    currentTarget: target,
    pointerId,
    clientX: point.clientX,
    clientY: point.clientY,
  } as unknown as React.PointerEvent;
}
function dispatchPointer(
  target: HTMLElement,
  type: 'pointermove' | 'pointerup' | 'pointercancel',
  point: { clientX: number; clientY: number },
  pointerId = 1,
) {
  target.dispatchEvent(
    new PointerEvent(type, { pointerId, clientX: point.clientX, clientY: point.clientY }),
  );
}

describe('useTerminalPaneLayout loading & legacy migration', () => {
  it('defaults to auto grid tree keyed by paneIds when nothing stored', () => {
    const h = renderLayout({ activeTabId: 't-empty', paneIds: ['p0', 'p1'] });
    expect(h.current().layout).toEqual(defaultPaneLayout(['p0', 'p1']));
  });

  it('migrates legacy equal grid fractions into a grid tree and persists it', () => {
    terminalPaneLayoutStore.apply({
      't-legacy': {
        mode: 'equal',
        tree: null,
        freeRects: {},
        legacyColFractions: [0.3, 0.7],
        legacyRowFractions: [1],
      },
    });
    const h = renderLayout({ activeTabId: 't-legacy', paneIds: ['a', 'b'] });
    expect(h.current().layout).toEqual({
      mode: 'equal',
      tree: row(0.3, leaf('a'), leaf('b')),
      freeRects: {},
    });
    expect(layoutRects(h.current().layout, ['a', 'b'])).toEqual({
      a: { x: 0, y: 0, w: 0.3, h: 1 },
      b: { x: 0.3, y: 0, w: 0.7, h: 1 },
    });
    expect(terminalPaneLayoutStore.loadForTab('t-legacy')).toEqual(h.current().layout);
  });

  it('migrates legacy free layout: freeRects kept, tree built from legacy fractions, missing rect filled', () => {
    terminalPaneLayoutStore.apply({
      't-free': {
        mode: 'free',
        tree: null,
        freeRects: { a: { x: 0.1, y: 0.2, w: 0.3, h: 0.4 } },
        legacyColFractions: [0.3, 0.7],
        legacyRowFractions: [1],
      },
    });
    const h = renderLayout({ activeTabId: 't-free', paneIds: ['a', 'b'] });
    expect(h.current().layout).toEqual({
      mode: 'free',
      tree: row(0.3, leaf('a'), leaf('b')),
      freeRects: {
        a: { x: 0.1, y: 0.2, w: 0.3, h: 0.4 },
        b: { x: 0.5, y: 0, w: 0.5, h: 1 },
      },
    });
  });

  it('loads each tab independently and keeps free/tree from storage', () => {
    terminalPaneLayoutStore.apply({
      't-a': { mode: 'equal', tree: THREE_TREE, freeRects: {} },
      't-b': {
        mode: 'free',
        tree: leaf('x'),
        freeRects: { x: { x: 0.1, y: 0.1, w: 0.4, h: 0.4 } },
      },
    });
    const h = renderLayout({ activeTabId: 't-a', paneIds: ['a', 'b', 'c'] });
    expect(deriveTreeRects(h.current().layout.tree)).toEqual(deriveTreeRects(THREE_TREE));
    h.rerender({ activeTabId: 't-b', paneIds: ['x'] });
    expect(h.current().layout).toEqual({
      mode: 'free',
      tree: leaf('x'),
      freeRects: { x: { x: 0.1, y: 0.1, w: 0.4, h: 0.4 } },
    });
  });
});

describe('useTerminalPaneLayout split / swap / reconcile', () => {
  it('splitPane in equal mode splits the active leaf in the tree, preserves others and persists', () => {
    terminalPaneLayoutStore.apply({
      't-split': { mode: 'equal', tree: leaf('a'), freeRects: {} },
    });
    const h = renderLayout({ activeTabId: 't-split', paneIds: ['a'] });
    let ok = false;
    act(() => {
      ok = h.current().splitPane('a', 'right', 'b');
    });
    expect(ok).toBe(true);
    expect(h.current().layout).toEqual({
      mode: 'equal',
      tree: row(0.5, leaf('a'), leaf('b')),
      freeRects: {},
    });
    // 新窗格 b 加入 store（paneIds 更新）后继续切分
    h.rerender({ activeTabId: 't-split', paneIds: ['a', 'b'] });
    act(() => {
      h.current().splitPane('b', 'down', 'c');
    });
    expect(h.current().layout.tree).toEqual(row(0.5, leaf('a'), col(0.5, leaf('b'), leaf('c'))));
    expect(terminalPaneLayoutStore.loadForTab('t-split')?.tree).toEqual(
      row(0.5, leaf('a'), col(0.5, leaf('b'), leaf('c'))),
    );
    // 新窗格随后进入 store：paneIds 变化不清空已写入树的布局
    h.rerender({ activeTabId: 't-split', paneIds: ['a', 'b', 'c'] });
    expect(deriveTreeRects(h.current().layout.tree)).toEqual({
      a: { x: 0, y: 0, w: 0.5, h: 1 },
      b: { x: 0.5, y: 0, w: 0.5, h: 0.5 },
      c: { x: 0.5, y: 0.5, w: 0.5, h: 0.5 },
    });
  });

  it('splitPane rejects too-small panes without touching layout', () => {
    terminalPaneLayoutStore.apply({
      't-tiny': {
        mode: 'equal',
        tree: row(0.24, leaf('a'), leaf('b')),
        freeRects: {},
      },
    });
    const h = renderLayout({ activeTabId: 't-tiny', paneIds: ['a', 'b'] });
    let ok = true;
    act(() => {
      ok = h.current().splitPane('a', 'right', 'c');
    });
    expect(ok).toBe(false);
    expect(h.current().layout.tree).toEqual(row(0.24, leaf('a'), leaf('b')));
  });

  it('splitPane in free mode splits freeRects geometry and updates the tree topology for later restore', () => {
    terminalPaneLayoutStore.apply({
      't-free-split': {
        mode: 'free',
        tree: leaf('a'),
        freeRects: { a: { x: 0.2, y: 0.2, w: 0.6, h: 0.6 } },
      },
    });
    const h = renderLayout({ activeTabId: 't-free-split', paneIds: ['a'] });
    act(() => {
      h.current().splitPane('a', 'right', 'b');
    });
    expect(h.current().layout).toEqual({
      mode: 'free',
      tree: row(0.5, leaf('a'), leaf('b')),
      freeRects: {
        a: { x: 0.2, y: 0.2, w: 0.3, h: 0.6 },
        b: { x: 0.5, y: 0.2, w: 0.3, h: 0.6 },
      },
    });
  });

  it('swapPaneRects swaps leaf identities in the tree; derived rects swap and mode stays', () => {
    terminalPaneLayoutStore.apply({
      't-swap': { mode: 'equal', tree: THREE_TREE, freeRects: {} },
    });
    const h = renderLayout({ activeTabId: 't-swap', paneIds: ['a', 'b', 'c'] });
    act(() => h.current().swapPaneRects('a', 'c'));
    expect(h.current().layout.tree).toEqual(row(0.52, leaf('c'), col(0.56, leaf('b'), leaf('a'))));
    expect(deriveTreeRects(h.current().layout.tree).a).toEqual({
      x: 0.52,
      y: 0.56,
      w: 0.48,
      h: 0.44,
    });
    expect(h.current().layout.mode).toBe('equal');
    // 同 id / 缺项：无操作
    const before = h.current().layout;
    act(() => h.current().swapPaneRects('a', 'a'));
    act(() => h.current().swapPaneRects('a', 'missing'));
    expect(h.current().layout).toBe(before);
  });

  it('removing a pane in equal mode collapses its tree parent (keeps remaining topology)', () => {
    terminalPaneLayoutStore.apply({
      't-remove': { mode: 'equal', tree: THREE_TREE, freeRects: {} },
    });
    const h = renderLayout({ activeTabId: 't-remove', paneIds: ['a', 'b', 'c'] });
    h.rerender({ activeTabId: 't-remove', paneIds: ['a', 'c'] });
    expect(h.current().layout.tree).toEqual(row(0.52, leaf('a'), leaf('c')));
    expect(deriveTreeRects(h.current().layout.tree)).toEqual({
      a: { x: 0, y: 0, w: 0.52, h: 1 },
      c: { x: 0.52, y: 0, w: 0.48, h: 1 },
    });
  });

  it('removing a pane in free mode keeps other freeRects and prunes its tree leaf', () => {
    terminalPaneLayoutStore.apply({
      't-free-remove': {
        mode: 'free',
        tree: row(0.5, leaf('a'), leaf('b')),
        freeRects: {
          a: { x: 0.1, y: 0.1, w: 0.4, h: 0.4 },
          b: { x: 0.5, y: 0.5, w: 0.4, h: 0.4 },
        },
      },
    });
    const h = renderLayout({ activeTabId: 't-free-remove', paneIds: ['a', 'b'] });
    h.rerender({ activeTabId: 't-free-remove', paneIds: ['b'] });
    expect(h.current().layout).toEqual({
      mode: 'free',
      tree: leaf('b'),
      freeRects: { b: { x: 0.5, y: 0.5, w: 0.4, h: 0.4 } },
    });
  });
});

describe('useTerminalPaneLayout mode switch & restore auto layout semantics', () => {
  /** 用户场景：A 在上，B/C 在下左右（比例不均，column .3 + row .68）。 */
  const UNEVEN_TREE = col(0.3, leaf('a'), row(0.68, leaf('b'), leaf('c')));

  it('均分模式 resetAuto keeps topology/orientations and only equalizes ratios', () => {
    terminalPaneLayoutStore.apply({
      't-eq-reset': { mode: 'equal', tree: UNEVEN_TREE, freeRects: {} },
    });
    const h = renderLayout({ activeTabId: 't-eq-reset', paneIds: ['a', 'b', 'c'] });
    act(() => h.current().resetAuto());
    expect(h.current().layout).toEqual({
      mode: 'equal',
      tree: col(0.5, leaf('a'), row(0.5, leaf('b'), leaf('c'))),
      freeRects: {},
    });
    // A 仍在上、高度 = 下半；B/C 仍在下左右且宽度相等（Image 6 → Image 7）
    expect(deriveTreeRects(h.current().layout.tree)).toEqual({
      a: { x: 0, y: 0, w: 1, h: 0.5 },
      b: { x: 0, y: 0.5, w: 0.5, h: 0.5 },
      c: { x: 0.5, y: 0.5, w: 0.5, h: 0.5 },
    });
    expect(terminalPaneLayoutStore.loadForTab('t-eq-reset')?.tree).toEqual(
      col(0.5, leaf('a'), row(0.5, leaf('b'), leaf('c'))),
    );
  });

  it('均分模式 resetAuto preserves vertical topology (上下不会变成左右)', () => {
    terminalPaneLayoutStore.apply({
      't-vertical': {
        mode: 'equal',
        tree: col(0.7, leaf('a'), leaf('b')),
        freeRects: {},
      },
    });
    const h = renderLayout({ activeTabId: 't-vertical', paneIds: ['a', 'b'] });
    act(() => h.current().resetAuto());
    expect(h.current().layout.tree).toEqual(col(0.5, leaf('a'), leaf('b')));
    expect(deriveTreeRects(h.current().layout.tree)).toEqual({
      a: { x: 0, y: 0, w: 1, h: 0.5 },
      b: { x: 0, y: 0.5, w: 1, h: 0.5 },
    });
  });

  it('equal → free initializes freeRects from tree; free drag only changes freeRects; equal toggle restores tree layout', () => {
    terminalPaneLayoutStore.apply({
      't-mode': { mode: 'equal', tree: UNEVEN_TREE, freeRects: {} },
    });
    const h = renderLayout({ activeTabId: 't-mode', paneIds: ['a', 'b', 'c'] });
    act(() => h.current().setMode('free'));
    expect(h.current().layout).toEqual({
      mode: 'free',
      tree: UNEVEN_TREE,
      freeRects: deriveTreeRects(UNEVEN_TREE),
    });
    // 自由拖拽 a（移动）：只改 freeRects，tree 不变
    const pane = h.container.querySelector<HTMLElement>('.adl-terminal-pane');
    const handle = document.createElement('div');
    pane?.appendChild(handle);
    act(() => {
      h.current().handleFreeDragPointerDown(
        'a',
        'move',
        fakePointerDown(handle, { clientX: 100, clientY: 100 }),
      );
    });
    act(() => {
      dispatchPointer(handle, 'pointermove', { clientX: 180, clientY: 160 });
      dispatchPointer(handle, 'pointerup', { clientX: 180, clientY: 160 });
    });
    expect(h.current().layout.tree).toEqual(UNEVEN_TREE);
    // a 宽度为 100%（满宽），水平方向被夹在 x=0，仅 y 下移 0.1
    expect(h.current().layout.freeRects.a).toEqual({ x: 0, y: 0.1, w: 1, h: 0.3 });
    // 点分段「均分」：按 tree 原比例恢复原布局（不改变比例）
    act(() => h.current().setMode('equal'));
    expect(h.current().layout).toEqual({ mode: 'equal', tree: UNEVEN_TREE, freeRects: {} });
  });

  it('自由模式 resetAuto switches to equal with the original topology equalized (需求 3)', () => {
    terminalPaneLayoutStore.apply({
      't-free-reset': {
        mode: 'free',
        tree: UNEVEN_TREE,
        freeRects: {
          a: { x: 0.1, y: 0.1, w: 0.5, h: 0.5 },
          b: { x: 0.2, y: 0.2, w: 0.5, h: 0.5 },
          c: { x: 0.3, y: 0.3, w: 0.5, h: 0.5 },
        },
      },
    });
    const h = renderLayout({ activeTabId: 't-free-reset', paneIds: ['a', 'b', 'c'] });
    act(() => h.current().resetAuto());
    expect(h.current().layout).toEqual({
      mode: 'equal',
      tree: col(0.5, leaf('a'), row(0.5, leaf('b'), leaf('c'))),
      freeRects: {},
    });
    expect(terminalPaneLayoutStore.loadForTab('t-free-reset')).toEqual(h.current().layout);
  });
});

describe('useTerminalPaneLayout divider dragging (tree, all dividers preview sync)', () => {
  function setupThree(containerWidth = 800, containerHeight = 600) {
    terminalPaneLayoutStore.apply({
      't-col': { mode: 'equal', tree: THREE_TREE, freeRects: {} },
    });
    const container = makeContainer(['a', 'b', 'c'], containerWidth, containerHeight);
    // 按真实渲染结构放入两条边界段（root 竖线 + 右列横线）
    for (const segment of listTreeDividers(THREE_TREE)) {
      const divider = document.createElement('div');
      divider.dataset.dividerPath = segment.path;
      divider.className =
        segment.orientation === 'vertical'
          ? 'adl-terminal-col-divider'
          : 'adl-terminal-row-divider';
      container.appendChild(divider);
    }
    const h = renderLayout({ activeTabId: 't-col', paneIds: ['a', 'b', 'c'], container });
    const rootDivider = container.querySelector<HTMLElement>(
      '[data-divider-path="r"]',
    ) as HTMLElement;
    const childDivider = container.querySelector<HTMLElement>(
      '[data-divider-path="r.1"]',
    ) as HTMLElement;
    const paneEl = (id: string) =>
      Array.from(container.querySelectorAll<HTMLElement>('.adl-terminal-pane')).find(
        (el) => el.querySelector<HTMLElement>('[data-pane-id]')?.dataset.paneId === id,
      ) ?? null;
    return { h, container, rootDivider, childDivider, paneEl };
  }

  it('dragging root divider previews all panes and OTHER divider segments live, then commits/persists', () => {
    const { h, rootDivider, childDivider, paneEl } = setupThree();
    const rootSegment = listTreeDividers(THREE_TREE)[0];
    act(() => {
      h.current().handleDividerPointerDown(
        rootSegment,
        fakePointerDown(rootDivider, { clientX: 416, clientY: 0 }),
      );
    });
    act(() => {
      // +48px / 800px = +0.06 → root ratio 0.52 → 0.58
      dispatchPointer(rootDivider, 'pointermove', { clientX: 464, clientY: 0 });
      flushRaf();
    });
    // 被拖竖线移动；其它窗格与右列横线（start/宽度）实时跟随
    expect(paneEl('a')?.style.width).toBe('58%');
    expect(paneEl('b')?.style.left).toBe('58%');
    expect(paneEl('b')?.style.width).toBe('42%');
    expect(paneEl('c')?.style.left).toBe('58%');
    expect(rootDivider.style.left).toBe('58%');
    expect(rootDivider.style.height).toBe('100%');
    expect(childDivider.style.left).toBe('58%');
    expect(childDivider.style.top).toBe('56%');
    expect(childDivider.style.width).toBe('42%');
    // 尚未松手：layout state 不变
    expect((h.current().layout.tree as SplitBranch).ratio).toBeCloseTo(0.52);

    act(() => {
      dispatchPointer(rootDivider, 'pointerup', { clientX: 464, clientY: 0 });
    });
    expect((h.current().layout.tree as SplitBranch).ratio).toBeCloseTo(0.58);
    expect(terminalPaneLayoutStore.loadForTab('t-col')?.tree).toEqual(
      row(0.58, leaf('a'), col(0.56, leaf('b'), leaf('c'))),
    );
  });

  it('commits latest move even when pointerup fires before pending rAF', () => {
    const { h, rootDivider } = setupThree();
    act(() => {
      h.current().handleDividerPointerDown(
        listTreeDividers(THREE_TREE)[0],
        fakePointerDown(rootDivider, { clientX: 416, clientY: 0 }),
      );
    });
    act(() => {
      dispatchPointer(rootDivider, 'pointermove', { clientX: 464, clientY: 0 });
      dispatchPointer(rootDivider, 'pointerup', { clientX: 464, clientY: 0 });
    });
    expect((h.current().layout.tree as SplitBranch).ratio).toBeCloseTo(0.58);
  });

  it('dragging child horizontal divider only updates its node ratio (root untouched)', () => {
    const { h, childDivider, paneEl } = setupThree(800, 600);
    const childSegment = listTreeDividers(THREE_TREE)[1];
    act(() => {
      h.current().handleDividerPointerDown(
        childSegment,
        fakePointerDown(childDivider, { clientX: 0, clientY: 336 }),
      );
    });
    act(() => {
      // 右列区域高 600px；+24px → ratio +0.04 → 0.56→0.60
      dispatchPointer(childDivider, 'pointermove', { clientX: 0, clientY: 360 });
      flushRaf();
      dispatchPointer(childDivider, 'pointerup', { clientX: 0, clientY: 360 });
    });
    expect(h.current().layout.tree).toEqual(row(0.52, leaf('a'), col(0.6, leaf('b'), leaf('c'))));
    expect(paneEl('b')?.style.height).toBe('60%');
    expect(paneEl('c')?.style.top).toBe('60%');
  });

  it('clamps to minimum pane size (800px wide → max ratio 0.75 for two panes)', () => {
    terminalPaneLayoutStore.apply({
      't-clamp': { mode: 'equal', tree: row(0.5, leaf('a'), leaf('b')), freeRects: {} },
    });
    const container = makeContainer(['a', 'b'], 800, 600);
    const divider = document.createElement('div');
    divider.dataset.dividerPath = 'r';
    container.appendChild(divider);
    const h = renderLayout({ activeTabId: 't-clamp', paneIds: ['a', 'b'], container });
    const segment = listTreeDividers(row(0.5, leaf('a'), leaf('b')))[0];
    act(() => {
      h.current().handleDividerPointerDown(
        segment,
        fakePointerDown(divider, { clientX: 400, clientY: 0 }),
      );
    });
    act(() => {
      dispatchPointer(divider, 'pointermove', { clientX: 1400, clientY: 0 });
      dispatchPointer(divider, 'pointerup', { clientX: 1400, clientY: 0 });
    });
    // MIN_PANE_W=200 / 800 = 0.25
    expect((h.current().layout.tree as SplitBranch).ratio).toBeCloseTo(0.75);
  });

  it('pointercancel restores base geometry for panes and all dividers, without commit', () => {
    const { h, rootDivider, childDivider, paneEl } = setupThree();
    act(() => {
      h.current().handleDividerPointerDown(
        listTreeDividers(THREE_TREE)[0],
        fakePointerDown(rootDivider, { clientX: 416, clientY: 0 }),
      );
    });
    act(() => {
      dispatchPointer(rootDivider, 'pointermove', { clientX: 464, clientY: 0 });
      flushRaf();
    });
    expect(paneEl('a')?.style.width).toBe('58%');
    expect(childDivider.style.left).toBe('58%');
    act(() => {
      dispatchPointer(rootDivider, 'pointercancel', { clientX: 464, clientY: 0 });
    });
    expect(paneEl('a')?.style.width).toBe('52%');
    expect(paneEl('b')?.style.left).toBe('52%');
    expect(rootDivider.style.left).toBe('52%');
    expect(childDivider.style.left).toBe('52%');
    expect(childDivider.style.width).toBe('48%');
    expect(h.current().layout.tree).toEqual(THREE_TREE);
  });
});

describe('useTerminalPaneLayout free drag & cleanup', () => {
  it('moves a free pane by normalized delta and persists on pointerup without touching tree', () => {
    terminalPaneLayoutStore.apply({
      't-free-drag': {
        mode: 'free',
        tree: leaf('a'),
        freeRects: { a: { x: 0.1, y: 0.1, w: 0.3, h: 0.3 } },
      },
    });
    const h = renderLayout({ activeTabId: 't-free-drag', paneIds: ['a'] });
    const pane = h.container.querySelector<HTMLElement>('.adl-terminal-pane');
    const handle = document.createElement('div');
    pane?.appendChild(handle);
    act(() => {
      h.current().handleFreeDragPointerDown(
        'a',
        'move',
        fakePointerDown(handle, { clientX: 100, clientY: 100 }),
      );
    });
    act(() => {
      dispatchPointer(handle, 'pointermove', { clientX: 180, clientY: 160 });
      dispatchPointer(handle, 'pointerup', { clientX: 180, clientY: 160 });
    });
    expect(h.current().layout.freeRects.a.x).toBeCloseTo(0.2);
    expect(h.current().layout.freeRects.a.y).toBeCloseTo(0.2);
    expect(h.current().layout.tree).toEqual(leaf('a'));
    expect(terminalPaneLayoutStore.loadForTab('t-free-drag')?.freeRects.a.x).toBeCloseTo(0.2);
  });

  it('measureGridContent uses grid inner content box when wrapper is outer scroll host', () => {
    const outer = document.createElement('div');
    outer.className = 'adl-terminal-pane-grid-scroll';
    outer.getBoundingClientRect = () => ({ width: 300, height: 200 }) as DOMRect;
    const grid = document.createElement('div');
    grid.className = 'adl-terminal-pane-grid';
    grid.getBoundingClientRect = () => ({ width: 900, height: 700 }) as DOMRect;
    outer.appendChild(grid);
    expect(measureGridContent(outer)).toEqual({ width: 900, height: 700 });
    expect(measureGridContent(grid)).toEqual({ width: 900, height: 700 });
    expect(measureGridContent(null)).toEqual({ width: 1, height: 1 });
  });

  it('tears down active drag previews on unmount without committing', () => {
    terminalPaneLayoutStore.apply({
      't-unmount': { mode: 'equal', tree: THREE_TREE, freeRects: {} },
    });
    const container = makeContainer(['a', 'b', 'c']);
    for (const segment of listTreeDividers(THREE_TREE)) {
      const divider = document.createElement('div');
      divider.dataset.dividerPath = segment.path;
      container.appendChild(divider);
    }
    const paneEl = (id: string) =>
      Array.from(container.querySelectorAll<HTMLElement>('.adl-terminal-pane')).find(
        (el) => el.querySelector<HTMLElement>('[data-pane-id]')?.dataset.paneId === id,
      ) ?? null;
    const rootDivider = container.querySelector<HTMLElement>('[data-divider-path="r"]')!;
    const childDivider = container.querySelector<HTMLElement>('[data-divider-path="r.1"]')!;
    const h = renderLayout({ activeTabId: 't-unmount', paneIds: ['a', 'b', 'c'], container });
    act(() => {
      h.current().handleDividerPointerDown(
        listTreeDividers(THREE_TREE)[0],
        fakePointerDown(rootDivider, { clientX: 416, clientY: 0 }),
      );
    });
    act(() => {
      dispatchPointer(rootDivider, 'pointermove', { clientX: 464, clientY: 0 });
      flushRaf();
    });
    // 卸载前预览已生效：52% → 58%
    expect(paneEl('a')?.style.width).toBe('58%');
    expect(paneEl('b')?.style.left).toBe('58%');
    expect(rootDivider.style.left).toBe('58%');
    expect(childDivider.style.left).toBe('58%');
    expect(childDivider.style.width).toBe('42%');

    h.unmount();
    // 卸载清理把预览几何还原为基准树，且不再提交布局
    expect(paneEl('a')?.style.width).toBe('52%');
    expect(paneEl('b')?.style.left).toBe('52%');
    expect(rootDivider.style.left).toBe('52%');
    expect(childDivider.style.left).toBe('52%');
    expect(childDivider.style.width).toBe('48%');
    flushRaf();
    expect(paneEl('a')?.style.width).toBe('52%');
    flushCrossSliceWrites();
    expect(terminalPaneLayoutStore.loadForTab('t-unmount')?.tree).toEqual(THREE_TREE);
  });
});
