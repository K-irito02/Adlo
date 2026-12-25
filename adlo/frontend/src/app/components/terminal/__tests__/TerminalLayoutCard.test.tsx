// src/app/components/terminal/__tests__/TerminalLayoutCard.test.tsx
import { describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen } from '@testing-library/react';
import type { TerminalPane } from '@stores/slices/terminalSliceTypes';
import { paneColor } from '@features/terminal/paneColors';
import {
  defaultPaneLayout,
  layoutRects,
  type SplitLeaf,
  type TerminalPaneLayout,
  type TerminalSplitNode,
} from '@features/terminal/terminalPaneLayout';
import { TerminalLayoutCard } from '../TerminalLayoutCard';

const COPY = vi.hoisted(() => ({
  terminalCustomLayout: 'CUSTOM_LAYOUT',
  close: 'CLOSE',
  terminalLayoutCardSwap: 'SWAP_TOGGLE',
  terminalLayoutCardSwapConfirm: 'SWAP_CONFIRM',
  terminalLayoutCardSwapRevert: 'SWAP_REVERT',
  terminalLayoutCardSwapCancel: 'SWAP_CANCEL',
  terminalLayoutCardSwapMode: 'SWAP_MODE',
  terminalLayoutCardAnnotateHint: 'ANNOTATE_HINT',
  terminalLayoutCardSwapHint: 'SWAP_HINT',
}));

vi.mock('@i18n/useTCopy', () => ({
  useTCopy: () => ({ t: COPY, locale: 'en-US', formatT: vi.fn() }),
}));

function makePanes(count: number): TerminalPane[] {
  return Array.from({ length: count }, (_, index) => ({
    id: `p${index + 1}`,
    profile: 'bash' as const,
    status: 'idle' as const,
    colorIndex: index,
  }));
}

const leaf = (paneId: string | null): SplitLeaf => ({ kind: 'leaf', paneId });
const row = (
  ratio: number,
  first: TerminalSplitNode,
  second: TerminalSplitNode,
): TerminalSplitNode => ({
  kind: 'split',
  orientation: 'row',
  ratio,
  first,
  second,
});
const col = (
  ratio: number,
  first: TerminalSplitNode,
  second: TerminalSplitNode,
): TerminalSplitNode => ({
  kind: 'split',
  orientation: 'column',
  ratio,
  first,
  second,
});

function makeLayout(tree: TerminalSplitNode | null): TerminalPaneLayout {
  return { mode: 'equal', tree, freeRects: {} };
}

/** 左 p1 全高 52% + 右 p2/p3 上下（上 56% / 下 44%）。 */
const THREE_LAYOUT = makeLayout(row(0.52, leaf('p1'), col(0.56, leaf('p2'), leaf('p3'))));

function renderCard(panes: TerminalPane[], layout: TerminalPaneLayout, activePaneId?: string) {
  const onSwap = vi.fn();
  const onLabelChange = vi.fn();
  const onClose = vi.fn();
  const build = (nextPanes: TerminalPane[], nextLayout: TerminalPaneLayout) => (
    <TerminalLayoutCard
      panes={nextPanes}
      layout={nextLayout}
      activePaneId={activePaneId}
      onSwap={onSwap}
      onLabelChange={onLabelChange}
      onClose={onClose}
    />
  );
  const { container, rerender } = render(build(panes, layout));
  return {
    container,
    onSwap,
    onLabelChange,
    onClose,
    rerenderWith: (nextPanes: TerminalPane[], nextLayout: TerminalPaneLayout) =>
      rerender(build(nextPanes, nextLayout)),
  };
}

function tilesOf(container: HTMLElement): HTMLElement[] {
  return Array.from(container.querySelectorAll<HTMLElement>('.adl-layout-card__tile'));
}

function tileByLabel(container: HTMLElement, label: string): HTMLElement {
  const tiles = tilesOf(container);
  const tile = tiles.find((el) => el.textContent === label);
  if (tile) {
    return tile;
  }
  // 未标注窗格按 1-based 顺序取第 n 块（label '1' → 第 1 块）
  const index = Number(label) - 1;
  if (Number.isInteger(index) && index >= 0 && tiles[index]) {
    return tiles[index];
  }
  throw new Error(`tile ${label} not found`);
}

