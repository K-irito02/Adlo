import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties, PointerEvent as ReactPointerEvent } from 'react';
import { anchorOffset, clampPanOffset, type Point, type Size } from '@features/preview/zoomPanMath';
import { clampImageScale, IMAGE_ZOOM_WHEEL } from './imageZoomPan';

/** 拖拽判定阈值：小于它不算平移（手抖不该让图片跟着跳一下）。 */
const DRAG_THRESHOLD_PX = 4;

interface DragState {
  pointerId: number;
  startX: number;
  startY: number;
  originX: number;
  originY: number;
  active: boolean;
}

interface UseImageZoomPanOptions {
  /** 当前缩放比例（受控：100% = 适应窗口）。 */
  scale: number;
  /** 缩放请求。滚轮 / 按钮 / 百分比读数都经 `zoomTo`，锚定与边界钳制在内部完成。 */
  onScaleChange: (next: number) => void;
  /** 平移复位键（条目切换时偏移归零）。 */
  resetKey: string;
}

export interface ImageZoomPan {
  /** 视区 ref 回调（挂载时接管滚轮，卸载时摘除）。 */
  viewportRef: (element: HTMLDivElement | null) => void;
  /** 内层 stage 的变换（`translate` 为屏幕像素，`scale` 为缩放比例）。 */
  stageStyle: CSSProperties;
  /** 已放大（`scale > 1`）；画面未溢出视区的轴仍居中、拖拽无位移，光标为抓手。 */
  canPan: boolean;
  dragging: boolean;
  /** 缩放到指定比例：按 `anchor`（缺省视区中心）保持锚点下的内容不动。 */
  zoomTo: (next: number, anchor?: Point) => void;
  /** 复位到 100%（适应窗口）并清掉平移。 */
  resetZoom: () => void;
  onPointerDown: (event: ReactPointerEvent<HTMLDivElement>) => void;
  onPointerMove: (event: ReactPointerEvent<HTMLDivElement>) => void;
  onPointerUp: (event: ReactPointerEvent<HTMLDivElement>) => void;
  onPointerCancel: (event: ReactPointerEvent<HTMLDivElement>) => void;
  onDoubleClick: () => void;
}

/**
 * 剪贴板图片面的缩放/平移手势：固定视区 + 内层 stage 变换（与中心媒体预览同源）。
 *
 * - 缩放值由调用方的 `scale` 状态持有（工具栏读数即真值），本 hook 只负责
 *   「怎么从 A 变到 B」：指针锚定 + 边界钳制 + 平移量复位。
 * - 普通滚轮直接缩放（弹窗内图片没有其它可滚动内容）；原生非 passive 监听 ——
 *   React 19 的 wheel 是 passive，`preventDefault()` 会失效、浏览器模式下会连带滚动整页。
 * - 画面小于视区的轴恒居中（`clampPanOffset` 给出 0），拖拽不会把图拖出视区。
 */
