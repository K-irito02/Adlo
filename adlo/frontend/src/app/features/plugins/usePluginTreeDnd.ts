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
  /** 导航树根：落点在它之外（主内容区 / 插件界面 iframe）时整次拖拽忽略。 */
  tree: HTMLElement | null;
  /** 发起拖拽的那根指针；多指 / 别的指针的移动必须忽略。 */
  pointerId: number;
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
 * 插件自身没有「顶层归属」，但把插件拖到顶层分类行的上下缘是合法操作——
 * 语义是「插到该分类内部的最前 / 最后」，由本函数开头的插件分支处理。
 */
function computeTopLevelInsert(
  payload: DragPayload,
  info: { kind: 'category' | 'plugin'; id: string },
  after: boolean,
  insertLine: (after: boolean) => PluginTreeDndIndicator,
): DropComputation | null {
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
 * 阈值 25% 是本轮按用户要求定下的，**与** `@features/dnd/rowZone` 的 20%
 * **不同**——两者刻意分开，改动其中一处不会静默影响另一处。语义一致：
 * 拖到行的上下缘算插入，落到行中央算放入。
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
 * `targetId` 是否就是 `payloadCategoryId` 本身或其后代。
 *
 * 拖拽环校验的统一判据：「放入」与「插入」两条路径都必须用它，
 * 否则会把分类拖进自己的子树，被 store 拒绝后表现为「有落点、没变化」。
 */
function isSelfOrDescendant(
  categories: Parameters<typeof isDescendant>[0],
  targetId: string,
  payloadCategoryId: string,
): boolean {
  return targetId === payloadCategoryId || isDescendant(categories, targetId, payloadCategoryId);
}

/**
 * 插件目录树的 Pointer 拖拽（票 11）。
 *
 * 与文件树 / 书签树同构：4px 阈值后启用，`elementFromPoint` 命中目标行，
 * 抬起副本固定跟随光标；禁止 HTML5 DnD（见 ADR 0025）。落点判定按行内三区：
 * - 行的**中间带**（50%）：插件「放入该分类」、分类「嵌套进该分类」（仅分类行）；
 * - 行的**上下缘**（各 25%）：插到该行的同级兄弟位置（分类与插件都可作锚点）。
 * 无效落点（分类拖进自己或后代）标红并拒绝。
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
          // 环校验必须覆盖「放入」：把分类拖到自身或后代分类行的中央，若照样亮出
          // 放入高亮，松手会被 store 的 `category-into-self` / `category-into-descendant`
          // 静默拒绝——用户看到「有落点、顺序没变」。插入分支的校验偏下，这里单独判。
          if (
            payload.kind === 'category' &&
            isSelfOrDescendant(state.pluginCategories, info.id, payload.id)
          ) {
            return { indicator: indicatorFor('invalid') };
          }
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
        return computeTopLevelInsert(payload, info, after, insertLine);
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
        // 拖进自己或自己的后代都非法（会形成环）。
        //
        // 校验必须看**锚点所在的那一级**（`parentCategoryId`），而不是只看锚点行
        // 本身是不是分类：把分类 A 拖到 A 内部某个插件行的上下缘时，锚点行是插件，
        // 但那一级的父级仍是 A —— 不校验就会画出合法插入线，松手后被 store 的
        // `category-into-self` / `category-into-descendant` 静默拒绝。
        if (
          info.id === payload.id ||
          (parentCategoryId !== null &&
            isSelfOrDescendant(state.pluginCategories, parentCategoryId, payload.id))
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
      tree: HTMLElement | null,
    ): DropComputation | null => {
      // 拖出插件导航树（例如拖到主内容区的「插件界面」iframe 上）：两种语义都
      // 不做任何改动，也不画落点。此前分类会被当成「树外空白」恢复成顶层目录，
      // 用户看到的是「拖到插件界面上，分类自己跳回顶层」。
      if (tree && !(target instanceof Node && tree.contains(target))) {
        return null;
      }
      const row = closestElement(target, '[data-plugin-dnd]');
      if (row) {
        return computeDropOnRow(row, payload, clientY);
      }
      // 落在行与行之间的缝隙（树容器的 padding / 行间 gap）：按光标纵向位置
      // 找最近一行，判定「插到它前面 / 后面」。否则这些缝隙会被当成「树外空白」，
      // 拖到两行之间就变成「恢复顶层」而不是插入。
      //
      // 关键：最近行若算出**非法落点**（例如嵌套分类拖到自己的行旁缝隙，insert 分支
      // 判为环）必须原样返回该指示器，不能丢弃结果继续往下走——否则会回落成
      // 「恢复顶层」，在一个应判无效的位置静默改变结构。
      const nearest = nearestRowAt(clientY);
      if (nearest) {
        const nearestRect = nearest.getBoundingClientRect();
        const after = clientY > nearestRect.top + nearestRect.height / 2;
        const computed = computeDropOnRow(nearest, payload, clientY, after);
        if (computed) {
          return computed;
        }
      }
      // 树内空白：分类拖出即「恢复为顶层目录」；插件拖出无有效语义（忽略）。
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
      tree: row.closest<HTMLElement>('.adl-plugin-tree'),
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
      // 只认发起拖拽的那根指针；别的指针（多指 / 指针 ID 复用的残留）的移动忽略。
      if (event.pointerId !== session.pointerId) {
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
        // 指针捕获：插件界面是 sandbox iframe（独立文档），不捕获时指针一进
        // iframe 宿主就收不到 pointermove/pointerup——副本停在边界不跟随，
        // 松手也收不到，拖拽看起来「卡掉」。文件树 / 书签树同此处理。
        try {
          session.row.setPointerCapture(session.pointerId);
        } catch {
          // 捕获是尽力而为：窗口级监听仍能兜住未进入 iframe 的路径。
        }
        document.body.classList.add('adl-plugin-dnd-dragging');
      }
      event.preventDefault();
      session.ghost?.move(event.clientX, event.clientY);
      const target = document.elementFromPoint(event.clientX, event.clientY);
      const computation = computeDrop(
        target,
        event.clientX,
        event.clientY,
        session.payload,
        session.tree,
      );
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
      if (event.pointerId !== session.pointerId) {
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
        // 非法 / 忽略的落点（computation.move 缺失）不改数据，仅结束拖拽。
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