function dispatchPointer(
  target: Element | Document,
  type: 'pointerdown' | 'pointermove' | 'pointerup' | 'pointercancel',
  init: MouseEventInit = {},
): void {
  act(() => {
    target.dispatchEvent(
      new MouseEvent(type, { bubbles: true, cancelable: true, composed: true, ...init }),
    );
  });
}

/** 给每块迷你图一个 200×100 的假坐标盒（按 layout rects 映射），供拖拽命中测试。 */
function stubTileRects(container: HTMLElement, layout: TerminalPaneLayout): void {
  const rects = layoutRects(layout);
  const ids = Object.keys(rects);
  tilesOf(container).forEach((tile, index) => {
    const rect = rects[ids[index]] ?? { x: 0, y: 0, w: 1, h: 1 };
    const left = rect.x * 200;
    const top = rect.y * 100;
    const width = rect.w * 200;
    const height = rect.h * 100;
    tile.getBoundingClientRect = () =>
      ({
        left,
        top,
        right: left + width,
        bottom: top + height,
        width,
        height,
        x: left,
        y: top,
        toJSON: () => ({}),
      }) as DOMRect;
  });
}

describe('TerminalLayoutCard · 真实迷你图', () => {
  it('renders one tile per pane whose geometry matches the layout tree (not a uniform grid)', () => {
    const panes = makePanes(3);
    const layout = THREE_LAYOUT;
    const { container } = renderCard(panes, layout, 'p2');
    expect(container.querySelector('.adl-layout-card__minimap')).not.toBeNull();
    expect(container.querySelector('.adl-layout-card__grid')).toBeNull();
    const tiles = tilesOf(container);
    expect(tiles).toHaveLength(3);

    expect(tiles[0].style.left).toBe('0%');
    expect(tiles[0].style.top).toBe('0%');
    expect(tiles[0].style.width).toBe('52%');
    expect(tiles[0].style.height).toBe('100%');
    expect(tiles[1].style.left).toBe('52%');
    expect(tiles[1].style.height).toBe('56%');
    expect(tiles[2].style.left).toBe('52%');
    expect(tiles[2].style.top).toBe('56%');
    expect(tiles[2].style.height).toBe('44%');

    // 活动窗格描边标识
    expect(tiles[0].classList.contains('is-active')).toBe(false);
    expect(tiles[1].classList.contains('is-active')).toBe(true);
  });

  it('exposes paneColor(colorIndex) via --pane-tile-color and shows labels when present', () => {
    const panes = makePanes(3);
    panes[1].label = '中';
    const { container } = renderCard(panes, THREE_LAYOUT);
    const tiles = tilesOf(container);
    expect(tiles.map((el) => el.style.getPropertyValue('--pane-tile-color').trim())).toEqual(
      panes.map((pane) => paneColor(pane.colorIndex)),
    );
    expect(tiles[0].textContent).toBe('');
    expect(tiles[1].textContent).toBe('中');
    expect(tiles[0].getAttribute('aria-label')).toContain('1');
    expect(tiles[1].getAttribute('aria-label')).toContain('中');
  });

  it('falls back to autoRectForIndex only when a pane is missing from the layout tree', () => {
    const panes = makePanes(2);
    const { container } = renderCard(panes, makeLayout(leaf('p1')));
    const tiles = tilesOf(container);
    // p1 在树中为整块；p2 缺失 → autoRectForIndex(1, 2) = { x: .5, y: 0, w: .5, h: 1 }
    expect(tiles[0].style.width).toBe('100%');
    expect(tiles[1].style.left).toBe('50%');
    expect(tiles[1].style.width).toBe('50%');
  });

  it('close button invokes onClose with localized label', () => {
    const { onClose } = renderCard(makePanes(1), makeLayout(leaf('p1')));
    fireEvent.click(screen.getByLabelText('CLOSE'));
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});

describe('TerminalLayoutCard · 交换位置（点选 / 撤回）', () => {
  it('click-to-swap selects two tiles, confirms swap, records history and reverts by swapping back', () => {
    const { container, onSwap } = renderCard(makePanes(3), THREE_LAYOUT);
    fireEvent.click(screen.getByLabelText('SWAP_MODE'));
    expect(screen.getByText('SWAP_HINT')).toBeDefined();

    const confirm = screen.getByText('SWAP_CONFIRM') as HTMLButtonElement;
    expect(confirm.disabled).toBe(true);

    fireEvent.click(tileByLabel(container, '1'));
    fireEvent.click(tileByLabel(container, '2'));
    expect(tileByLabel(container, '1').classList.contains('is-selected')).toBe(true);
    expect(tileByLabel(container, '2').classList.contains('is-selected')).toBe(true);
    expect(confirm.disabled).toBe(false);

    fireEvent.click(confirm);
    expect(onSwap).toHaveBeenCalledWith('p1', 'p2');
    // 交换后保留模式且选择清空，可撤回
    expect(screen.getByText('SWAP_HINT')).toBeDefined();
    const revert = screen.getByText('SWAP_REVERT') as HTMLButtonElement;
    expect(revert.disabled).toBe(false);

    fireEvent.click(revert);
    expect(onSwap).toHaveBeenLastCalledWith('p1', 'p2');
    expect((screen.getByText('SWAP_REVERT') as HTMLButtonElement).disabled).toBe(true);

    fireEvent.click(screen.getByText('SWAP_CANCEL'));
    expect(screen.getByText('ANNOTATE_HINT')).toBeDefined();
    expect(screen.queryByText('SWAP_CONFIRM')).toBeNull();
  });

  it('keyboard Enter toggles selection in swap mode and third tile does not exceed two selections', () => {
    const { container } = renderCard(makePanes(3), THREE_LAYOUT);
    fireEvent.click(screen.getByLabelText('SWAP_MODE'));
    fireEvent.keyDown(tileByLabel(container, '1'), { key: 'Enter' });
    fireEvent.keyDown(tileByLabel(container, '2'), { key: ' ' });
    fireEvent.click(tileByLabel(container, '3'));
    const tiles = tilesOf(container);
    const selected = tiles.filter((el) => el.classList.contains('is-selected'));
    expect(selected.map((el) => tiles.indexOf(el))).toEqual([0, 1]);
  });
});

describe('TerminalLayoutCard · 拖拽对调（无重排）', () => {
  it('dragging one tile onto another calls onSwap(from, target) on drop and does not reorder', () => {
    const layout = THREE_LAYOUT;
    const { container, onSwap } = renderCard(makePanes(3), layout);
    stubTileRects(container, layout);
    const from = tileByLabel(container, '1');

    dispatchPointer(from, 'pointerdown', { button: 0, clientX: 50, clientY: 50 });
    dispatchPointer(document, 'pointermove', { clientX: 150, clientY: 30 });
    expect(tileByLabel(container, '1').classList.contains('is-dragging')).toBe(true);
    expect(tileByLabel(container, '2').classList.contains('is-drop-target')).toBe(true);
    dispatchPointer(document, 'pointerup', { clientX: 150, clientY: 30 });

    expect(onSwap).toHaveBeenCalledTimes(1);
    expect(onSwap).toHaveBeenCalledWith('p1', 'p2');
    expect(tileByLabel(container, '1').classList.contains('is-dragging')).toBe(false);
    expect(tileByLabel(container, '2').classList.contains('is-drop-target')).toBe(false);
  });

  it('dropping on itself or empty area performs no swap; pointercancel cancels drag', () => {
    const layout = THREE_LAYOUT;
    const { container, onSwap } = renderCard(makePanes(3), layout);
    stubTileRects(container, layout);
    const from = tileByLabel(container, '1');

    // 拖到迷你图外再松手
    dispatchPointer(from, 'pointerdown', { button: 0, clientX: 50, clientY: 50 });
    dispatchPointer(document, 'pointermove', { clientX: 500, clientY: 500 });
    dispatchPointer(document, 'pointerup', { clientX: 500, clientY: 500 });
    expect(onSwap).not.toHaveBeenCalled();

    // pointercancel 中止拖拽
    dispatchPointer(from, 'pointerdown', { button: 0, clientX: 50, clientY: 50 });
    dispatchPointer(document, 'pointermove', { clientX: 150, clientY: 30 });
    dispatchPointer(document, 'pointercancel', {});
    expect(onSwap).not.toHaveBeenCalled();
    expect(tileByLabel(container, '1').classList.contains('is-dragging')).toBe(false);
  });

  it('does not start tile drag while in swap mode', () => {
    const layout = THREE_LAYOUT;
    const { container, onSwap } = renderCard(makePanes(3), layout);
    stubTileRects(container, layout);
    fireEvent.click(screen.getByLabelText('SWAP_MODE'));
    const from = tileByLabel(container, '1');
    dispatchPointer(from, 'pointerdown', { button: 0, clientX: 50, clientY: 50 });
    dispatchPointer(document, 'pointermove', { clientX: 150, clientY: 30 });
    dispatchPointer(document, 'pointerup', { clientX: 150, clientY: 30 });
    expect(onSwap).not.toHaveBeenCalled();
  });
});

describe('TerminalLayoutCard · 标注', () => {
  it('double-click edits a 1-codepoint label and commits on Enter/blur', () => {
    const { container, onLabelChange } = renderCard(
      makePanes(2),
      makeLayout(row(0.5, leaf('p1'), leaf('p2'))),
    );
    const tile = tileByLabel(container, '');
    fireEvent.doubleClick(tile);
    const input = container.querySelector<HTMLInputElement>('.adl-layout-card__label-input');
    expect(input).not.toBeNull();
    fireEvent.change(input as HTMLInputElement, { target: { value: 'ab' } });
    fireEvent.keyDown(input as HTMLInputElement, { key: 'Enter' });
    expect(onLabelChange).toHaveBeenCalledWith('p1', 'a');
  });

  it('Escape cancels label editing without committing; blur commits', () => {
    const { container, onLabelChange } = renderCard(makePanes(1), makeLayout(leaf('p1')));
    const tile = tilesOf(container)[0];
    fireEvent.doubleClick(tile);
    let input = container.querySelector<HTMLInputElement>('.adl-layout-card__label-input');
    fireEvent.change(input as HTMLInputElement, { target: { value: 'x' } });
    fireEvent.keyDown(input as HTMLInputElement, { key: 'Escape' });
    expect(onLabelChange).not.toHaveBeenCalled();
    expect(container.querySelector('.adl-layout-card__label-input')).toBeNull();

    fireEvent.doubleClick(tile);
    input = container.querySelector<HTMLInputElement>('.adl-layout-card__label-input');
    fireEvent.change(input as HTMLInputElement, { target: { value: '中' } });
    fireEvent.blur(input as HTMLInputElement);
    expect(onLabelChange).toHaveBeenCalledWith('p1', '中');
  });

  it('pane-set change clears selection and swap history', () => {
    const { container, rerenderWith } = renderCard(makePanes(3), THREE_LAYOUT);
    fireEvent.click(screen.getByLabelText('SWAP_MODE'));
    fireEvent.click(tileByLabel(container, '1'));
    fireEvent.click(tileByLabel(container, '2'));
    fireEvent.click(screen.getByText('SWAP_CONFIRM'));
    expect((screen.getByText('SWAP_REVERT') as HTMLButtonElement).disabled).toBe(false);

    // 窗格集合变化（新增 p4）→ 选择与撤回历史失效
    const nextPanes = [...makePanes(3), ...makePanes(4).slice(3)];
    rerenderWith(nextPanes, defaultPaneLayout(['p1', 'p2', 'p3', 'p4']));
    expect((screen.getByText('SWAP_REVERT') as HTMLButtonElement).disabled).toBe(true);
    expect(tilesOf(container).filter((el) => el.classList.contains('is-selected'))).toHaveLength(0);
  });
});
