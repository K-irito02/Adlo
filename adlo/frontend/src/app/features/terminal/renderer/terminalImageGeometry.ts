import type { TerminalImagePlacement } from '@shared/ipc/terminal-protocol';
import type { TerminalMetrics } from './terminalFont';

/**
 * 后端 terminal.resize 目前固定使用 8x16 像素单元格（pty_ws 默认值），
 * Kitty placement 的像素字段都以这套单元格为基准；渲染器据此缩放到实际字体单元格。
 */
const SERVER_CELL_WIDTH = 8;
const SERVER_CELL_HEIGHT = 16;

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
  const scaleX = metrics.cellWidth / SERVER_CELL_WIDTH;
  const scaleY = metrics.cellHeight / SERVER_CELL_HEIGHT;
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
