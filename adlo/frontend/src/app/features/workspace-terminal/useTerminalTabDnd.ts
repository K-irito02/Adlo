import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { MouseEvent as ReactMouseEvent, PointerEvent as ReactPointerEvent } from 'react';
import { useAppStore } from '@stores/slicedStore';
import { createDragGhost, type DragGhostHandle } from '@features/dnd/dragGhost';
import type { DndIndicator } from '@features/dnd/DndOverlay';
import { closestElement, fileRowZone } from '@features/dnd/rowZone';
import type { TerminalTabState } from '@stores/slices/terminalSlice';
import { applyTerminalTabMove, type TerminalTabDropPlan } from './terminalTabDnd';
import { toTerminalTabWorkspaceId } from './terminalWorkspaceIds';

const DRAG_THRESHOLD = 4;
const INDICATOR_INSET = 8;

interface DragSession {
  tabId: string;
  row: HTMLElement;
  pointerId: number;
  startX: number;
  startY: number;
  active: boolean;
  ghost?: DragGhostHandle;
}

interface TerminalTabDndHandlers {
  onPointerDown: (event: ReactPointerEvent<HTMLElement>) => void;
  onClickCapture: (event: ReactMouseEvent<HTMLElement>) => void;
}

interface TerminalTabDndResult {
  indicator: DndIndicator | null;
  handlers: TerminalTabDndHandlers;
}

function insertIndicator(rect: DOMRect, atBottom: boolean): DndIndicator {
  return {
    kind: 'insert',
    top: atBottom ? rect.bottom : rect.top,
    left: rect.left + INDICATOR_INSET,
    width: Math.max(40, rect.width - INDICATOR_INSET * 2),
    height: 2,
  };
}

function intoIndicator(rect: DOMRect): DndIndicator {
  return {
    kind: 'into',
    top: rect.top,
    left: rect.left,
    width: rect.width,
    height: rect.height,
  };
}

function invalidIndicator(rect: DOMRect): DndIndicator {
  return {
    kind: 'invalid',
    top: rect.top,
    left: rect.left,
    width: rect.width,
    height: rect.height,
  };
}

/**
 * 终端面板左侧标签树的指针拖拽：只有终端标签行可拖；顶层工作区文件夹不可拖，
 * 但可作为「放入」目标。标签行按上下半区插入前/后，工作区头或条目空白区放入该工作区。
 */
