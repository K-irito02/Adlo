import { useCallback, useEffect, useRef, useState } from 'react';
import type { MouseEvent as ReactMouseEvent, PointerEvent as ReactPointerEvent } from 'react';
import { createDragGhost, type DragGhostHandle } from '@features/dnd/dragGhost';
import { closestElement } from '@features/dnd/rowZone';
import { useAppStore } from '@stores/slicedStore';
import type { PluginCategoryMoveState } from '@stores/slices/pluginCategoryOrder';
import {
  parsePluginDndTarget,
  resolvePluginDrop,
  resolvePluginGapTarget,
  type PluginDragPayload,
  type PluginDropComputation,
  type PluginDropGeometry,
  type PluginDropRect,
  type PluginGapRow,
  type PluginTreeDndIndicator,
} from './pluginDropResolver';

export type { PluginTreeDndIndicator };

const DRAG_THRESHOLD = 4;
/** 行内上下插入带占比：插件树有意使用 25%，与 `@features/dnd/rowZone` 的 20% 不同。 */
const ROW_INSERT_BAND = 0.25;

interface DragSession {
  payload: PluginDragPayload;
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
function rowZone(clientY: number, rect: PluginDropRect): 'before' | 'middle' | 'after' {
  const y = clientY - rect.top;
  if (y <= rect.height * ROW_INSERT_BAND) {
    return 'before';
  }
  if (y >= rect.height * (1 - ROW_INSERT_BAND)) {
    return 'after';
  }
  return 'middle';
}

function toDropRect(rect: DOMRect): PluginDropRect {
  return { top: rect.top, left: rect.left, width: rect.width, height: rect.height };
}

function readMoveState(): PluginCategoryMoveState {
  const state = useAppStore.getState();
  return {
    pluginCategories: state.pluginCategories,
    pluginCategoryByPlugin: state.pluginCategoryByPlugin,
    pluginCategoryOrder: state.pluginCategoryOrder,
    pluginIds: state.plugins.map((plugin) => plugin.id),
  };
}

/** 量测所有带拖拽语义的行，供缝隙兜底的纯几何判定选择最近行。 */
function readGapRows(): PluginGapRow[] {
  return Array.from(document.querySelectorAll<HTMLElement>('[data-plugin-dnd]')).flatMap((row) => {
    const anchor = parsePluginDndTarget(row.dataset.pluginDnd);
    return anchor ? [{ anchor, rect: toDropRect(row.getBoundingClientRect()) }] : [];
  });
}

/**
 * 插件目录树的 Pointer 拖拽（票 11）。
 *
 * 与文件树 / 书签树同构：4px 阈值后启用，`elementFromPoint` 命中目标行，
 * 抬起副本固定跟随光标；禁止 HTML5 DnD（见 ADR 0025）。落点判定按行内三区：
 * - 行的**中间带**（50%）：插件「放入该分类」、分类「嵌套进该分类」（仅分类行）；
 * - 行的**上下缘**（各 25%）：插到该行的同级兄弟位置（分类与插件都可作锚点）。
 * 无效落点（分类拖进自己或后代）标红并拒绝。
 *
 * 本 hook 只做 DOM 适配（量测、指针捕获、ghost、缝隙最近行）；合法落点、
 * 环校验与插入下标由 `pluginDropResolver` 的纯函数计算。
 */
export function usePluginTreeDnd(): PluginTreeDndResult {
  const movePluginCategoryNode = useAppStore((s) => s.movePluginCategoryNode);
  const sessionRef = useRef<DragSession | null>(null);
  const suppressClickRef = useRef(false);
  const lastComputationRef = useRef<PluginDropComputation | null>(null);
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
      payload: PluginDragPayload,
      tree: HTMLElement | null,
    ): PluginDropComputation | null => {
      // 拖出插件导航树（例如拖到主内容区的「插件界面」iframe 上）：两种语义都
      // 不做任何改动，也不画落点。此前分类会被当成「树外空白」恢复成顶层目录，
      // 用户看到的是「拖到插件界面上，分类自己跳回顶层」。
      if (tree && !(target instanceof Node && tree.contains(target))) {
        return null;
      }
      const state = readMoveState();
      const pointer = { x: clientX, y: clientY };
      const row = closestElement(target, '[data-plugin-dnd]');
      if (row) {
        const anchor = parsePluginDndTarget(row.dataset.pluginDnd);
        if (anchor) {
          const rect = toDropRect(row.getBoundingClientRect());
          const geometry: PluginDropGeometry = { rect, pointer };
          const computed = resolvePluginDrop(
            state,
            payload,
            anchor,
            rowZone(clientY, rect),
            geometry,
          );
          if (computed) {
            return computed;
          }
        }
      }
      // 落在行与行之间的缝隙（树容器的 padding / 行间 gap）：按光标纵向位置
      // 找最近一行，判定「插到它前面 / 后面」。否则这些缝隙会被当成「树外空白」，
      // 拖到两行之间就变成「恢复顶层」而不是插入。
      //
      // 最近行若算出非法落点（例如嵌套分类拖到自己的行旁缝隙），当前实现保留
      // resolver 返回的 invalid 计算结果，不回落成「恢复顶层」。
      const gap = resolvePluginGapTarget(clientY, readGapRows());
      if (gap) {
        const computed = resolvePluginDrop(state, payload, gap.anchor, gap.zone, {
          rect: gap.rect,
          pointer,
        });
        if (computed) {
          return computed;
        }
      }
      // 树内空白：分类拖出即「恢复为顶层目录」；插件拖出无有效语义（忽略）。
      return resolvePluginDrop(state, payload, null, null, { pointer });
    },
    [],
  );

  const handlePointerDown = useCallback((event: ReactPointerEvent<HTMLElement>) => {
    if (event.button > 0) {
      return;
    }
    const row = closestElement(event.target, '[data-plugin-dnd]');
    const payload = parsePluginDndTarget(row?.dataset.pluginDnd);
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
