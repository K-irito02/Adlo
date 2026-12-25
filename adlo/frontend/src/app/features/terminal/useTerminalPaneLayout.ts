import { useCallback, useEffect, useRef, useState } from 'react';
import { scheduleTerminalFrame, cancelTerminalFrame } from './terminalTiming';
import {
  autoRectForIndex,
  collectTreePaneIds,
  defaultPaneLayout,
  deriveTreeRects,
  dragTreeDivider,
  equalizeTree,
  layoutRects,
  listTreeDividers,
  MIN_PANE_H,
  MIN_PANE_W,
  normalizePaneLayout,
  reconcileTreeWithPaneIds,
  splitLeaf,
  splitPaneRect,
  swapTreeLeaves,
  terminalPaneLayoutStore,
  type PaneLayoutMode,
  type PaneRect,
  type TerminalPaneLayout,
  type TreeDividerSegment,
} from './terminalPaneLayout';
import type { TerminalSplitDirection } from '@shared/terminalSplit';

export type FreeDragEdge = 'move' | 'n' | 's' | 'e' | 'w' | 'ne' | 'nw' | 'se' | 'sw';

/**
 * 自由拖拽中窗格的置顶层级：高于活动窗格（z 2）与手柄（z 3/4），保证拖拽全程可见。
 * 完整层叠表见 terminal-panel.css（free 层叠全表注释），改值须两边同步。
 */
export const DRAG_Z_INDEX = '10';

interface UseTerminalPaneLayoutParams {
  containerRef: React.RefObject<HTMLDivElement | null>;
  activeTabId: string | undefined;
  /** 该标签当前窗格 id（真源）。 */
  paneIds: string[];
}

interface UseTerminalPaneLayoutReturn {
  layout: TerminalPaneLayout;
  setMode: (mode: PaneLayoutMode) => void;
  resetAuto: () => void;
  handleDividerPointerDown: (segment: TreeDividerSegment, e: React.PointerEvent) => void;
  handleFreeDragPointerDown: (paneId: string, edge: FreeDragEdge, e: React.PointerEvent) => void;
  /** 四向切分：更新布局树（与自由模式 freeRects）；窗格过小/非法返回 false，调用方随后把 newPaneId 加入 store。 */
  splitPane: (
    activePaneId: string,
    direction: TerminalSplitDirection,
    newPaneId: string,
  ) => boolean;
  /** 交换两个窗格在布局树中的位置（自定义布局卡片用）。 */
  swapPaneRects: (a: string, b: string) => void;
}

/** 仅用于拖拽期就地写入几何预览：按 paneId 找到 `.adl-terminal-pane` 元素。 */
function findPaneElement(container: HTMLElement | null, paneId: string): HTMLElement | null {
  if (!container) {
    return null;
  }
  const marker = Array.from(container.querySelectorAll<HTMLElement>('[data-pane-id]')).find(
    (el) => el.dataset.paneId === paneId,
  );
  if (!marker) {
    return null;
  }
  return marker.closest<HTMLElement>('.adl-terminal-pane') ?? marker;
}

/**
 * 拖拽换算的「分母」：优先取内层网格 `.adl-terminal-pane-grid` 的实测尺寸。
 * 容器自身即网格（测试 / 简化 DOM）时直接用容器；尺寸取元素 rect 与
 * `scroll*` 的较大值，兜底 1 以避免零除。
 */
export function measureGridContent(container: HTMLElement | null): {
  width: number;
  height: number;
} {
  if (!container) {
    return { width: 1, height: 1 };
  }
  const grid = container.matches('.adl-terminal-pane-grid')
    ? container
    : container.querySelector<HTMLElement>('.adl-terminal-pane-grid');
  const target = grid ?? container;
  const rect = target.getBoundingClientRect();
  const width = Math.max(rect.width, target.scrollWidth) || 1;
  const height = Math.max(rect.height, target.scrollHeight) || 1;
  return { width, height };
}

function rectsEqual(a: PaneRect, b: PaneRect): boolean {
  return a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h;
}

/** 以运行时 paneId 为键读取矩形：只认自有属性，避免 constructor / __proto__ 命中原型链。 */
function ownGetRect(record: Record<string, PaneRect>, key: string): PaneRect | undefined {
  return Object.hasOwn(record, key) ? record[key] : undefined;
}

