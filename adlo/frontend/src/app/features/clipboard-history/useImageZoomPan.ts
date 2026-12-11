import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties, PointerEvent as ReactPointerEvent } from 'react';
import { anchorOffset, clampPanOffset, type Point, type Size } from '@features/preview/zoomPanMath';
import { clampImageScale, fitImageScale, imageZoomBounds, IMAGE_ZOOM_WHEEL } from './imageZoomPan';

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
  /**
   * 受控缩放（1 = 100% 图片实际像素）；`null` = 跟随「适应窗口」。
   * 打开与切换条目时由调用方给默认比例（当前 1 = 原本尺寸）；窗口尺寸变化后，
   * 只有跟随 fit（`null`）的视图才会重新贴合视区。
   */
  scale: number | null;
  /** 缩放请求（`null` = 回到适应窗口）。 */
  onScaleChange: (next: number | null) => void;
  /** 平移/缩放复位键（条目切换时偏移归零并重新测量）。 */
  resetKey: string;
}

export interface ImageZoomPan {
  /** 视区 ref 回调（挂载时接管滚轮与尺寸观察，卸载时摘除）。 */
  viewportRef: (element: HTMLDivElement | null) => void;
  /** 图片盒子的**布局尺寸**（实际像素 × 缩放）：按目标尺寸排版，浏览器才会按该尺寸重采样。 */
  imageStyle: CSSProperties | undefined;
  /** 内层 stage 的变换：只负责平移（缩放已落到布局尺寸上，不再用 `transform: scale` 拉伸位图）。 */
  stageStyle: CSSProperties;
  /** 当前有效缩放（1 = 100% 实际像素）。 */
  scale: number;
  /** 「适应窗口」比例（不超过 1）；图片或视区未就绪时为 `null`。 */
  fitScale: number | null;
  /** 当前可用的缩放上下限（超大图的 fit 可能低于 25%）。 */
  bounds: { min: number; max: number };
  /** 画面已超出视区（可拖拽平移）。 */
  canPan: boolean;
  dragging: boolean;
  /** 缩放到指定比例：按 `anchor`（缺省视区中心）保持锚点下的内容不动。 */
  zoomTo: (next: number, anchor?: Point) => void;
  /** 回到适应窗口（缩放跟随 fit，偏差归零）。 */
  fitToWindow: () => void;
  /** 回到 100% 实际像素。 */
  actualSize: () => void;
  /** `<img onLoad>`：图片解码完成后再测一次原生尺寸。 */
  onImageLoad: () => void;
  onPointerDown: (event: ReactPointerEvent<HTMLDivElement>) => void;
  onPointerMove: (event: ReactPointerEvent<HTMLDivElement>) => void;
  onPointerUp: (event: ReactPointerEvent<HTMLDivElement>) => void;
  onPointerCancel: (event: ReactPointerEvent<HTMLDivElement>) => void;
  onDoubleClick: () => void;
}

/** 视区内容盒尺寸（扣除 CSS padding；`getComputedStyle` 不支持的中间态按 0 处理）。 */
function readViewportBox(element: HTMLElement): { size: Size; padding: Point } {
  const style = getComputedStyle(element);
  const px = (value: string) => {
    const parsed = Number.parseFloat(value);
    return Number.isFinite(parsed) ? parsed : 0;
  };
  const left = px(style.paddingLeft);
  const top = px(style.paddingTop);
  const right = px(style.paddingRight);
  const bottom = px(style.paddingBottom);
  return {
    size: {
      width: Math.max(0, element.clientWidth - left - right),
      height: Math.max(0, element.clientHeight - top - bottom),
    },
    padding: { x: left, y: top },
  };
}

