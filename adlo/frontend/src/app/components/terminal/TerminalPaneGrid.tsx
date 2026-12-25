// src/app/components/terminal/TerminalPaneGrid.tsx
import {
  useCallback,
  type CSSProperties,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from 'react';
import { HScrollbar } from '@components/HScrollbar';
import { RevealScrollbar } from '@components/RevealScrollbar';
import {
  autoRectForIndex,
  computeGrid,
  layoutRects,
  listTreeDividers,
  MIN_PANE_H,
  MIN_PANE_W,
  type PaneRect,
  type TerminalPaneLayout,
  type TreeDividerSegment,
} from '@features/terminal/terminalPaneLayout';
import type { FreeDragEdge } from '@features/terminal/useTerminalPaneLayout';
import { useRevealScrollbar } from '@hooks/useRevealScrollbar';
import type { TerminalPane } from '@stores/slices/terminalSliceTypes';

interface TerminalPaneGridProps {
  panes: TerminalPane[];
  activePaneId?: string;
  maximizedPaneId: string | null;
  layout: TerminalPaneLayout;
  /**
   * 窗格边界线总开关（更多操作 → 边界线）：
   * - 开：均分模式显示布局树分割节点的边界段，自由模式每个窗格显示边框；
   * - 关：两者都不显示。
   */
  showBorders?: boolean;
  showActiveHighlight?: boolean;
  dividerLabel: string;
  onDividerPointerDown: (segment: TreeDividerSegment, e: ReactPointerEvent) => void;
  onFreeDragPointerDown: (paneId: string, edge: FreeDragEdge, e: ReactPointerEvent) => void;
  renderPane: (pane: TerminalPane) => ReactNode;
}

/** free 模式八向拖拽手柄（四边 + 四角）。 */
const FREE_DRAG_EDGES: FreeDragEdge[] = ['n', 'e', 's', 'w', 'ne', 'nw', 'se', 'sw'];

/** 0..1 → 百分比字符串（收敛浮点尾差）。 */
function pct(value: number): string {
  return `${Math.round(value * 100 * 1e6) / 1e6}%`;
}

/** rect 几何 → 内联绝对定位样式（0..1 归一化坐标映射为百分比）。 */
function paneRectStyle(rect: PaneRect): CSSProperties {
  return {
    left: pct(rect.x),
    top: pct(rect.y),
    width: pct(rect.w),
    height: pct(rect.h),
  };
}

/**
 * 多窗格显示区：窗格按当前布局矩形绝对定位；均分模式按布局树各分割节点渲染边界段
 * （每段携带 path 并写到 data-divider-path，拖拽预览据此同步更新所有边界段）。
 */
export function TerminalPaneGrid({
  panes,
  activePaneId,
  maximizedPaneId,
  layout,
  showBorders = true,
  showActiveHighlight = false,
  dividerLabel,
  onDividerPointerDown,
  onFreeDragPointerDown,
  renderPane,
}: TerminalPaneGridProps) {
  const isFree = layout.mode === 'free';
  const visiblePanes = maximizedPaneId
    ? panes.filter((pane) => pane.id === maximizedPaneId)
    : panes;
  const { cols, rows } = computeGrid(panes.length);
  const paneIds = panes.map((pane) => pane.id);
  const rects = layoutRects(layout, paneIds);

  const verticalScrollbar = useRevealScrollbar([
    layout.mode,
    layout.tree,
    layout.freeRects,
    panes.length,
  ]);
  const horizontalScrollbar = useRevealScrollbar(
    [layout.mode, layout.tree, layout.freeRects, panes.length],
    'horizontal',
  );
  const verticalRef = verticalScrollbar.scrollRef;
  const horizontalRef = horizontalScrollbar.scrollRef;
  const attachScrollElement = useCallback(
    (element: HTMLDivElement | null) => {
      verticalRef.current = element;
      horizontalRef.current = element;
    },
    [verticalRef, horizontalRef],
  );

  // 自由模式与最大化态不按网格铺排，最小尺寸只取单窗格基准；均分模式随 cols×rows 增长。
  const gridStyle: CSSProperties =
    maximizedPaneId || isFree
      ? { minWidth: `${MIN_PANE_W}px`, minHeight: `${MIN_PANE_H}px` }
      : { minWidth: `${MIN_PANE_W * cols}px`, minHeight: `${MIN_PANE_H * rows}px` };

  const dividerSegments = !maximizedPaneId && !isFree ? listTreeDividers(layout.tree) : [];

  const gridClassName = `adl-terminal-pane-grid ${
    maximizedPaneId ? 'is-maximized' : isFree ? 'is-free' : 'is-equal'
  }${showBorders ? ' has-borders' : ' no-borders'}`;

  return (
    <div
      className="adl-terminal-pane-grid-scroll-host adl-reveal-scrollbar-host"
      onMouseEnter={() => {
        verticalScrollbar.hoverProps.onMouseEnter();
        horizontalScrollbar.hoverProps.onMouseEnter();
      }}
      onMouseLeave={() => {
        verticalScrollbar.hoverProps.onMouseLeave();
        horizontalScrollbar.hoverProps.onMouseLeave();
      }}
    >
      <div className="adl-terminal-pane-grid-scroll" ref={attachScrollElement}>
        <div className={gridClassName} style={gridStyle}>
          {visiblePanes.map((pane) => {
            const sourceIndex = panes.findIndex((candidate) => candidate.id === pane.id);
            const rect = maximizedPaneId
              ? { x: 0, y: 0, w: 1, h: 1 }
              : (rects[pane.id] ?? autoRectForIndex(sourceIndex, panes.length));
            return (
              <div
                key={pane.id}
                className={`adl-terminal-pane${pane.id === activePaneId ? ' is-active' : ''}${
                  pane.id === maximizedPaneId ? ' is-maximized' : ''
                }`}
                style={paneRectStyle(rect)}
              >
                {renderPane(pane)}
                {/* 活动高亮框：独立覆盖层，避免被不透明画布盖住。 */}
                {showActiveHighlight && pane.id === activePaneId ? (
                  <div className="adl-terminal-active-frame" aria-hidden="true" />
                ) : null}
                {!maximizedPaneId && isFree && (
                  <>
                    {FREE_DRAG_EDGES.map((edge) => (
                      <div
                        key={edge}
                        className={`adl-terminal-free-handle adl-terminal-free-handle--${edge}`}
                        role="button"
                        aria-label={dividerLabel}
                        onPointerDown={(event) => onFreeDragPointerDown(pane.id, edge, event)}
                      />
                    ))}
                    {/* 专用移动手柄（不采用整窗格拖动，避免吞掉终端输入/选择） */}
                    <div
                      className="adl-terminal-free-handle adl-terminal-free-handle--move"
                      role="button"
                      aria-label={dividerLabel}
                      onPointerDown={(event) => onFreeDragPointerDown(pane.id, 'move', event)}
                    />
                  </>
                )}
              </div>
            );
          })}

          {dividerSegments.map((segment) => (
            <div
              key={segment.id}
              data-divider-path={segment.path}
              className={
                segment.orientation === 'vertical'
                  ? 'adl-terminal-col-divider'
                  : 'adl-terminal-row-divider'
              }
              style={
                segment.orientation === 'vertical'
                  ? {
                      left: pct(segment.position),
                      top: pct(segment.start),
                      height: pct(segment.end - segment.start),
                    }
                  : {
                      top: pct(segment.position),
                      left: pct(segment.start),
                      width: pct(segment.end - segment.start),
                    }
              }
              onPointerDown={(event) => onDividerPointerDown(segment, event)}
              role="separator"
              aria-label={dividerLabel}
              aria-orientation={segment.orientation}
            />
          ))}
        </div>
      </div>

      <RevealScrollbar controller={verticalScrollbar} />
      <HScrollbar controller={horizontalScrollbar} />
    </div>
  );
}
