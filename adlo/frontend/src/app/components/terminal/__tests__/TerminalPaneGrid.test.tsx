// src/app/components/terminal/__tests__/TerminalPaneGrid.test.tsx
import { useRef } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen } from '@testing-library/react';
import type { TerminalPane } from '@stores/slices/terminalSliceTypes';
import {
  autoRectForIndex,
  defaultPaneLayout,
  MIN_PANE_H,
  MIN_PANE_W,
  terminalPaneLayoutStore,
  type SplitLeaf,
  type TerminalPaneLayout,
  type TerminalSplitNode,
} from '@features/terminal/terminalPaneLayout';
import { useTerminalPaneLayout, DRAG_Z_INDEX } from '@features/terminal/useTerminalPaneLayout';
import { TerminalPaneGrid } from '../TerminalPaneGrid';

function makePanes(count: number): TerminalPane[] {
  return Array.from({ length: count }, (_, index) => ({
    id: `p${index + 1}`,
    profile: 'bash' as const,
    status: 'idle' as const,
    colorIndex: 0,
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

function freeLayout(panes: TerminalPane[]): TerminalPaneLayout {
  const ids = panes.map((pane) => pane.id);
  const freeRects = Object.fromEntries(
    ids.map((id, index) => [id, autoRectForIndex(index, ids.length)]),
  );
  return { mode: 'free', tree: defaultPaneLayout(ids).tree, freeRects };
}

interface Overrides {
  panes?: TerminalPane[];
  activePaneId?: string;
  maximizedPaneId?: string | null;
  layout?: TerminalPaneLayout;
  showBorders?: boolean;
  showActiveHighlight?: boolean;
}

function renderGrid(overrides: Overrides = {}) {
  const panes = overrides.panes ?? makePanes(4);
  const layout = overrides.layout ?? defaultPaneLayout(panes.map((pane) => pane.id));
  const onDividerPointerDown = vi.fn();
  const onFreeDragPointerDown = vi.fn();
  const { container } = render(
    <TerminalPaneGrid
      panes={panes}
      activePaneId={overrides.activePaneId}
      maximizedPaneId={overrides.maximizedPaneId ?? null}
      layout={layout}
      showBorders={overrides.showBorders ?? true}
      showActiveHighlight={overrides.showActiveHighlight}
      dividerLabel="Resize pane"
      onDividerPointerDown={onDividerPointerDown}
      onFreeDragPointerDown={onFreeDragPointerDown}
      renderPane={(pane) => <div data-testid={`pane-${pane.id}`}>{pane.id}</div>}
    />,
  );
  return { container, onDividerPointerDown, onFreeDragPointerDown };
}

describe('TerminalPaneGrid', () => {
  it('equal 模式按布局树渲染绝对定位窗格，最小尺寸按网格增长', () => {
    const { container } = renderGrid({ panes: makePanes(4) });
    const grid = container.querySelector('.adl-terminal-pane-grid') as HTMLElement;
    expect(grid.classList.contains('is-equal')).toBe(true);
    const wrappers = container.querySelectorAll<HTMLElement>('.adl-terminal-pane');
    expect(wrappers).toHaveLength(4);
    expect(wrappers[0].style.left).toBe('0%');
    expect(wrappers[0].style.top).toBe('0%');
    expect(wrappers[0].style.width).toBe('50%');
    expect(wrappers[0].style.height).toBe('50%');
    expect(wrappers[3].style.left).toBe('50%');
    expect(wrappers[3].style.top).toBe('50%');

    const five = renderGrid({ panes: makePanes(5) });
    const fiveGrid = five.container.querySelector('.adl-terminal-pane-grid') as HTMLElement;
    expect(fiveGrid.style.minWidth).toBe(`${MIN_PANE_W * 3}px`);
    expect(fiveGrid.style.minHeight).toBe(`${MIN_PANE_H * 2}px`);
  });

  it('非均匀树布局映射为百分比，并只按布局树分割节点渲染边界段（带 data-divider-path）', () => {
    const panes = makePanes(3);
    const layout: TerminalPaneLayout = {
      mode: 'equal',
      tree: row(0.52, leaf('p1'), col(0.56, leaf('p2'), leaf('p3'))),
      freeRects: {},
    };
    const { container, onDividerPointerDown } = renderGrid({ panes, layout });
    const wrappers = container.querySelectorAll<HTMLElement>('.adl-terminal-pane');
    expect(wrappers[0].style.width).toBe('52%');
    expect(wrappers[0].style.height).toBe('100%');
    expect(wrappers[1].style.left).toBe('52%');
    expect(wrappers[1].style.height).toBe('56%');
    expect(wrappers[2].style.top).toBe('56%');
    expect(wrappers[2].style.height).toBe('44%');

    expect(container.querySelectorAll('.adl-terminal-col-divider')).toHaveLength(1);
    expect(container.querySelectorAll('.adl-terminal-row-divider')).toHaveLength(1);
    const colDivider = container.querySelector<HTMLElement>(
      '.adl-terminal-col-divider',
    ) as HTMLElement;
    const rowDivider = container.querySelector<HTMLElement>(
      '.adl-terminal-row-divider',
    ) as HTMLElement;
    expect(colDivider.dataset.dividerPath).toBe('r');
    expect(colDivider.style.left).toBe('52%');
    expect(colDivider.style.top).toBe('0%');
    expect(colDivider.style.height).toBe('100%');
    expect(rowDivider.dataset.dividerPath).toBe('r.1');
    expect(rowDivider.style.top).toBe('56%');
    expect(rowDivider.style.left).toBe('52%');
    expect(rowDivider.style.width).toBe('48%');
    expect(colDivider.getAttribute('aria-label')).toBe('Resize pane');
    expect(colDivider.getAttribute('aria-orientation')).toBe('vertical');
    expect(rowDivider.getAttribute('aria-orientation')).toBe('horizontal');

    fireEvent.pointerDown(colDivider, { pointerId: 1 });
    expect(onDividerPointerDown).toHaveBeenCalledWith(
      expect.objectContaining({
        id: 'd-r',
        path: 'r',
        orientation: 'vertical',
        position: 0.52,
      }),
      expect.anything(),
    );
    fireEvent.pointerDown(rowDivider, { pointerId: 1 });
    expect(onDividerPointerDown).toHaveBeenCalledWith(
      expect.objectContaining({
        id: 'd-r.1',
        path: 'r.1',
        orientation: 'horizontal',
        position: 0.56,
      }),
      expect.anything(),
    );
  });

  it('旧网格 3 窗格（含 null 占位）渲染上下两段竖线与一条全宽横线，空位区不渲染窗格', () => {
    const panes = makePanes(3);
    const { container } = renderGrid({ panes });
    // 2×2 网格树：root 横线满宽；上行竖线 + 下行竖线各半高；空位 null 叶不渲染窗格
    expect(container.querySelectorAll('.adl-terminal-pane')).toHaveLength(3);
    expect(container.querySelectorAll('.adl-terminal-col-divider')).toHaveLength(2);
    expect(container.querySelectorAll('.adl-terminal-row-divider')).toHaveLength(1);
    const rootRow = container.querySelector<HTMLElement>('[data-divider-path="r"]') as HTMLElement;
    expect(rootRow.style.top).toBe('50%');
    expect(rootRow.style.left).toBe('0%');
    expect(rootRow.style.width).toBe('100%');
    const topCol = container.querySelector<HTMLElement>('[data-divider-path="r.0"]') as HTMLElement;
    const bottomCol = container.querySelector<HTMLElement>(
      '[data-divider-path="r.1"]',
    ) as HTMLElement;
    expect(topCol.style.left).toBe('50%');
    expect(topCol.style.top).toBe('0%');
    expect(topCol.style.height).toBe('50%');
    expect(bottomCol.style.left).toBe('50%');
    expect(bottomCol.style.top).toBe('50%');
    expect(bottomCol.style.height).toBe('50%');
  });

  it('free 模式渲染 is-free，每窗格带内联百分比几何与 9 个拖拽手柄，不渲染边界段', () => {
    const panes = makePanes(2);
    const { container, onFreeDragPointerDown } = renderGrid({ panes, layout: freeLayout(panes) });
    const grid = container.querySelector('.adl-terminal-pane-grid') as HTMLElement;
    expect(grid.classList.contains('is-free')).toBe(true);
    // 自由模式不按网格铺排：2 窗格的最小尺寸仍是单窗格 MIN_PANE_W × MIN_PANE_H，而非 2 列网格
    expect(grid.style.minWidth).toBe(`${MIN_PANE_W}px`);
    expect(grid.style.minHeight).toBe(`${MIN_PANE_H}px`);
    expect(container.querySelector('.adl-terminal-col-divider')).toBeNull();
    expect(container.querySelector('.adl-terminal-row-divider')).toBeNull();

    const wrappers = container.querySelectorAll<HTMLElement>('.adl-terminal-pane');
    expect(wrappers).toHaveLength(2);
    expect(wrappers[0].style.left).toBe('0%');
    expect(wrappers[0].style.width).toBe('50%');
    expect(wrappers[0].style.height).toBe('100%');

    const handles = container.querySelectorAll('.adl-terminal-free-handle');
    expect(handles).toHaveLength(18);
    const east = container.querySelector('.adl-terminal-free-handle--e') as HTMLElement;
    fireEvent.pointerDown(east, { pointerId: 1 });
    expect(onFreeDragPointerDown).toHaveBeenCalledWith('p1', 'e', expect.anything());
    const move = container.querySelector('.adl-terminal-free-handle--move') as HTMLElement;
    fireEvent.pointerDown(move, { pointerId: 2 });
    expect(onFreeDragPointerDown).toHaveBeenCalledWith('p1', 'move', expect.anything());
    for (const handle of handles) {
      expect(handle.getAttribute('role')).toBe('button');
      expect(handle.getAttribute('aria-label')).toBe('Resize pane');
    }
  });

  it('maximizedPaneId 时只渲染该窗格（100% 几何）且不渲染边界段', () => {
    const { container } = renderGrid({ panes: makePanes(3), maximizedPaneId: 'p2' });
    expect(screen.queryByTestId('pane-p1')).toBeNull();
    expect(screen.queryByTestId('pane-p3')).toBeNull();
    expect(screen.getByTestId('pane-p2')).toBeInTheDocument();
    expect(container.querySelector('.adl-terminal-pane-grid.is-maximized')).not.toBeNull();
    const wrappers = container.querySelectorAll<HTMLElement>('.adl-terminal-pane');
    expect(wrappers).toHaveLength(1);
    expect(wrappers[0].style.left).toBe('0%');
    expect(wrappers[0].style.width).toBe('100%');
    expect(wrappers[0].style.height).toBe('100%');
    expect(container.querySelector('.adl-terminal-col-divider')).toBeNull();
    expect(container.querySelector('.adl-terminal-row-divider')).toBeNull();
    const grid = container.querySelector('.adl-terminal-pane-grid') as HTMLElement;
    expect(grid.style.minWidth).toBe(`${MIN_PANE_W}px`);
    expect(grid.style.minHeight).toBe(`${MIN_PANE_H}px`);
  });

  it('活动窗格包装层带 is-active；活动高亮框独立覆盖层按开关渲染', () => {
    const off = renderGrid({ panes: makePanes(2), activePaneId: 'p2' });
    expect(off.container.querySelector('.adl-terminal-pane.is-active')).not.toBeNull();
    expect(off.container.querySelector('.adl-terminal-active-frame')).toBeNull();

    const { container } = renderGrid({
      panes: makePanes(2),
      activePaneId: 'p2',
      showActiveHighlight: true,
    });
    const activeWrapper = container.querySelectorAll('.adl-terminal-pane')[1];
    expect(activeWrapper.classList.contains('is-active')).toBe(true);
    expect(activeWrapper.querySelector('.adl-terminal-active-frame')).not.toBeNull();
    expect(
      container
        .querySelectorAll('.adl-terminal-pane')[0]
        .querySelector('.adl-terminal-active-frame'),
    ).toBeNull();
  });
});

describe('TerminalPaneGrid pane borders toggle', () => {
  it('showBorders 开关切换 has-borders / no-borders', () => {
    const on = renderGrid({ panes: makePanes(4), showBorders: true });
    const onGrid = on.container.querySelector('.adl-terminal-pane-grid') as HTMLElement;
    expect(onGrid.classList.contains('has-borders')).toBe(true);
    expect(onGrid.classList.contains('no-borders')).toBe(false);

    const off = renderGrid({ panes: makePanes(4), showBorders: false });
    const offGrid = off.container.querySelector('.adl-terminal-pane-grid') as HTMLElement;
    expect(offGrid.classList.contains('no-borders')).toBe(true);
    expect(offGrid.classList.contains('has-borders')).toBe(false);

    const panes = makePanes(2);
    const free = renderGrid({ panes, layout: freeLayout(panes), showBorders: true });
    expect(
      free.container.querySelector('.adl-terminal-pane-grid')?.classList.contains('has-borders'),
    ).toBe(true);
  });
});

/** H1 回归：本用例覆盖自由模式下纯点击手柄后窗格内联几何仍保留。 */
function FreeGridHarness({ tabId }: { tabId: string }) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const panes = makePanes(1);
  const hook = useTerminalPaneLayout({
    containerRef,
    activeTabId: tabId,
    paneIds: panes.map((pane) => pane.id),
  });
  return (
    <div ref={containerRef}>
      <TerminalPaneGrid
        panes={panes}
        maximizedPaneId={null}
        layout={hook.layout}
        showBorders
        showActiveHighlight
        dividerLabel="Resize pane"
        onDividerPointerDown={hook.handleDividerPointerDown}
        onFreeDragPointerDown={hook.handleFreeDragPointerDown}
        renderPane={(pane) => <div className="adl-terminal-live" data-pane-id={pane.id} />}
      />
    </div>
  );
}

describe('TerminalPaneGrid free-mode no-move handle click (H1 regression)', () => {
  afterEach(() => {
    localStorage.clear();
    terminalPaneLayoutStore.apply({});
  });

  it('纯点击（无位移）不会抹掉窗格内联几何；拖拽中置顶、松手/取消归还', () => {
    localStorage.clear();
    terminalPaneLayoutStore.apply({});
    const panes = makePanes(1);
    terminalPaneLayoutStore.saveForTab('t1', freeLayout(panes));
    const { container } = render(<FreeGridHarness tabId="t1" />);
    const pane = container.querySelector<HTMLElement>('.adl-terminal-pane');
    expect(pane?.style.left).toBe('0%');
    expect(pane?.style.width).toBe('100%');

    const moveHandle = container.querySelector<HTMLElement>(
      '.adl-terminal-free-handle--move',
    ) as HTMLElement;
    act(() => {
      fireEvent.pointerDown(moveHandle, { pointerId: 1, clientX: 0, clientY: 0 });
      expect(pane?.style.zIndex).toBe(DRAG_Z_INDEX);
      fireEvent.pointerUp(moveHandle, { pointerId: 1, clientX: 0, clientY: 0 });
    });
    expect(pane?.style.zIndex).toBe('');
    expect(pane?.style.width).toBe('100%');

    const edgeHandle = container.querySelector<HTMLElement>(
      '.adl-terminal-free-handle--e',
    ) as HTMLElement;
    act(() => {
      fireEvent.pointerDown(edgeHandle, { pointerId: 1, clientX: 0, clientY: 0 });
      expect(pane?.style.zIndex).toBe(DRAG_Z_INDEX);
      fireEvent.pointerCancel(edgeHandle, { pointerId: 1, clientX: 0, clientY: 0 });
    });
    expect(pane?.style.zIndex).toBe('');
  });
});
