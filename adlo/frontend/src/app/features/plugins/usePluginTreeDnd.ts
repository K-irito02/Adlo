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

/**
 * 分类头 / 分类行的纵向三区判定。
 *
 * 与 `rowZone` 的 20/60/20 相比，把中段（放入）收窄到 40%，上下插入带各占 30%：
 * 分类行只有 24–34px 高，20% 只有 5–7px，鼠标难以稳定落进去（用户反馈
 * 「拖到文件夹之间触发不了插入」）。放入整类仍由行中央那一带承担。
 */
function categoryRowZone(clientY: number, rect: DOMRect): 'before' | 'after' | 'middle' {
  const y = clientY - rect.top;
  if (y <= rect.height * 0.3) {
    return 'before';
  }
  if (y >= rect.height * 0.7) {
    return 'after';
  }
  return 'middle';
}

/**
 * 光标纵向位置最近的拖拽行（找不到即 `null`）。
 *
 * 只用于「光标落在行与行之间的缝隙」这条兜底路径：缝隙本身不在任何
 * `[data-plugin-dnd]` 元素内，但用户意图显然是插到相邻两行之间。
 */
function nearestRowAt(clientY: number): HTMLElement | null {
  const rows = Array.from(document.querySelectorAll<HTMLElement>('[data-plugin-dnd]'));
  let best: HTMLElement | null = null;
  let bestDistance = Number.POSITIVE_INFINITY;
  for (const row of rows) {
    const rect = row.getBoundingClientRect();
    // 点在行内（纵向）时不参与——那属于正常命中路径。
    if (clientY >= rect.top && clientY <= rect.bottom) {
      return null;
    }
    const distance = clientY < rect.top ? rect.top - clientY : clientY - rect.bottom;
    if (distance < bestDistance) {
      bestDistance = distance;
      best = row;
    }
  }
  // 距最近行超过一行高就不算「行间缝隙」，避免把远离树的点击也吸进来。
  if (!best) {
    return null;
  }
  const rect = best.getBoundingClientRect();
  return bestDistance <= rect.height ? best : null;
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

  /** 以某一行为锚点计算落点（主命中路径与「最近行」兜底共用同一套规则）。 */
  const computeDropOnRow = useCallback(
    (
      row: HTMLElement,
      payload: DragPayload,
      clientY: number,
      insertAfterHint?: boolean,
    ): DropComputation | null => {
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
      const insertLine = (after: boolean): PluginTreeDndIndicator => ({
        ...indicatorFor('insert'),
        top: after ? rect.bottom : rect.top,
        height: 2,
      });

      const state = useAppStore.getState();
      const categoryZone = categoryRowZone(clientY, rect);
      const rowMidZone = rowZone(clientY, rect);

      // 分类行整行都参与：中间带 = 放入该分类，上下缘 = 同级插入。
      if (info.kind === 'category') {
        if (insertAfterHint === undefined && categoryZone === 'middle') {
          const move: PluginCategoryMove =
            payload.kind === 'plugin'
              ? { kind: 'plugin', id: payload.id, target: { kind: 'into', categoryId: info.id } }
              : { kind: 'category', id: payload.id, target: { kind: 'into', categoryId: info.id } };
          return { move, indicator: indicatorFor('into') };
        }
        const after = insertAfterHint ?? categoryZone === 'after';
        const parent = state.pluginCategories.find((c) => c.id === info.id)?.parent ?? null;
        const siblings = state.pluginCategories.filter((c) => c.parent === parent);
        let index = siblings.findIndex((c) => c.id === info.id) + (after ? 1 : 0) || 0;
        if (siblings.length === 0) {
          index = 0;
        }
        const movingIndex = siblings.findIndex((c) => c.id === payload.id);
        if (movingIndex >= 0 && movingIndex < index) {
          index -= 1;
        }
        if (payload.kind === 'category') {
          return {
            move: {
              kind: 'category',
              id: payload.id,
              target: { kind: 'insert', parent, index },
            },
            indicator: insertLine(after),
          };
        }
        // 插件拖到分类行上下缘：插到该分类（作为归属）的顺序首/尾。
        const order = state.pluginCategoryOrder[info.id] ?? [];
        const insertAt = after ? order.length : 0;
        return {
          move: {
            kind: 'plugin',
            id: payload.id,
            target: { kind: 'insert', categoryId: info.id, index: insertAt },
          },
          indicator: insertLine(after),
        };
      }

      // 插件行：只支持前后插入（同分类内重排）。
      //
      // 拖**目录**到插件行也是合法操作：同级顺序里子目录排在插件之前，用户把目录
      // 拖到插件的上缘/下缘，表达的是「插到这个兄弟位置」。此前这里直接判 invalid，
      // 于是「把目录插到插件与其它目录之间」做不成（用户反馈）。
      const targetCategoryId = state.pluginCategoryByPlugin[info.id] ?? DEFAULT_PLUGIN_CATEGORY;
      const after = insertAfterHint ?? rowMidZone === 'after';

      if (payload.kind === 'category') {
        // 目录没有「放进插件」的语义：缝隙兜底（insertAfterHint 已给）时按最近行插，
        // 直接命中插件行中部则无效。
        if (insertAfterHint === undefined && rowMidZone === 'middle') {
          return { indicator: indicatorFor('invalid') };
        }
        const parent =
          state.pluginCategories.find((c) => c.id === targetCategoryId)?.parent ?? null;
        const siblings = state.pluginCategories.filter((c) => c.parent === parent);
        const anchorIndex = siblings.findIndex((c) => c.id === targetCategoryId);
        let index = anchorIndex < 0 ? siblings.length : anchorIndex + (after ? 1 : 0);
        const movingIndex = siblings.findIndex((c) => c.id === payload.id);
        if (movingIndex >= 0 && movingIndex < index) {
          index -= 1;
        }
        return {
          move: {
            kind: 'category',
            id: payload.id,
            target: { kind: 'insert', parent, index },
          },
          indicator: insertLine(after),
        };
      }

      // 插件 → 插件：`reinsert` 在「移除后」的列表上下标，因此索引按去重后坐标
      // 计算：目标在被拖拽项之后且同属时，前移一位。
      const order = state.pluginCategoryOrder[targetCategoryId] ?? [];
      const ownIndex = order.indexOf(info.id);
      let index = (ownIndex < 0 ? 0 : ownIndex) + (after ? 1 : 0);
      const movingOwnIndex = order.indexOf(payload.id);
      if (movingOwnIndex >= 0 && movingOwnIndex < index) {
        index -= 1;
      }
      return {
        move: {
          kind: 'plugin',
          id: payload.id,
          target: { kind: 'insert', categoryId: targetCategoryId, index },
        },
        indicator: insertLine(after),
      };
    },
    [],
  );

  const computeDrop = useCallback(
    (
      target: EventTarget | null,
      clientX: number,
      clientY: number,
      payload: DragPayload,
    ): DropComputation | null => {
      const row = closestElement(target, '[data-plugin-dnd]');
      if (row) {
        return computeDropOnRow(row, payload, clientY);
      }
      // 落在行与行之间的缝隙（树容器的 padding / 行间 gap）：按光标纵向位置
      // 找最近一行，判定「插到它前面 / 后面」。否则这些缝隙会被当成「树外空白」，
      // 拖到两行之间就变成「恢复顶层」而不是插入。
      const nearest = nearestRowAt(clientY);
      if (nearest) {
        const nearestRect = nearest.getBoundingClientRect();
        const after = clientY > nearestRect.top + nearestRect.height / 2;
        const computed = computeDropOnRow(nearest, payload, clientY, after);
        if (computed?.move) {
          return computed;
        }
      }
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
    },
    [computeDropOnRow],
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
