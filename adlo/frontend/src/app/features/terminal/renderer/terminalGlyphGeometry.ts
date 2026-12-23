import { blockElementRects, isBlockElementText, type BlockGlyphRect } from './terminalBlockGlyphs';
import { boxDrawingRects, isSupportedBoxDrawingText } from './terminalBoxDrawingGlyphs';

/** 由整数像素几何矩形绘制的字符（Block Elements 与受支持的 Box Drawing `ARMS` 子集）。 */
export function isGeometricGlyphText(text: string): boolean {
  return isBlockElementText(text) || isSupportedBoxDrawingText(text);
}

/** 按单元格几何生成填充矩形；走字体字形的字符返回 null。 */
export function geometricGlyphRects(
  text: string,
  x: number,
  y: number,
  w: number,
  h: number,
): BlockGlyphRect[] | null {
  if (isSupportedBoxDrawingText(text)) {
    return boxDrawingRects(text, x, y, w, h);
  }
  if (isBlockElementText(text)) {
    return blockElementRects(text, x, y, w, h);
  }
  return null;
}