export function useImageZoomPan({
  scale,
  onScaleChange,
  resetKey,
}: UseImageZoomPanOptions): ImageZoomPan {
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const [offset, setOffset] = useState<Point>({ x: 0, y: 0 });
  const [dragging, setDragging] = useState(false);
  const dragRef = useRef<DragState | null>(null);
  // 手势回调读最新值：state 更新是异步的，闭包会拿到过期的 scale/offset。
  const scaleRef = useRef(scale);
  scaleRef.current = scale;
  const offsetRef = useRef(offset);
  offsetRef.current = offset;
  const onScaleChangeRef = useRef(onScaleChange);
  onScaleChangeRef.current = onScaleChange;

  const readViewport = useCallback((): Size => {
    const viewport = viewportRef.current;
    return viewport
      ? { width: viewport.clientWidth, height: viewport.clientHeight }
      : { width: 0, height: 0 };
  }, []);

  /** 画面盒子的**未缩放**尺寸：`<img>` 被 CSS 贴合到视区，渲染盒 ÷ 当前缩放即基准盒。 */
  const readContent = useCallback(
    (layoutScale: number): Size => {
      const image = viewportRef.current?.querySelector('img');
      const rect = image?.getBoundingClientRect();
      if (!rect || rect.width <= 0 || rect.height <= 0 || layoutScale <= 0) {
        return readViewport();
      }
      return { width: rect.width / layoutScale, height: rect.height / layoutScale };
    },
    [readViewport],
  );

  const applyOffset = useCallback((next: Point) => {
    offsetRef.current = next;
    setOffset(next);
  }, []);

  const zoomTo = useCallback(
    (next: number, anchor?: Point) => {
      const fromScale = scaleRef.current;
      const toScale = clampImageScale(next);
      if (toScale === fromScale) {
        return;
      }
      const viewport = readViewport();
      const center = { x: viewport.width / 2, y: viewport.height / 2 };
      applyOffset(
        clampPanOffset({
          offset: anchorOffset({
            offset: offsetRef.current,
            fromZoom: fromScale,
            toZoom: toScale,
            anchor: anchor ?? center,
            center,
          }),
          zoom: toScale,
          content: readContent(fromScale),
          viewport,
        }),
      );
      onScaleChangeRef.current(toScale);
    },
    [applyOffset, readContent, readViewport],
  );

  const resetZoom = useCallback(() => {
    applyOffset({ x: 0, y: 0 });
    if (scaleRef.current !== 1) {
      onScaleChangeRef.current(1);
    }
  }, [applyOffset]);

  // 滚轮缩放：监听器只装一次，内部经 ref 取最新的缩放函数。
  const zoomToRef = useRef(zoomTo);
  zoomToRef.current = zoomTo;

  /** 原生非 passive wheel：React 19 的 wheel 是 passive，`preventDefault()` 会失效
   *  （浏览器模式下会连带滚动整页）。用 ref 回调挂载/摘除 —— 图片面是条件渲染，
   *  一次性 effect 在「文本条目 → 图片条目」切换时会漏挂。 */
  const onWheel = useCallback((event: WheelEvent) => {
    const viewport = viewportRef.current;
    if (!viewport || event.deltaY === 0) {
      return;
    }
    event.preventDefault();
    const rect = viewport.getBoundingClientRect();
    zoomToRef.current(
      scaleRef.current * (event.deltaY < 0 ? IMAGE_ZOOM_WHEEL : 1 / IMAGE_ZOOM_WHEEL),
      { x: event.clientX - rect.left, y: event.clientY - rect.top },
    );
  }, []);

  const setViewport = useCallback(
    (element: HTMLDivElement | null) => {
      const previous = viewportRef.current;
      if (previous) {
        previous.removeEventListener('wheel', onWheel);
      }
      viewportRef.current = element;
      element?.addEventListener('wheel', onWheel, { passive: false });
    },
    [onWheel],
  );

  // 条目切换：上一张图的平移量对新图没有意义。
  useEffect(() => {
    dragRef.current = null;
    setDragging(false);
    applyOffset({ x: 0, y: 0 });
  }, [resetKey, applyOffset]);

  const onPointerDown = useCallback((event: ReactPointerEvent<HTMLDivElement>) => {
    if (scaleRef.current <= 1 || event.button !== 0) {
      return;
    }
    dragRef.current = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      originX: offsetRef.current.x,
      originY: offsetRef.current.y,
      active: false,
    };
  }, []);

  const onPointerMove = useCallback(
    (event: ReactPointerEvent<HTMLDivElement>) => {
      const drag = dragRef.current;
      if (!drag || drag.pointerId !== event.pointerId) {
        return;
      }
      const dx = event.clientX - drag.startX;
      const dy = event.clientY - drag.startY;
      if (!drag.active) {
        if (Math.hypot(dx, dy) < DRAG_THRESHOLD_PX) {
          return;
        }
        drag.active = true;
        setDragging(true);
        event.currentTarget.setPointerCapture(event.pointerId);
      }
      applyOffset(
        clampPanOffset({
          offset: { x: drag.originX + dx, y: drag.originY + dy },
          zoom: scaleRef.current,
          content: readContent(scaleRef.current),
          viewport: readViewport(),
        }),
      );
    },
    [applyOffset, readContent, readViewport],
  );

  const endDrag = useCallback((event: ReactPointerEvent<HTMLDivElement>) => {
    const drag = dragRef.current;
    if (!drag || drag.pointerId !== event.pointerId) {
      return;
    }
    dragRef.current = null;
    setDragging(false);
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  }, []);

  const stageStyle = useMemo<CSSProperties>(
    () => ({ transform: `translate(${offset.x}px, ${offset.y}px) scale(${scale})` }),
    [offset.x, offset.y, scale],
  );

  return {
    viewportRef: setViewport,
    stageStyle,
    canPan: scale > 1,
    dragging,
    zoomTo,
    resetZoom,
    onPointerDown,
    onPointerMove,
    onPointerUp: endDrag,
    onPointerCancel: endDrag,
    onDoubleClick: resetZoom,
  };
}
