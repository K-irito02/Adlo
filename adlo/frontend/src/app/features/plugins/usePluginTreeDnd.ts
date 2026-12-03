import { useCallback, useEffect, useRef, useState } from 'react';
import type { MouseEvent as ReactMouseEvent, PointerEvent as ReactPointerEvent } from 'react';
import { createDragGhost, type DragGhostHandle } from '@features/dnd/dragGhost';
import { closestElement, rowZone } from '@features/dnd/rowZone';
import { useAppStore } from '@stores/slicedStore';
import type { PluginCategoryMove } from '@stores/slices/pluginCategoryOrder';
import { DEFAULT_PLUGIN_CATEGORY } from '@stores/slices/pluginCategorySlice';

const DRAG_THRESHOLD = 4;

interface DragPayload {
  kind: 'category' | 'plugin';
  id: string;
}

interface DragSession {
  payload: DragPayload;
  row: HTMLElement;
  startX: number;
  startY: number;
  active: boolean;
  ghost?: DragGhostHandle;
}

export interface PluginTreeDndIndicator {
  kind: 'insert' | 'into' | 'invalid';
  top: number;
  left: number;
  width: number;
  height: number;
}

interface DropComputation {
  move?: PluginCategoryMove;
  indicator: PluginTreeDndIndicator;
}

interface PluginTreeDndHandlers {
  onPointerDown: (event: ReactPointerEvent<HTMLElement>) => void;
  onClickCapture: (event: ReactMouseEvent<HTMLElement>) => void;
}

interface PluginTreeDndResult {
  indicator: PluginTreeDndIndicator | null;
  handlers: PluginTreeDndHandlers;
}

/** 行元素上记录拖拽语义：`data-plugin-dnd="category:<id>" | "plugin:<id>"`。 */
function parseDndTarget(row: HTMLElement | null): DragPayload | null {
  const raw = row?.dataset.pluginDnd;
  if (!raw) {
    return null;
  }
  const [kind, id] = raw.split(':');
  if ((kind === 'category' || kind === 'plugin') && id) {
    return { kind, id };
  }
  return null;
}

/**
 * 插件目录树的 Pointer 拖拽（票 11）。
 *
 * 与文件树 / 书签树同构：4px 阈值后启用，`elementFromPoint` 命中目标行，
 * 抬起副本固定跟随光标；禁止 HTML5 DnD（见 ADR 0025）。落点判定：
 * - 落到分类头：插件「放入该分类」，分类「嵌套进该分类」；
 * - 落到行上下 20%：按层级插入；无效落点（父目录进后代、自环）标红并拒绝。
 */
