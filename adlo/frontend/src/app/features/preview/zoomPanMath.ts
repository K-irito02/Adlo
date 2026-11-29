/** 缩放/平移的纯数学：图片与视频缩放视区共用，不做任何 DOM 访问。
 *
 *  坐标口径：视区左上角为原点；`offset` 是画面在视区内的平移量（屏幕像素，不受缩放影响）；
 *  画面按 `translate(offset) scale(zoom)` + `transform-origin: center` 变换。
 */

export interface Point {
  x: number;
  y: number;
}

export interface Size {
  width: number;
  height: number;
}

export interface AnchorOffsetParams {
  /** 缩放前的平移量。 */
  offset: Point;
  /** 缩放前的比例（1 = 100%）。 */
  fromZoom: number;
  /** 缩放后的比例。 */
  toZoom: number;
  /** 锚点（相对视区左上角，通常是鼠标位置）。 */
  anchor: Point;
  /** 视区中心（相对视区左上角）。 */
  center: Point;
}

/**
 * 让锚点下的内容在缩放前后停在同一屏幕位置所需的新平移量。
 *
 * 屏幕坐标 = C + off + z·(p − C)（C 为视区中心、p 为画面内点）；令锚点 A 处的内容
 * 在 z₁→z₂ 前后不动，得 `off₂ = off₁·r + (1−r)(A − C)`，r = z₂/z₁。
 */
export function anchorOffset({
  offset,
  fromZoom,
  toZoom,
  anchor,
  center,
}: AnchorOffsetParams): Point {
  const ratio = toZoom / fromZoom;
  return {
    x: offset.x * ratio + (anchor.x - center.x) * (1 - ratio),
    y: offset.y * ratio + (anchor.y - center.y) * (1 - ratio),
  };
}

export interface ClampPanOffsetParams {
  /** 待钳制的平移量。 */
  offset: Point;
  /** 钳制时的缩放比例。 */
  zoom: number;
  /** 画面的**未缩放**尺寸（`getBoundingClientRect()` 结果 ÷ 当前 zoom）。 */
  content: Size;
  /** 视区尺寸。 */
  viewport: Size;
}

/**
 * 平移边界：放大后每边最多移动 `(content·zoom − viewport) / 2`，画面不会被拖出视区；
 * 画面仍小于视区的轴只能居中（该轴结果为 0）。
 */
export function clampPanOffset({ offset, zoom, content, viewport }: ClampPanOffsetParams): Point {
  const maxX = Math.max(0, (content.width * zoom - viewport.width) / 2);
  const maxY = Math.max(0, (content.height * zoom - viewport.height) / 2);
  return {
    // 没有可移动余量的轴显式给 0：`Math.max(-0, …)` 会返回 -0，而 `toEqual` 按
    // `Object.is` 区分 ±0（`translate()` 渲染不受影响）。
    x: maxX === 0 ? 0 : Math.min(maxX, Math.max(-maxX, offset.x)),
    y: maxY === 0 ? 0 : Math.min(maxY, Math.max(-maxY, offset.y)),
  };
}
