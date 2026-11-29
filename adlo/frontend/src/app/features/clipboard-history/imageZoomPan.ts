/** 剪贴板放大查看中图片缩放的上下限与步长（口径：100% = 适应窗口）。 */

/** 缩小、放大两端的比例（相对「适应窗口」尺寸，即 100%）。 */
export const IMAGE_ZOOM_MIN = 0.25;
export const IMAGE_ZOOM_MAX = 4;
/** 工具栏按钮步长（0.1 = 10%）。 */
export const IMAGE_ZOOM_STEP = 0.1;
/** 滚轮每档倍率（与中心媒体预览同为 ×1.1）。 */
export const IMAGE_ZOOM_WHEEL = 1.1;

/**
 * 钳制到 [25%,400%] 并对齐两位小数：滚轮连乘会攒出 `1.2100000000000002` 这类尾数，
 * 直接写进 `transform` 字符串与用例断言（工具栏读数走 `Math.round`，本就不受影响）。
 */
export function clampImageScale(value: number): number {
  return +Math.min(IMAGE_ZOOM_MAX, Math.max(IMAGE_ZOOM_MIN, value)).toFixed(2);
}