/** 写入动态 paneId 键：defineProperty 避免 __proto__ 触发原型 setter。 */
function ownSetRect(record: Record<string, PaneRect>, key: string, rect: PaneRect): void {
  Object.defineProperty(record, key, {
    value: rect,
    enumerable: true,
    configurable: true,
    writable: true,
  });
}

function pct(value: number): string {
  return `${Math.round(value * 100 * 1e6) / 1e6}%`;
}

function applyRectStyle(el: HTMLElement, rect: PaneRect): void {
  el.style.left = pct(rect.x);
  el.style.top = pct(rect.y);
  el.style.width = pct(rect.w);
  el.style.height = pct(rect.h);
}

/**
 * 按给定布局树就地刷新所有窗格与所有边界段（拖拽预览 / 取消恢复共用）。
 * 以分割节点路径（data-divider-path）定位分隔线元素，拖动任何一段时其它段同步更新。
 */
function applyTreePreview(container: HTMLElement, tree: TerminalPaneLayout['tree']): void {
  const rects = deriveTreeRects(tree);
  for (const [paneId, rect] of Object.entries(rects)) {
    const el = findPaneElement(container, paneId);
    if (el) {
      applyRectStyle(el, rect);
    }
  }
  const dividers = Array.from(container.querySelectorAll<HTMLElement>('[data-divider-path]'));
  if (dividers.length === 0) {
    return;
  }
  const byPath = new Map(dividers.map((el) => [el.dataset.dividerPath ?? '', el] as const));
  for (const segment of listTreeDividers(tree)) {
    const el = byPath.get(segment.path);
    if (!el) {
      continue;
    }
    if (segment.orientation === 'vertical') {
      el.style.left = pct(segment.position);
      el.style.top = pct(segment.start);
      el.style.height = pct(segment.end - segment.start);
    } else {
      el.style.top = pct(segment.position);
      el.style.left = pct(segment.start);
      el.style.width = pct(segment.end - segment.start);
    }
  }
}

/**
 * 同一标签内窗格集合变化（增/删）时修复布局：
 * - tree：剪掉已删除窗格（分支折叠）；补入缺失窗格（优先填 null 占位叶，否则在锚点旁右分屏）；
 * - equal：freeRects 保持为空；
 * - free：freeRects 剪掉已删除窗格，给缺失窗格补旧网格兜底。
 * 纯顺序变化（交换/重排不改集合）不改布局。
 */
function reconcileLayout(
  layout: TerminalPaneLayout,
  paneIds: readonly string[],
): TerminalPaneLayout | null {
  const treeIds = collectTreePaneIds(layout.tree);
  const idSet = new Set(paneIds);
  const treeMissing = paneIds.some((id) => !treeIds.includes(id));
  const treeRemoved = treeIds.some((id) => !idSet.has(id));
  const treeNeeds = treeMissing || treeRemoved;
  let freeNeeds = false;
  if (layout.mode === 'free') {
    const freeKeys = Object.keys(layout.freeRects);
    freeNeeds =
      freeKeys.some((id) => !idSet.has(id)) ||
      paneIds.some((id) => !ownGetRect(layout.freeRects, id));
  }
  if (!treeNeeds && !freeNeeds) {
    return null;
  }
  const nextTree = reconcileTreeWithPaneIds(layout.tree, paneIds);
  if (layout.mode === 'equal') {
    return { mode: 'equal', tree: nextTree, freeRects: {} };
  }
  const freeRects: Record<string, PaneRect> = {};
  paneIds.forEach((id, index) => {
    ownSetRect(
      freeRects,
      id,
      ownGetRect(layout.freeRects, id) ?? autoRectForIndex(index, paneIds.length),
    );
  });
  return { mode: 'free', tree: nextTree, freeRects };
}

/**
 * 按标签加载/保存多窗格布局并驱动拖拽交互的 Hook。
 *
 * 载入：`activeTabId` 变化时读取该标签存储并归一化为布局树；已有存储内容变化或窗格集合变化时落盘（compat-allow: 已发布 v0.1.11 落盘的 adl:terminal.paneLayout 网格格式迁移）。
 * 布局：均分模式以 tree 为真源（边界线 = 各分割节点）；自由模式用 freeRects 渲染并保留 tree。
 * 拖拽：`setPointerCapture` + rAF 节流；拖拽期按最新树就地刷新全部窗格与全部边界段，松手才提交。
 */
