import { useCallback, useEffect, useRef, useState } from 'react';
import type { MouseEvent as ReactMouseEvent, PointerEvent as ReactPointerEvent } from 'react';
import { createDragGhost, type DragGhostHandle } from '@features/dnd/dragGhost';
import { closestElement } from '@features/dnd/rowZone';
import { useAppStore } from '@stores/slicedStore';
import type { PluginCategoryMove } from '@stores/slices/pluginCategoryOrder';
import {
  categoryNodeKey,
  isDescendant,
  pluginNodeKey,
  siblingKeysFor,
} from '@stores/slices/pluginCategoryOrder';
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

/**
 * 顶层（分类行的 `parent === null`）插入。
 *
 * 顶层没有插件，顺序仍以 `pluginCategories` 数组表达；锚点下标按数组位置算。
 * 插件没有「顶层」概念（插件必须属于某个分类），因此只有分类能走这条路径。
 */
function computeTopLevelInsert(
  payload: DragPayload,
  info: { kind: 'category' | 'plugin'; id: string },
  after: boolean,
  rect: DOMRect,
  insertLine: (after: boolean) => PluginTreeDndIndicator,
): DropComputation | null {
  if (info.kind !== 'category') {
    return { indicator: insertLine(after) };
  }
  if (payload.kind !== 'category') {
    // 插件拖到顶层分类行上下缘 = 插到该分类内部的最前/最后。
    const state = useAppStore.getState();
    const moveState = {
      pluginCategories: state.pluginCategories,
      pluginCategoryByPlugin: state.pluginCategoryByPlugin,
      pluginCategoryOrder: state.pluginCategoryOrder,
      pluginIds: state.plugins.map((plugin) => plugin.id),
    };
    const sequence = siblingKeysFor(moveState, info.id);
    const index = after ? sequence.length : 0;
    return {
      move: {
        kind: 'plugin',
        id: payload.id,
        target: { kind: 'insert', categoryId: info.id, index },
      },
      indicator: insertLine(after),
    };
  }
  const state = useAppStore.getState();
  const siblings = state.pluginCategories.filter((category) => category.parent === null);
  const ownIndex = siblings.findIndex((category) => category.id === info.id);
  let index = (ownIndex < 0 ? 0 : ownIndex) + (after ? 1 : 0);
  const movingIndex = siblings.findIndex((category) => category.id === payload.id);
  if (movingIndex >= 0 && movingIndex < index) {
    index -= 1;
  }
  void rect;
  return {
    move: {
      kind: 'category',
      id: payload.id,
      target: { kind: 'insert', parent: null, index },
    },
    indicator: insertLine(after),
  };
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
 * 行内三区判定：上 / 下各 25% 为插入带，中间 50% 为放入带。
 *
 * 与文件面板 / 浏览器书签树的 `rowZone` 同一口径：**拖到两行之间**才插入，
 * **落到行上**才放入。此前分类行用 30/40/30（插入带偏宽、行中间容易误判成插入），
 * 插件行则整行都算插入，两处都与其它面板不一致（用户反馈）。
 */
function rowZone(clientY: number, rect: DOMRect): 'before' | 'after' | 'middle' {
  const y = clientY - rect.top;
  if (y <= rect.height * 0.25) {
    return 'before';
  }
  if (y >= rect.height * 0.75) {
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

  /**
   * 以某一行为锚点计算落点（主命中路径与「最近行」兜底共用同一套规则）。
   *
   * 落点语义与文件面板 / 浏览器书签树一致：
   * - 行的**上 / 下边缘**（各 25%）→ 插到这个兄弟位置；
   * - 行的**中间带**（50%）→ 放入（仅分类行；插件没有「放进插件」的语义）。
   *
   * 同级序列是「子目录 + 插件」混合的一条顺序表，所以插件行也能作为插入锚点：
   * 把插件拖到某个子目录之上，或把子目录拖到某个插件之下，都只改顺序表。
   */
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
      const moveState = {
        pluginCategories: state.pluginCategories,
        pluginCategoryByPlugin: state.pluginCategoryByPlugin,
        pluginCategoryOrder: state.pluginCategoryOrder,
        pluginIds: state.plugins.map((plugin) => plugin.id),
      };
      // 缝隙兜底时由调用方给定方向；否则按行的上下/中间三区判定。
      const zone =
        insertAfterHint === undefined
          ? rowZone(clientY, rect)
          : insertAfterHint
            ? 'after'
            : 'before';

      if (zone === 'middle') {
        // 中间带 = 放入。只有分类能作为「放入」目标（分类可嵌套分类 / 收纳插件）。
        if (info.kind === 'category') {
          const move: PluginCategoryMove =
            payload.kind === 'plugin'
              ? { kind: 'plugin', id: payload.id, target: { kind: 'into', categoryId: info.id } }
              : { kind: 'category', id: payload.id, target: { kind: 'into', categoryId: info.id } };
          return { move, indicator: indicatorFor('into') };
        }
        // 插件行中部：没有「放进插件」这种语义。
        return { indicator: indicatorFor('invalid') };
      }

      const after = zone === 'after';

      // 锚点所在的「同级序列」及其父级：分类行的父级是它的 parent，插件行的父级是
      // 它当前归属的分类。两者都指向同一条混合顺序表。
      const anchorKey =
        info.kind === 'category' ? categoryNodeKey(info.id) : pluginNodeKey(info.id);
      const parentCategoryId =
        info.kind === 'category'
          ? (state.pluginCategories.find((c) => c.id === info.id)?.parent ?? null)
          : (state.pluginCategoryByPlugin[info.id] ?? DEFAULT_PLUGIN_CATEGORY);
      if (parentCategoryId === null) {
        // 顶层没有插件，只有分类：顶层顺序仍以 pluginCategories 数组表达。
        return computeTopLevelInsert(payload, info, after, rect, insertLine);
      }

      const sequence = siblingKeysFor(moveState, parentCategoryId);
      const movingKey =
        payload.kind === 'category' ? categoryNodeKey(payload.id) : pluginNodeKey(payload.id);
      const anchorIndex = sequence.indexOf(anchorKey);
      let index = anchorIndex < 0 ? sequence.length : anchorIndex + (after ? 1 : 0);
      // `reinsert` 在「移除后」的列表上下标：被拖项原本在前面时要前移一位。
      const movingIndex = sequence.indexOf(movingKey);
      if (movingIndex >= 0 && movingIndex < index) {
        index -= 1;
      }

      if (payload.kind === 'category') {
        // 拖进自己的后代是非法的（会形成环）。
        if (
          info.kind === 'category' &&
          (info.id === payload.id || isDescendant(state.pluginCategories, info.id, payload.id))
        ) {
          return { indicator: indicatorFor('invalid') };
        }
        return {
          move: {
            kind: 'category',
            id: payload.id,
            target: { kind: 'insert', parent: parentCategoryId, index },
          },
          indicator: insertLine(after),
        };
      }

      return {
        move: {
          kind: 'plugin',
          id: payload.id,
          target: { kind: 'insert', categoryId: parentCategoryId, index },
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
