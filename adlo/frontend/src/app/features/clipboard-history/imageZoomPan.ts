/** 剪贴板放大查看中图片缩放的上下限与步长（口径：100% = 图片实际像素）。 */

/** 缩小、放大两端的默认比例（相对图片原生像素，即 100%）；超大图的下限由 `imageZoomBounds` 放宽到 fit。 */
export const IMAGE_ZOOM_MIN = 0.25;
export const IMAGE_ZOOM_MAX = 4;
/** 工具栏按钮步长（0.1 = 10%）。 */
export const IMAGE_ZOOM_STEP = 0.1;
/** 滚轮每档倍率（与中心媒体预览同为 ×1.1）。 */
export const IMAGE_ZOOM_WHEEL = 1.1;

/**
 * 钳制到 `[min, max]` 并对齐两位小数：滚轮连乘会攒出 `1.2100000000000002` 这类尾数，
 * 直接写进布局尺寸与用例断言（工具栏读数走 `Math.round`，本就不受影响）。
 */
export function clampImageScale(value: number, min = IMAGE_ZOOM_MIN, max = IMAGE_ZOOM_MAX): number {
  return +Math.min(max, Math.max(min, value)).toFixed(2);
}

/**
 * 「适应窗口」比例（1 = 100% 实际像素）：取视区与图片两轴比值的较小者，返回值不超过 1。
 * 这样小图按原生像素显示、不被拉伸；大图按比例缩小看全貌。
 * 任一尺寸未知（图片未加载 / 视区未测量）返回 `null`，调用方按「尚未就绪」处理。
 */
export function fitImageScale(
  natural: { width: number; height: number },
  viewport: {
    width: number;
    height: number;
  },
): number | null {
  if (natural.width <= 0 || natural.height <= 0) {
    return null;
  }
  if (viewport.width <= 0 || viewport.height <= 0) {
    return null;
  }
  return Math.min(1, viewport.width / natural.width, viewport.height / natural.height);
}

/**
 * 缩放下限：常规 25%，但超大图的「适应窗口」比例可能低于 25%（如 3840×2160 在
 * 小视区里约 18%），此时下限放宽到 fit，让「适应窗口」比例落在可用区间内。
 */
export function imageZoomBounds(fit: number | null): { min: number; max: number } {
  return { min: Math.min(IMAGE_ZOOM_MIN, fit ?? IMAGE_ZOOM_MIN), max: IMAGE_ZOOM_MAX };
}
