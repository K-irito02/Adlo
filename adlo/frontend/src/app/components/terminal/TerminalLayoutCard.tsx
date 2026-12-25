import { useCallback, useEffect, useRef, useState, type CSSProperties } from 'react';
import { IconClose, IconSwapPositions } from '@icons';
import { useTCopy } from '@i18n/useTCopy';
import { clampPaneLabel, type TerminalPane } from '@stores/slices/terminalSliceTypes';
import {
  autoRectForIndex,
  layoutRects,
  type PaneRect,
  type TerminalPaneLayout,
} from '@features/terminal/terminalPaneLayout';
import { paneColor } from '@features/terminal/paneColors';

interface TerminalLayoutCardProps {
  panes: TerminalPane[];
  /** 与实时终端窗格共用的布局真源：迷你图经 layoutRects 派生的几何映射位置与尺寸。 */
  layout: TerminalPaneLayout;
  activePaneId?: string;
  onSwap: (paneIdA: string, paneIdB: string) => void;
  onLabelChange: (paneId: string, label: string) => void;
  onClose: () => void;
}

const DRAG_THRESHOLD_PX = 4;
const SUPPRESS_CLICK_MS = 200;

interface CardDragState {
  paneId: string;
  startX: number;
  startY: number;
  active: boolean;
}

/**
 * 自定义布局卡片：真实迷你图。
 *
 * 方块位置与尺寸由 `layoutRects(layout, paneIds)` 从 tree / freeRects 派生
 * （与 TerminalPaneGrid 读取同一份几何数据源），非均匀切分与四向分屏后的几何保持一致。
 * 交互（用户 2026-12-25 第二轮 Q3 选定）：点选两块交换、或直接把一块拖到另一块上对调（双方互换
 * 位置/矩形），保留双击标注与撤回；不再提供旧版“按槽位拖拽重排”。
 */