export function useTerminalTabDnd(terminalTabs: TerminalTabState[]): TerminalTabDndResult {
  // 只渲染面板标签；集合只用于校验命中的拖拽/目标标签仍是当前渲染的面板标签。
  const visibleTabIds = useMemo(() => new Set(terminalTabs.map((tab) => tab.id)), [terminalTabs]);
  const visibleTabIdsRef = useRef(visibleTabIds);
  visibleTabIdsRef.current = visibleTabIds;

  const sessionRef = useRef<DragSession | null>(null);
  const suppressClickRef = useRef(false);
  const lastPlanRef = useRef<TerminalTabDropPlan | null>(null);
  const [indicator, setIndicator] = useState<DndIndicator | null>(null);

  const cleanup = useCallback(() => {
    sessionRef.current?.ghost?.remove();
    sessionRef.current = null;
    lastPlanRef.current = null;
    setIndicator(null);
    document.body.classList.remove('adl-tree-dnd-dragging');
    document.body.classList.remove('adl-tree-dnd-not-allowed');
  }, []);

  useEffect(() => () => cleanup(), [cleanup]);

  const computeDrop = useCallback(
    (target: EventTarget | null, clientY: number, tabId: string): TerminalTabDropPlan | null => {
      const row = closestElement(target, '[data-terminal-tab-id]');
      if (row) {
        const targetTabId = row.dataset.terminalTabId;
        if (!targetTabId || !visibleTabIdsRef.current.has(targetTabId)) {
          return null;
        }
        const rect = row.getBoundingClientRect();
        if (targetTabId === tabId) {
          return { kind: 'invalid', indicator: invalidIndicator(rect) };
        }
        const position = fileRowZone(clientY, rect);
        return {
          kind: 'insert',
          tabId,
          targetTabId,
          position,
          indicator: insertIndicator(rect, position === 'after'),
        };
      }

      const workspaceEntry = closestElement(target, '[data-workspace-id]');
      const domWorkspaceId = workspaceEntry?.dataset.workspaceId;
      if (!workspaceEntry || domWorkspaceId === undefined) {
        return null;
      }
      const header =
        workspaceEntry.querySelector<HTMLElement>('.adl-multitree-entry__header') ?? workspaceEntry;
      return {
        kind: 'into',
        tabId,
        targetWorkspaceId: toTerminalTabWorkspaceId(domWorkspaceId),
        indicator: intoIndicator(header.getBoundingClientRect()),
      };
    },
    [],
  );

  const applyPlan = useCallback((plan: TerminalTabDropPlan | null) => {
    if (!plan || plan.kind === 'invalid') {
      return;
    }
    const state = useAppStore.getState();
    // 应用到完整 store 标签（含中心标签），避免只回写面板子集把中心标签丢掉。
    const next = applyTerminalTabMove(state.terminalTabs, plan);
    if (next) {
      state.terminalReorderTabs(next);
    }
  }, []);

  const handlePointerDown = useCallback((event: ReactPointerEvent<HTMLElement>) => {
    if (event.button > 0) {
      return;
    }
    const target = event.target;
    if (
      !(target instanceof Element) ||
      target.closest('input, textarea, select, .adl-tool-list__item-actions')
    ) {
      return;
    }
    const row = closestElement(target, '[data-terminal-tab-id]');
    const tabId = row?.dataset.terminalTabId;
    if (!row || !tabId || !visibleTabIdsRef.current.has(tabId)) {
      return;
    }
    lastPlanRef.current = null;
    sessionRef.current = {
      tabId,
      row,
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      active: false,
    };
  }, []);

  const handleClickCapture = useCallback((event: ReactMouseEvent<HTMLElement>) => {
    if (!suppressClickRef.current) {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
  }, []);

  useEffect(() => {
    const handleMove = (event: PointerEvent) => {
      const session = sessionRef.current;
      if (!session) {
        return;
      }
      if (event.pointerId !== session.pointerId) {
        return;
      }
      if (!session.active && event.pointerType === 'mouse' && event.buttons === 0) {
        cleanup();
        return;
      }
      if (!session.active) {
        if (
          Math.hypot(event.clientX - session.startX, event.clientY - session.startY) <
          DRAG_THRESHOLD
        ) {
          return;
        }
        session.active = true;
        session.ghost = createDragGhost(session.row, event.clientX, event.clientY);
        try {
          session.row.setPointerCapture(session.pointerId);
        } catch {
          // Pointer capture is best-effort; window listeners still handle the drag.
        }
        document.body.classList.add('adl-tree-dnd-dragging');
      }
      event.preventDefault();
      session.ghost?.move(event.clientX, event.clientY);
      const target = document.elementFromPoint(event.clientX, event.clientY);
      const plan = computeDrop(target, event.clientY, session.tabId);
      lastPlanRef.current = plan;
      setIndicator(plan?.indicator ?? null);
      document.body.classList.toggle('adl-tree-dnd-not-allowed', plan?.kind === 'invalid');
    };

    const handleUp = (event: PointerEvent) => {
      const session = sessionRef.current;
      if (!session) {
        return;
      }
      if (event.pointerId !== session.pointerId) {
        return;
      }
      const wasActive = session.active;
      const plan = lastPlanRef.current;
      if (wasActive) {
        event.preventDefault();
        suppressClickRef.current = true;
        if (plan) {
          applyPlan(plan);
        }
      }
      cleanup();
      window.setTimeout(() => {
        suppressClickRef.current = false;
      }, 0);
    };

    const handleCancel = () => cleanup();

    const blockClick = (event: MouseEvent) => {
      if (!suppressClickRef.current) {
        return;
      }
      event.preventDefault();
      event.stopPropagation();
    };

    window.addEventListener('pointermove', handleMove, { passive: false, capture: true });
    window.addEventListener('pointerup', handleUp, true);
    window.addEventListener('pointercancel', handleCancel, true);
    window.addEventListener('blur', cleanup);
    document.addEventListener('click', blockClick, true);
    document.addEventListener('auxclick', blockClick, true);
    return () => {
      window.removeEventListener('pointermove', handleMove, true);
      window.removeEventListener('pointerup', handleUp, true);
      window.removeEventListener('pointercancel', handleCancel, true);
      window.removeEventListener('blur', cleanup);
      document.removeEventListener('click', blockClick, true);
      document.removeEventListener('auxclick', blockClick, true);
    };
  }, [applyPlan, cleanup, computeDrop]);

  return {
    indicator,
    handlers: {
      onPointerDown: handlePointerDown,
      onClickCapture: handleClickCapture,
    },
  };
}