export function useTerminalPaneLayout({
  containerRef,
  activeTabId,
  paneIds,
}: UseTerminalPaneLayoutParams): UseTerminalPaneLayoutReturn {
  const [layout, setLayout] = useState<TerminalPaneLayout>(() => defaultPaneLayout(paneIds));
  const layoutRef = useRef(layout);
  const paneIdsRef = useRef(paneIds);
  paneIdsRef.current = paneIds;
  const loadedTabKeyRef = useRef<string | null>(null);
  const activeDragsRef = useRef<Set<() => void>>(new Set());

  useEffect(() => {
    layoutRef.current = layout;
  }, [layout]);

  // 稳定的顺序键：调用方常传内联数组，直接依赖 `paneIds` 会在每次渲染跑 effect。
  const paneOrderKey = paneIds.join('\u0000');

  useEffect(() => {
    const orderedPaneIds = paneOrderKey.length > 0 ? paneOrderKey.split('\u0000') : [];
    const tabKey = activeTabId ?? '\u0000none';
    if (loadedTabKeyRef.current !== tabKey) {
      loadedTabKeyRef.current = tabKey;
      const stored = terminalPaneLayoutStore.loadForTab(activeTabId);
      const normalized = stored
        ? normalizePaneLayout(stored, orderedPaneIds)
        : defaultPaneLayout(orderedPaneIds);
      const next = reconcileLayout(normalized, orderedPaneIds) ?? normalized;
      layoutRef.current = next;
      setLayout(next);
      if (activeTabId && stored && JSON.stringify(stored) !== JSON.stringify(next)) {
        terminalPaneLayoutStore.saveForTab(activeTabId, next);
      }
      return;
    }
    const current = layoutRef.current;
    const next = reconcileLayout(current, orderedPaneIds);
    if (next) {
      layoutRef.current = next;
      setLayout(next);
      if (activeTabId) {
        terminalPaneLayoutStore.saveForTab(activeTabId, next);
      }
    }
  }, [activeTabId, paneOrderKey]);

  useEffect(
    () => () => {
      activeDragsRef.current.forEach((teardown) => teardown());
      activeDragsRef.current.clear();
    },
    [],
  );

  const commit = useCallback(
    (next: TerminalPaneLayout) => {
      layoutRef.current = next;
      setLayout(next);
      if (activeTabId) {
        terminalPaneLayoutStore.saveForTab(activeTabId, next);
      }
    },
    [activeTabId],
  );

  /** 注册一次拖拽的清理函数（卸载/松手共用；幂等）。 */
  const registerDrag = useCallback((teardown: () => void) => {
    activeDragsRef.current.add(teardown);
    return teardown;
  }, []);

  const unregisterDrag = useCallback((teardown: () => void) => {
    activeDragsRef.current.delete(teardown);
  }, []);

  /** 均分/平铺模式：拖动某个分割节点的边界，只改该节点 ratio；预览刷新全部窗格与全部边界段。 */
  const handleDividerPointerDown = useCallback(
    (segment: TreeDividerSegment, e: React.PointerEvent) => {
      const container = containerRef.current;
      if (!container) {
        return;
      }
      const baseTree = layoutRef.current.tree;
      if (!baseTree) {
        return;
      }
      e.preventDefault();
      const target = e.currentTarget as HTMLElement;
      target.setPointerCapture?.(e.pointerId);
      const { width, height } = measureGridContent(container);
      const minW = Math.min(0.45, MIN_PANE_W / width);
      const minH = Math.min(0.45, MIN_PANE_H / height);
      const vertical = segment.orientation === 'vertical';
      const start = vertical ? e.clientX : e.clientY;
      let latestTree = baseTree;
      let latestDelta = 0;
      let frame = 0;
      let settled = false;

      const preview = (tree: TerminalPaneLayout['tree']) => {
        applyTreePreview(container, tree);
      };

      const stop = (): boolean => {
        if (settled) {
          return false;
        }
        settled = true;
        if (frame) {
          cancelTerminalFrame(frame);
          frame = 0;
        }
        target.removeEventListener('pointermove', handleMove);
        target.removeEventListener('pointerup', handleUp);
        target.removeEventListener('pointercancel', handleCancel);
        target.removeEventListener('lostpointercapture', handleCancel);
        return true;
      };

      const teardown = () => {
        if (stop()) {
          preview(baseTree);
        }
      };

      const handleMove = (moveEvent: PointerEvent) => {
        const deltaPx = (vertical ? moveEvent.clientX : moveEvent.clientY) - start;
        const result = dragTreeDivider(baseTree, segment.path, deltaPx, width, height, minW, minH);
        if (!result) {
          return;
        }
        latestTree = result.tree;
        latestDelta = result.deltaPx;
        if (frame) {
          return;
        }
        frame = scheduleTerminalFrame(() => {
          frame = 0;
          preview(latestTree);
        });
      };

      const handleUp = () => {
        if (!stop()) {
          return;
        }
        unregisterDrag(teardown);
        target.releasePointerCapture?.(e.pointerId);
        if (Math.abs(latestDelta) < 1e-6) {
          preview(baseTree);
          return;
        }
        commit({ mode: 'equal', tree: latestTree, freeRects: {} });
      };

      const handleCancel = () => {
        if (!stop()) {
          return;
        }
        unregisterDrag(teardown);
        target.releasePointerCapture?.(e.pointerId);
        preview(baseTree);
      };

      target.addEventListener('pointermove', handleMove);
      target.addEventListener('pointerup', handleUp);
      target.addEventListener('pointercancel', handleCancel);
      target.addEventListener('lostpointercapture', handleCancel);
      registerDrag(teardown);
    },
    [commit, containerRef, registerDrag, unregisterDrag],
  );

  /** 自由模式：移动 / 八向边角缩放（归一化 rect）；只改 freeRects，树保持不变。 */
  const handleFreeDragPointerDown = useCallback(
    (paneId: string, edge: FreeDragEdge, e: React.PointerEvent) => {
      const container = containerRef.current;
      if (!container) {
        return;
      }
      const index = paneIdsRef.current.indexOf(paneId);
      if (index < 0) {
        return;
      }
      e.preventDefault();
      const target = e.currentTarget as HTMLElement;
      target.setPointerCapture?.(e.pointerId);
      const { width, height } = measureGridContent(container);
      const startX = e.clientX;
      const startY = e.clientY;
      const paneEl = findPaneElement(container, paneId);
      if (paneEl) {
        paneEl.style.zIndex = DRAG_Z_INDEX;
      }
      const baseLayout = layoutRef.current;
      const base =
        ownGetRect(baseLayout.freeRects, paneId) ??
        autoRectForIndex(index, paneIdsRef.current.length);
      const minW = MIN_PANE_W / width;
      const minH = MIN_PANE_H / height;
      let latest = base;
      let frame = 0;
      let settled = false;

      const handleMove = (moveEvent: PointerEvent) => {
        latest = applyFreeDrag(
          base,
          edge,
          (moveEvent.clientX - startX) / width,
          (moveEvent.clientY - startY) / height,
          minW,
          minH,
        );
        if (frame) {
          return;
        }
        frame = scheduleTerminalFrame(() => {
          frame = 0;
          if (paneEl) {
            applyRectStyle(paneEl, latest);
          }
        });
      };

      const teardown = () => {
        if (settled) {
          return;
        }
        settled = true;
        if (frame) {
          cancelTerminalFrame(frame);
          frame = 0;
        }
        target.removeEventListener('pointermove', handleMove);
        target.removeEventListener('pointerup', handleUp);
        target.removeEventListener('pointercancel', handleUp);
        target.removeEventListener('lostpointercapture', handleUp);
        if (paneEl) {
          paneEl.style.zIndex = '';
        }
      };

      const handleUp = () => {
        teardown();
        unregisterDrag(teardown);
        target.releasePointerCapture?.(e.pointerId);
        if (rectsEqual(latest, base)) {
          return;
        }
        commit({
          mode: 'free',
          tree: baseLayout.tree,
          freeRects: { ...baseLayout.freeRects, [paneId]: latest },
        });
      };

      target.addEventListener('pointermove', handleMove);
      target.addEventListener('pointerup', handleUp);
      target.addEventListener('pointercancel', handleUp);
      target.addEventListener('lostpointercapture', handleUp);
      registerDrag(teardown);
    },
    [commit, containerRef, registerDrag, unregisterDrag],
  );

  const splitPane = useCallback(
    (activePaneId: string, direction: TerminalSplitDirection, newPaneId: string): boolean => {
      const current = layoutRef.current;
      const ids = paneIdsRef.current;
      const rects = layoutRects(current, ids);
      const activeRect = ownGetRect(rects, activePaneId);
      const split = activeRect ? splitPaneRect(activeRect, direction) : null;
      if (!split) {
        return false;
      }
      if (current.mode === 'equal') {
        const nextTree = splitLeaf(current.tree, activePaneId, newPaneId, direction, 0.5);
        if (!nextTree) {
          return false;
        }
        commit({ mode: 'equal', tree: nextTree, freeRects: {} });
        return true;
      }
      const nextTree =
        splitLeaf(current.tree, activePaneId, newPaneId, direction, 0.5) ?? current.tree;
      commit({
        mode: 'free',
        tree: nextTree,
        freeRects: {
          ...current.freeRects,
          [activePaneId]: split.existing,
          [newPaneId]: split.added,
        },
      });
      return true;
    },
    [commit],
  );

  const swapPaneRects = useCallback(
    (a: string, b: string) => {
      const current = layoutRef.current;
      const nextTree = swapTreeLeaves(current.tree, a, b);
      if (nextTree === current.tree) {
        return;
      }
      if (current.mode === 'equal') {
        commit({ mode: 'equal', tree: nextTree, freeRects: {} });
        return;
      }
      const freeRects = { ...current.freeRects };
      const rectA = ownGetRect(freeRects, a);
      const rectB = ownGetRect(freeRects, b);
      if (rectA && rectB) {
        ownSetRect(freeRects, a, rectB);
        ownSetRect(freeRects, b, rectA);
      }
      commit({ mode: 'free', tree: nextTree, freeRects });
    },
    [commit],
  );

  const setMode = useCallback(
    (mode: PaneLayoutMode) => {
      const current = layoutRef.current;
      if (current.mode === mode) {
        return;
      }
      if (mode === 'free') {
        commit({
          mode: 'free',
          tree: current.tree,
          freeRects: layoutRects(current, paneIdsRef.current),
        });
        return;
      }
      commit({ mode: 'equal', tree: current.tree, freeRects: {} });
    },
    [commit],
  );

  const resetAuto = useCallback(() => {
    const current = layoutRef.current;
    const ids = paneIdsRef.current;
    const baseTree = current.tree ?? defaultPaneLayout(ids).tree;
    commit({ mode: 'equal', tree: equalizeTree(baseTree), freeRects: {} });
  }, [commit]);

  return {
    layout,
    setMode,
    resetAuto,
    handleDividerPointerDown,
    handleFreeDragPointerDown,
    splitPane,
    swapPaneRects,
  };
}

/** 按拖拽边调整归一化 rect，最小像素夹取并收敛在 0..1 容器内。纯函数便于推理。 */
function applyFreeDrag(
  rect: PaneRect,
  edge: FreeDragEdge,
  dFx: number,
  dFy: number,
  minW: number,
  minH: number,
): PaneRect {
  let { x, y, w, h } = rect;
  if (edge === 'move') {
    x += dFx;
    y += dFy;
  } else {
    if (edge.includes('e')) {
      w += dFx;
    }
    if (edge.includes('w')) {
      x += dFx;
      w -= dFx;
    }
    if (edge.includes('s')) {
      h += dFy;
    }
    if (edge.includes('n')) {
      y += dFy;
      h -= dFy;
    }
    if (w < minW) {
      if (edge.includes('w')) {
        x -= minW - w;
      }
      w = minW;
    }
    if (h < minH) {
      if (edge.includes('n')) {
        y -= minH - h;
      }
      h = minH;
    }
  }
  w = Math.min(w, 1);
  h = Math.min(h, 1);
  x = Math.max(0, Math.min(x, 1 - w));
  y = Math.max(0, Math.min(y, 1 - h));
  return { x, y, w, h };
}