export function TerminalLayoutCard({
  panes,
  layout,
  activePaneId,
  onSwap,
  onLabelChange,
  onClose,
}: TerminalLayoutCardProps) {
  const { t } = useTCopy();
  const [swapMode, setSwapMode] = useState(false);
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [swapHistory, setSwapHistory] = useState<[string, string][]>([]);
  const [editingPaneId, setEditingPaneId] = useState<string | null>(null);
  const [draftLabel, setDraftLabel] = useState('');
  const [draggingId, setDraggingId] = useState<string | null>(null);
  const [dropTargetId, setDropTargetId] = useState<string | null>(null);

  const cardRef = useRef<HTMLDivElement | null>(null);
  const tileEls = useRef(new Map<string, HTMLDivElement>());
  const dragRef = useRef<CardDragState | null>(null);
  const suppressClickUntilRef = useRef(0);
  const onSwapRef = useRef(onSwap);
  onSwapRef.current = onSwap;
  const swapHistoryRef = useRef(swapHistory);
  swapHistoryRef.current = swapHistory;
  const paneIds = panes.map((pane) => pane.id);
  const setKey = [...paneIds].sort().join(' ');
  const prevSetRef = useRef<string | null>(null);

  // 打开时把焦点移入卡片，使 role="dialog" 的内容在键盘 / 读屏下可达。
  useEffect(() => {
    cardRef.current?.focus({ preventScroll: true });
  }, []);

  // 窗格集合变化（增删）时中止拖拽，并失效选择与撤回历史（旧身份不能再交换）。
  useEffect(() => {
    dragRef.current = null;
    setDraggingId(null);
    setDropTargetId(null);
    if (prevSetRef.current !== null && prevSetRef.current !== setKey) {
      setSelectedIds([]);
      setSwapHistory([]);
      swapHistoryRef.current = [];
    }
    prevSetRef.current = setKey;
  }, [setKey]);

  const pushSwapHistory = useCallback((a: string, b: string) => {
    const next: [string, string][] = [...swapHistoryRef.current, [a, b]];
    swapHistoryRef.current = next;
    setSwapHistory(next);
  }, []);

  const hitTestTile = useCallback(
    (clientX: number, clientY: number, excludeId: string): string | null => {
      for (const [paneId, el] of tileEls.current) {
        if (paneId === excludeId) {
          continue;
        }
        const rect = el.getBoundingClientRect();
        if (
          rect.width > 0 &&
          rect.height > 0 &&
          clientX >= rect.left &&
          clientX <= rect.right &&
          clientY >= rect.top &&
          clientY <= rect.bottom
        ) {
          return paneId;
        }
      }
      return null;
    },
    [],
  );

  const finishDrag = useCallback(
    (kind: 'drop' | 'cancel', clientX = 0, clientY = 0) => {
      const drag = dragRef.current;
      if (!drag) {
        return;
      }
      dragRef.current = null;
      setDraggingId(null);
      setDropTargetId(null);
      if (!drag.active || kind === 'cancel') {
        return;
      }
      const targetId = hitTestTile(clientX, clientY, drag.paneId);
      if (!targetId) {
        return;
      }
      // 拖拽后的 click 由浏览器照常派发：捕获期消费，避免"拖完即选中 / 进编辑"误触。
      suppressClickUntilRef.current = Date.now() + SUPPRESS_CLICK_MS;
      onSwapRef.current(drag.paneId, targetId);
      pushSwapHistory(drag.paneId, targetId);
    },
    [hitTestTile, pushSwapHistory],
  );

  // 文档级 move/up：读 ref 中的拖拽态，避免闭包过期；失焦 / 滚动 / pointercancel 取消拖拽。
  useEffect(() => {
    const handleMove = (event: PointerEvent) => {
      const drag = dragRef.current;
      if (!drag) {
        return;
      }
      if (!drag.active) {
        if (
          Math.hypot(event.clientX - drag.startX, event.clientY - drag.startY) <= DRAG_THRESHOLD_PX
        ) {
          return;
        }
        drag.active = true;
        setDraggingId(drag.paneId);
      }
      setDropTargetId(hitTestTile(event.clientX, event.clientY, drag.paneId));
    };
    const handleUp = (event: PointerEvent) => finishDrag('drop', event.clientX, event.clientY);
    const handleCancel = () => finishDrag('cancel');
    const handleBlur = () => finishDrag('cancel');
    const handleScroll = () => finishDrag('cancel');
    document.addEventListener('pointermove', handleMove);
    document.addEventListener('pointerup', handleUp);
    document.addEventListener('pointercancel', handleCancel);
    document.addEventListener('scroll', handleScroll, true);
    window.addEventListener('blur', handleBlur);
    return () => {
      document.removeEventListener('pointermove', handleMove);
      document.removeEventListener('pointerup', handleUp);
      document.removeEventListener('pointercancel', handleCancel);
      document.removeEventListener('scroll', handleScroll, true);
      window.removeEventListener('blur', handleBlur);
    };
  }, [finishDrag, hitTestTile]);

  const enterSwap = () => {
    setSwapMode(true);
    setSelectedIds([]);
  };

  const exitSwap = () => {
    setSwapMode(false);
    setSelectedIds([]);
    setSwapHistory([]);
    swapHistoryRef.current = [];
  };

  /** 撤回上次交换：把历史最后一对再交换一次（自逆），保留模式。 */
  const revertLastSwap = () => {
    const hist = swapHistoryRef.current;
    const last = hist[hist.length - 1];
    if (!last) {
      return;
    }
    swapHistoryRef.current = hist.slice(0, -1);
    onSwap(last[0], last[1]);
    setSwapHistory(swapHistoryRef.current);
  };

  const toggleSelection = (paneId: string) => {
    setSelectedIds((prev) => {
      if (prev.includes(paneId)) {
        return prev.filter((id) => id !== paneId);
      }
      if (prev.length >= 2) {
        return prev;
      }
      return [...prev, paneId];
    });
  };

  const confirmSwap = () => {
    if (selectedIds.length !== 2) {
      return;
    }
    const pair: [string, string] = [selectedIds[0], selectedIds[1]];
    onSwap(pair[0], pair[1]);
    pushSwapHistory(pair[0], pair[1]);
    setSelectedIds([]);
  };

  const beginLabelEdit = (pane: TerminalPane) => {
    if (editingPaneId === pane.id) {
      return;
    }
    setEditingPaneId(pane.id);
    setDraftLabel(pane.label ?? '');
  };

  const commitLabel = () => {
    if (editingPaneId === null) {
      return;
    }
    onLabelChange(editingPaneId, clampPaneLabel(draftLabel));
    setEditingPaneId(null);
  };

  const cancelLabel = () => {
    setEditingPaneId(null);
  };

  const beginPotentialDrag = (paneId: string, event: React.PointerEvent) => {
    if (swapMode || editingPaneId !== null) {
      return;
    }
    if (event.pointerType === 'mouse' && event.button !== 0) {
      return;
    }
    if (event.isPrimary === false) {
      return;
    }
    dragRef.current = {
      paneId,
      startX: event.clientX,
      startY: event.clientY,
      active: false,
    };
  };

  const currentRects = layoutRects(
    layout,
    panes.map((pane) => pane.id),
  );
  const tileRectOf = (pane: TerminalPane, index: number): PaneRect =>
    currentRects[pane.id] ?? autoRectForIndex(index, panes.length);

  const pct = (value: number): string => `${Math.round(value * 100 * 1e6) / 1e6}%`;

  return (
    <div
      className="adl-layout-card"
      role="dialog"
      aria-modal="true"
      aria-label={t.terminalCustomLayout}
      tabIndex={-1}
      ref={cardRef}
    >
      <div className="adl-layout-card__header">
        <span className="adl-layout-card__title">{t.terminalCustomLayout}</span>
        <div className="adl-layout-card__header-actions">
          {!swapMode ? (
            <button
              type="button"
              className="adl-layout-card__swap-iconbtn"
              onClick={enterSwap}
              aria-label={t.terminalLayoutCardSwapMode}
              title={t.terminalLayoutCardSwapMode}
            >
              <IconSwapPositions size={12} decorative />
            </button>
          ) : null}
          <button
            type="button"
            className="adl-layout-card__close"
            onClick={onClose}
            aria-label={t.close}
          >
            <IconClose size={12} decorative />
          </button>
        </div>
      </div>
      <div className="adl-layout-card__minimap" role="group" aria-label={t.terminalCustomLayout}>
        {panes.map((pane, index) => {
          const rect = tileRectOf(pane, index);
          const selected = selectedIds.includes(pane.id);
          const editing = editingPaneId === pane.id;
          const isDragging = draggingId === pane.id;
          const isDropTarget = dropTargetId === pane.id;
          return (
            <div
              key={pane.id}
              ref={(el) => {
                if (el) {
                  tileEls.current.set(pane.id, el);
                } else {
                  tileEls.current.delete(pane.id);
                }
              }}
              className={`adl-layout-card__tile${pane.id === activePaneId ? ' is-active' : ''}${
                selected ? ' is-selected' : ''
              }${isDragging ? ' is-dragging' : ''}${isDropTarget ? ' is-drop-target' : ''}`}
              style={
                {
                  left: pct(rect.x),
                  top: pct(rect.y),
                  width: pct(rect.w),
                  height: pct(rect.h),
                  '--pane-tile-color': paneColor(pane.colorIndex),
                } as CSSProperties
              }
              role="button"
              tabIndex={0}
              aria-pressed={selected}
              aria-label={
                pane.label
                  ? `${t.terminalCustomLayout} ${pane.label}`
                  : `${t.terminalCustomLayout} ${index + 1}`
              }
              onPointerDown={(event) => beginPotentialDrag(pane.id, event)}
              draggable={false}
              onDragStart={(event) => event.preventDefault()}
              onClickCapture={(event) => {
                if (Date.now() < suppressClickUntilRef.current) {
                  suppressClickUntilRef.current = 0;
                  event.stopPropagation();
                  event.preventDefault();
                }
              }}
              onClick={() => {
                if (swapMode) {
                  toggleSelection(pane.id);
                }
              }}
              onDoubleClick={() => {
                if (!swapMode) {
                  beginLabelEdit(pane);
                }
              }}
              onKeyDown={(event) => {
                if (editingPaneId === pane.id) {
                  return;
                }
                if (event.key === 'Enter' || event.key === ' ') {
                  event.preventDefault();
                  if (swapMode) {
                    toggleSelection(pane.id);
                  } else {
                    beginLabelEdit(pane);
                  }
                }
              }}
            >
              <div className="adl-layout-card__tile-inner">
                {editing ? (
                  <input
                    className="adl-layout-card__label-input"
                    value={draftLabel}
                    autoFocus
                    onChange={(event) => setDraftLabel(event.target.value)}
                    onDoubleClick={(event) => event.stopPropagation()}
                    onKeyDown={(event) => {
                      if (event.key === 'Enter') {
                        commitLabel();
                      } else if (event.key === 'Escape') {
                        // 先只取消编辑：阻止冒泡，避免文档级 Esc 监听同时关闭卡片。
                        event.stopPropagation();
                        cancelLabel();
                      }
                    }}
                    onBlur={commitLabel}
                  />
                ) : (
                  pane.label
                )}
              </div>
            </div>
          );
        })}
      </div>
      <p className="adl-layout-card__hint" role="status">
        {swapMode ? t.terminalLayoutCardSwapHint : t.terminalLayoutCardAnnotateHint}
      </p>
      {swapMode ? (
        <div className="adl-layout-card__actions adl-layout-card__actions--swap">
          <button
            type="button"
            className="adl-btn adl-btn--ghost adl-btn--square"
            disabled={selectedIds.length !== 2}
            onClick={confirmSwap}
          >
            {t.terminalLayoutCardSwapConfirm}
          </button>
          <button
            type="button"
            className="adl-btn adl-btn--ghost adl-btn--square"
            disabled={swapHistory.length === 0}
            onClick={revertLastSwap}
          >
            {t.terminalLayoutCardSwapRevert}
          </button>
          <button
            type="button"
            className="adl-btn adl-btn--ghost adl-btn--square"
            onClick={exitSwap}
          >
            {t.terminalLayoutCardSwapCancel}
          </button>
        </div>
      ) : null}
    </div>
  );
}