export function usePluginTreeDnd(): PluginTreeDndResult {
  const movePluginCategoryNode = useAppStore((s) => s.movePluginCategoryNode);
  const sessionRef = useRef<DragSession | null>(null);
  const suppressClickRef = useRef(false);
  const lastComputationRef = useRef<DropComputation | null>(null);
  const [indicator, setIndicator] = useState<PluginTreeDndIndicator | null>(null);

  const cleanup = useCallback(() => {
    sessionRef.current?.ghost?.remove();
    sessionRef.current = null;
    lastComputationRef.current = null;
    setIndicator(null);
    document.body.classList.remove('adl-plugin-dnd-dragging');
    document.body.classList.remove('adl-plugin-dnd-not-allowed');
  }, []);

  useEffect(() => () => cleanup(), [cleanup]);

  const computeDrop = useCallback(
    (
      target: EventTarget | null,
      clientX: number,
      clientY: number,
      payload: DragPayload,
    ): DropComputation | null => {
      const row = closestElement(target, '[data-plugin-dnd]');
      if (!row) {
        // 树外空白：分类拖出即「恢复为顶层目录」；插件拖出无有效语义（忽略）。
        if (payload.kind === 'category') {
          const roots = useAppStore.getState().pluginCategories.filter((c) => c.parent === null);
          return {
            move: {
              kind: 'category',
              id: payload.id,
              target: { kind: 'new-root', index: roots.length },
            },
            indicator: { kind: 'insert', top: clientY, left: clientX, width: 80, height: 2 },
          };
        }
        return null;
      }
      const info = parseDndTarget(row);
      if (!info) {
        return null;
      }
      const rect = row.getBoundingClientRect();

      const indicatorFor = (kind: PluginTreeDndIndicator['kind']): PluginTreeDndIndicator => ({
        kind,
        top: rect.top,
        left: rect.left,
        width: rect.width,
        height: rect.height,
      });

      // 落到分类头：整行视为「放入该分类」目标（分类嵌套 / 插件改归属）。
      const isCategoryHead = info.kind === 'category';
      const zone = rowZone(clientY, rect);

      if (isCategoryHead && zone === 'middle') {
        const move: PluginCategoryMove =
          payload.kind === 'plugin'
            ? { kind: 'plugin', id: payload.id, target: { kind: 'into', categoryId: info.id } }
            : { kind: 'category', id: payload.id, target: { kind: 'into', categoryId: info.id } };
        return { move, indicator: indicatorFor('into') };
      }

      if (info.kind === 'plugin') {
        // 插件需落到分类/插件；分类落到插件行不构成有效目标（拖回顶层走树外空白）。
        if (payload.kind === 'category') {
          return { indicator: indicatorFor('invalid') };
        }
        // 插件行：按前后插入到该插件所在分类。`reinsert` 在「移除后」的列表上下标，
        // 因此索引按去重后坐标计算：目标在被拖拽项之后且同属时，前移一位。
        const categoryId =
          useAppStore.getState().pluginCategoryByPlugin[info.id] ?? DEFAULT_PLUGIN_CATEGORY;
        const order = useAppStore.getState().pluginCategoryOrder[categoryId] ?? [];
        const ownIndex = order.indexOf(info.id);
        let index = (ownIndex < 0 ? 0 : ownIndex) + (zone === 'after' ? 1 : 0);
        const movingOwnIndex = order.indexOf(payload.id);
        if (movingOwnIndex >= 0 && movingOwnIndex < index) {
          index -= 1;
        }
        const move: PluginCategoryMove = {
          kind: 'plugin',
          id: payload.id,
          target: { kind: 'insert', categoryId, index },
        };
        return {
          move,
          indicator: {
            ...indicatorFor('insert'),
            top: zone === 'after' ? rect.bottom : rect.top,
            height: 2,
          },
        };
      }

      // 落在分类头的上下缘：按同一 parent 顺序插入（分类）。
      if (payload.kind === 'category') {
        const parent =
          useAppStore.getState().pluginCategories.find((c) => c.id === info.id)?.parent ?? null;
        const siblings = useAppStore.getState().pluginCategories.filter((c) => c.parent === parent);
        const ownIndex = siblings.findIndex((c) => c.id === info.id);
        let index = (ownIndex < 0 ? 0 : ownIndex) + (zone === 'after' ? 1 : 0);
        const movingOwnIndex = siblings.findIndex((c) => c.id === payload.id);
        if (movingOwnIndex >= 0 && movingOwnIndex < index) {
          index -= 1;
        }
        const move: PluginCategoryMove = {
          kind: 'category',
          id: payload.id,
          target: { kind: 'insert', parent, index },
        };
        return {
          move,
          indicator: {
            ...indicatorFor('insert'),
            top: zone === 'after' ? rect.bottom : rect.top,
            height: 2,
          },
        };
      }

      return { indicator: indicatorFor('invalid') };
    },
    [],
  );

  const handlePointerDown = useCallback((event: ReactPointerEvent<HTMLElement>) => {
    if (event.button > 0) {
      return;
    }
    const row = closestElement(event.target, '[data-plugin-dnd]');
    const payload = parseDndTarget(row);
    if (!row || !payload) {
      return;
    }
    lastComputationRef.current = null;
    sessionRef.current = {
      payload,
      row,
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
      if (!session.active) {
        if (
          Math.hypot(event.clientX - session.startX, event.clientY - session.startY) <
          DRAG_THRESHOLD
        ) {
          return;
        }
        session.active = true;
        session.ghost = createDragGhost(session.row, event.clientX, event.clientY);
        document.body.classList.add('adl-plugin-dnd-dragging');
      }
      event.preventDefault();
      session.ghost?.move(event.clientX, event.clientY);
      const target = document.elementFromPoint(event.clientX, event.clientY);
      const computation = computeDrop(target, event.clientX, event.clientY, session.payload);
      lastComputationRef.current = computation;
      setIndicator(computation?.indicator ?? null);
      document.body.classList.toggle(
        'adl-plugin-dnd-not-allowed',
        computation?.indicator.kind === 'invalid',
      );
    };

    const handleUp = (event: PointerEvent) => {
      const session = sessionRef.current;
      if (!session) {
        return;
      }
      const wasActive = session.active;
      const computation = lastComputationRef.current;
      if (wasActive) {
        event.preventDefault();
        suppressClickRef.current = true;
        if (computation?.move) {
          void movePluginCategoryNode(computation.move);
        }
        // 非法落点（computation.move 缺失）不改数据，仅结束拖拽。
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
  }, [movePluginCategoryNode, cleanup, computeDrop]);

  return {
    indicator,
    handlers: { onPointerDown: handlePointerDown, onClickCapture: handleClickCapture },
  };
}
