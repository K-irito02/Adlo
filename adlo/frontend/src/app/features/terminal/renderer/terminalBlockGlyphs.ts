/**
 * Unicode Block Elements（U+2580..U+259F）按单元格几何绘制：
 * 字体里的块字符轮廓带有左右/上下 bearing，按字体字形绘制会在相邻单元格间留下
 * 亚像素抗锯齿缝（尤其在 9px 网格上）；用整数设备像素矩形填满对应格/半格，
 * 对齐 Windows Terminal / Ghostty 的块元素清晰度。
 */

export interface BlockGlyphRect {
  /** 设备像素坐标（整数，含左上角） */
  x: number;
  y: number;
  w: number;
  h: number;
  /** 填充不透明度（U+2591..U+2593 阴影用） */
  alpha: number;
}

export function isBlockElementText(text: string): boolean {
  if (text.length !== 1) {
    return false;
  }
  const code = text.charCodeAt(0);
  return code >= 0x2580 && code <= 0x259f;
}

// Quadrants U+2596..U+259F: bit0 upper-left, bit1 upper-right, bit2 lower-left, bit3 lower-right.
const QUADRANT_MASKS: Record<number, number> = {
  0x2596: 4,
  0x2597: 8,
  0x2598: 1,
  0x2599: 1 | 4 | 8,
  0x259a: 1 | 8,
  0x259b: 1 | 2 | 4,
  0x259c: 1 | 2 | 8,
  0x259d: 2,
  0x259e: 2 | 4,
  0x259f: 2 | 4 | 8,
};

function rect(x: number, y: number, w: number, h: number, alpha = 1): BlockGlyphRect | null {
  if (w <= 0 || h <= 0) {
    return null;
  }
  return { x, y, w, h, alpha };
}

/** 返回单个块字符在给定设备像素单元格内的填充矩形；非块字符返回 null。 */
export function blockElementRects(
  text: string,
  x: number,
  y: number,
  w: number,
  h: number,
): BlockGlyphRect[] | null {
  if (!isBlockElementText(text)) {
    return null;
  }
  const code = text.charCodeAt(0);
  const leftW = Math.round(w / 2);
  const rightW = w - leftW;
  const topH = Math.round(h / 2);
  const bottomH = h - topH;
  const push = (out: BlockGlyphRect[], value: BlockGlyphRect | null): void => {
    if (value) {
      out.push(value);
    }
  };

  const out: BlockGlyphRect[] = [];
  switch (code) {
    case 0x2580: // ▀ upper half
      push(out, rect(x, y, w, topH));
      break;
    case 0x2581:
    case 0x2582:
    case 0x2583:
    case 0x2584:
    case 0x2585:
    case 0x2586:
    case 0x2587: {
      // ▁..▇ lower 1/8..7/8
      const eighths = code - 0x2580;
      const blockH = Math.max(1, Math.round((h * eighths) / 8));
      push(out, rect(x, y + h - blockH, w, blockH));
      break;
    }
    case 0x2588: // █ full block
      push(out, rect(x, y, w, h));
      break;
    case 0x2589:
    case 0x258a:
    case 0x258b:
    case 0x258c:
    case 0x258d:
    case 0x258e:
    case 0x258f: {
      // ▉..▏ left 7/8..1/8
      const eighths = 8 - (code - 0x2588);
      const blockW = Math.max(1, Math.round((w * eighths) / 8));
      push(out, rect(x, y, blockW, h));
      break;
    }
    case 0x2590: // ▐ right half
      push(out, rect(x + leftW, y, rightW, h));
      break;
    case 0x2591: // ░ light shade
      push(out, rect(x, y, w, h, 0.25));
      break;
    case 0x2592: // ▒ medium shade
      push(out, rect(x, y, w, h, 0.5));
      break;
    case 0x2593: // ▓ dark shade
      push(out, rect(x, y, w, h, 0.75));
      break;
    case 0x2594: {
      // ▔ upper 1/8
      const blockH = Math.max(1, Math.round(h / 8));
      push(out, rect(x, y, w, blockH));
      break;
    }
    case 0x2595: {
      // ▕ right 1/8
      const blockW = Math.max(1, Math.round(w / 8));
      push(out, rect(x + w - blockW, y, blockW, h));
      break;
    }
    default: {
      const mask = QUADRANT_MASKS[code];
      if ((mask & 1) !== 0) {
        push(out, rect(x, y, leftW, topH));
      }
      if ((mask & 2) !== 0) {
        push(out, rect(x + leftW, y, rightW, topH));
      }
      if ((mask & 4) !== 0) {
        push(out, rect(x, y + topH, leftW, bottomH));
      }
      if ((mask & 8) !== 0) {
        push(out, rect(x + leftW, y + topH, rightW, bottomH));
      }
      break;
    }
  }
  return out.length > 0 ? out : null;
}
