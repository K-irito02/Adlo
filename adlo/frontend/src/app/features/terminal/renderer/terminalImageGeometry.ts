import type { TerminalImagePlacement } from '@shared/ipc/terminal-protocol';
import type { TerminalMetrics } from './terminalFont';

/**
 * 后端 resize 接收前端上报的单元格度量并四舍五入（缺省 8×16），
 * Kitty placement 的像素字段以这套后端单元格为基准；渲染器据此缩放到实际字体单元格。
 */
const DEFAULT_SERVER_CELL_WIDTH = 8;
const DEFAULT_SERVER_CELL_HEIGHT = 16;

interface ImagePlacementRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export function computeImagePlacementRect(
  placement: TerminalImagePlacement,
  metrics: TerminalMetrics,
): ImagePlacementRect {
  const backendCellWidth = Math.max(1, Math.round(metrics.cellWidth || DEFAULT_SERVER_CELL_WIDTH));
  const backendCellHeight = Math.max(
    1,
    Math.round(metrics.cellHeight || DEFAULT_SERVER_CELL_HEIGHT),
  );
  const scaleX = metrics.cellWidth / backendCellWidth;
  const scaleY = metrics.cellHeight / backendCellHeight;
  return {
    x: placement.viewportCol * metrics.cellWidth + placement.cellOffsetX * scaleX,
    y: placement.viewportRow * metrics.cellHeight + placement.cellOffsetY * scaleY,
    width: placement.pixelWidth * scaleX,
    height: placement.pixelHeight * scaleY,
  };
}

export const IMAGE_LAYER_BELOW_BACKGROUND = 0;
export const IMAGE_LAYER_BELOW_TEXT = 1;
export const IMAGE_LAYER_ABOVE_TEXT = 2;

export function placementsForLayer(
  placements: readonly TerminalImagePlacement[],
  layer: number,
): TerminalImagePlacement[] {
  return placements.filter((placement) => placement.layer === layer).sort((a, b) => a.z - b.z);
}