/**
 * 剪贴板图片面的缩放/平移手势（口径：100% = 图片实际像素）。
 *
 * - **按目标尺寸排版，而不是 `transform: scale` 拉伸**：图层若在 fit 尺寸栅格化后
 *   再被 transform 放大，浏览器只会拉伸那张低分辨率位图（实测锐度掉约 1/3）；
 *   布局尺寸随缩放变化时，浏览器按目标尺寸重新重采样，1:1 时与截图逐像素一致。
 * - 缩放值由调用方的 `scale` 状态持有（工具栏读数即真值）；默认 1（原本尺寸），
 *   `null` = 跟随 fit，窗口尺寸变化时重新贴合视区。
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
  const [natural, setNatural] = useState<Size>({ width: 0, height: 0 });
  const [viewport, setViewport] = useState<Size>({ width: 0, height: 0 });
  const [fitScale, setFitScale] = useState<number | null>(null);
  const dragRef = useRef<DragState | null>(null);

  /** 当前有效缩放：未手动缩放时跟随 fit；fit 未知时回退 1（图片按 CSS 自适应尺寸显示）。 */
  const effectiveScale = scale ?? fitScale ?? 1;
  const bounds = useMemo(() => imageZoomBounds(fitScale), [fitScale]);

  // 手势回调读最新值：state 更新是异步的，闭包会拿到过期的 scale/offset/尺寸。
  const scaleRef = useRef(effectiveScale);
  scaleRef.current = effectiveScale;
  const offsetRef = useRef(offset);
  offsetRef.current = offset;
  const naturalRef = useRef(natural);
  naturalRef.current = natural;
  const viewportSizeRef = useRef(viewport);
  viewportSizeRef.current = viewport;
  const fitRef = useRef(fitScale);
  fitRef.current = fitScale;
  const onScaleChangeRef = useRef(onScaleChange);
  onScaleChangeRef.current = onScaleChange;

  /** 重新测量视区与图片原生尺寸（图片加载完成 / 视区尺寸变化 / 切换条目）。 */
  const measure = useCallback(() => {
    const element = viewportRef.current;
    if (!element) {
      return;
    }
    const { size } = readViewportBox(element);
    if (size.width > 0 && size.height > 0) {
      setViewport(size);
    }
    const image = element.querySelector('img');
    const naturalSize = {
      width: image?.naturalWidth ?? 0,
      height: image?.naturalHeight ?? 0,
    };
    const fit = fitImageScale(naturalSize, size);
    if (fit === null) {
      return;
    }
    setNatural(naturalSize);
    setFitScale(fit);
  }, []);

  const applyOffset = useCallback((next: Point) => {
    offsetRef.current = next;
    setOffset(next);
  }, []);

  const clampOffset = useCallback((next: Point, zoom: number): Point => {
    const content = naturalRef.current;
    const view = viewportSizeRef.current;
    if (content.width <= 0 || content.height <= 0 || view.width <= 0 || view.height <= 0) {
      return { x: 0, y: 0 };
    }
    return clampPanOffset({ offset: next, zoom, content, viewport: view });
  }, []);

  const zoomTo = useCallback(
    (next: number, anchor?: Point) => {
      // 尚未测量到 fit（图片还没解码）：此时 `scale` 回退 1，直接缩放会把 100% 当基准。
      if (fitRef.current === null) {
        return;
      }
      const fromScale = scaleRef.current;
      const { min, max } = imageZoomBounds(fitRef.current);
      const toScale = clampImageScale(next, min, max);
      if (toScale === fromScale) {
        return;
      }
      const view = viewportSizeRef.current;
      if (view.width <= 0 || view.height <= 0) {
        onScaleChangeRef.current(toScale);
        return;
      }
      const center = { x: view.width / 2, y: view.height / 2 };
      applyOffset(
        clampOffset(
          anchorOffset({
            offset: offsetRef.current,
            fromZoom: fromScale,
            toZoom: toScale,
            anchor: anchor ?? center,
            center,
          }),
          toScale,
        ),
      );
      onScaleChangeRef.current(toScale);
    },
    [applyOffset, clampOffset],
  );

  const fitToWindow = useCallback(() => {
    dragRef.current = null;
    setDragging(false);
    applyOffset({ x: 0, y: 0 });
    // `null` = 继续跟随 fit：窗口尺寸再变化时依旧贴合，而不是钉死在某个百分比。
    onScaleChangeRef.current(null);
    measure();
  }, [applyOffset, measure]);

  const actualSize = useCallback(() => {
    zoomTo(1);
  }, [zoomTo]);

  // 滚轮缩放：监听器只装一次，内部经 ref 取最新的缩放函数。
  const zoomToRef = useRef(zoomTo);
  zoomToRef.current = zoomTo;

  /** 原生非 passive wheel：React 19 的 wheel 是 passive，`preventDefault()` 会失效
   *  （浏览器模式下会连带滚动整页）。用 ref 回调挂载/摘除 —— 图片面是条件渲染，
   *  一次性 effect 在「文本条目 → 图片条目」切换时会漏挂。 */
  const onWheel = useCallback((event: WheelEvent) => {
    const viewportElement = viewportRef.current;
    if (!viewportElement || event.deltaY === 0) {
      return;
    }
    event.preventDefault();
    const rect = viewportElement.getBoundingClientRect();
    const { padding } = readViewportBox(viewportElement);
    zoomToRef.current(
      scaleRef.current * (event.deltaY < 0 ? IMAGE_ZOOM_WHEEL : 1 / IMAGE_ZOOM_WHEEL),
      { x: event.clientX - rect.left - padding.x, y: event.clientY - rect.top - padding.y },
    );
  }, []);

  const observerRef = useRef<ResizeObserver | null>(null);
  const setViewportElement = useCallback(
    (element: HTMLDivElement | null) => {
      const previous = viewportRef.current;
      if (previous) {
        previous.removeEventListener('wheel', onWheel);
      }
      observerRef.current?.disconnect();
      observerRef.current = null;
      viewportRef.current = element;
      if (!element) {
        return;
      }
      element.addEventListener('wheel', onWheel, { passive: false });
      if (typeof ResizeObserver !== 'undefined') {
        const observer = new ResizeObserver(() => measure());
        observer.observe(element);
        observerRef.current = observer;
      }
      measure();
    },
    [measure, onWheel],
  );

  useEffect(
    () => () => {
      observerRef.current?.disconnect();
      observerRef.current = null;
    },
    [],
  );

  // 条目切换：上一张图的平移/缩放/测量结果对新图没有意义。
  useEffect(() => {
    dragRef.current = null;
    setDragging(false);
    setOffset({ x: 0, y: 0 });
    setFitScale(null);
    setNatural({ width: 0, height: 0 });
    measure();
  }, [resetKey, measure]);

  /** 画面是否已超出视区（决定能否拖拽、是否显示抓手）。 */
  const canPan =
    natural.width > 0 &&
    viewport.width > 0 &&
    (natural.width * effectiveScale > viewport.width + 0.5 ||
      natural.height * effectiveScale > viewport.height + 0.5);
  const canPanRef = useRef(canPan);
  canPanRef.current = canPan;

  const onPointerDown = useCallback((event: ReactPointerEvent<HTMLDivElement>) => {
    if (!canPanRef.current || event.button !== 0) {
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
      applyOffset(clampOffset({ x: drag.originX + dx, y: drag.originY + dy }, scaleRef.current));
    },
    [applyOffset, clampOffset],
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
    () => ({ transform: `translate(${offset.x}px, ${offset.y}px)` }),
    [offset.x, offset.y],
  );

  const imageStyle = useMemo<CSSProperties | undefined>(() => {
    if (natural.width <= 0 || natural.height <= 0) {
      return undefined;
    }
    return {
      width: `${natural.width * effectiveScale}px`,
      height: `${natural.height * effectiveScale}px`,
      maxWidth: 'none',
      maxHeight: 'none',
    };
  }, [natural.width, natural.height, effectiveScale]);

  return {
    viewportRef: setViewportElement,
    imageStyle,
    stageStyle,
    scale: effectiveScale,
    fitScale,
    bounds,
    canPan,
    dragging,
    zoomTo,
    fitToWindow,
    actualSize,
    onImageLoad: measure,
    onPointerDown,
    onPointerMove,
    onPointerUp: endDrag,
    onPointerCancel: endDrag,
    onDoubleClick: fitToWindow,
  };
}
