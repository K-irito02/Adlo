/**
 * Unicode Box Drawing（U+2500..U+257F）中 `ARMS` 列出子集按整数设备像素几何绘制：
 * 同粗细 light/heavy 直线与半线、转角、T 型、十字，以及按 light 转角处理的圆角。
 * 双线、虚线、混合粗细与斜线等未列入 `ARMS` 的字符返回 null，由渲染器回退字体字形。
 *
 * 字体里的框线字符在每个单元格上下/左右有 bearing 与抗锯齿边缘，逐行拼出的
 * TUI 竖线（例如 OpenCode 输入框的 `┃`）会在单元格边界出现亮度/宽度起伏与锯齿；
 * 用与单元格边界对齐的实色矩形拼接，可得到连续、无抗锯齿的直线与转角。
 */
import type { BlockGlyphRect } from './terminalBlockGlyphs';

type LineWeight = 'light' | 'heavy';

interface BoxArms {
  up?: LineWeight;
  down?: LineWeight;
  left?: LineWeight;
  right?: LineWeight;
}

function isBoxDrawingText(text: string): boolean {
  if (text.length !== 1) {
    return false;
  }
  const code = text.charCodeAt(0);
  return code >= 0x2500 && code <= 0x257f;
}

/** 是否为存在几何矩形定义的 Box Drawing 单字符（与 `boxDrawingRects` 返回非 null 一致）。 */
export function isSupportedBoxDrawingText(text: string): boolean {
  return isBoxDrawingText(text) && ARMS[text.charCodeAt(0)] !== undefined;
}

const LIGHT = 'light' as const;
const HEAVY = 'heavy' as const;

const ARMS: Record<number, BoxArms> = {
  // ─━│┃
  0x2500: { left: LIGHT, right: LIGHT },
  0x2501: { left: HEAVY, right: HEAVY },
  0x2502: { up: LIGHT, down: LIGHT },
  0x2503: { up: HEAVY, down: HEAVY },
  // Light corners / tees / cross
  0x250c: { down: LIGHT, right: LIGHT },
  0x2510: { down: LIGHT, left: LIGHT },
  0x2514: { up: LIGHT, right: LIGHT },
  0x2518: { up: LIGHT, left: LIGHT },
  0x251c: { up: LIGHT, down: LIGHT, right: LIGHT },
  0x2524: { up: LIGHT, down: LIGHT, left: LIGHT },
  0x252c: { down: LIGHT, left: LIGHT, right: LIGHT },
  0x2534: { up: LIGHT, left: LIGHT, right: LIGHT },
  0x253c: { up: LIGHT, down: LIGHT, left: LIGHT, right: LIGHT },
  // Heavy corners / tees / cross
  0x250f: { down: HEAVY, right: HEAVY },
  0x2513: { down: HEAVY, left: HEAVY },
  0x2517: { up: HEAVY, right: HEAVY },
  0x251b: { up: HEAVY, left: HEAVY },
  0x2523: { up: HEAVY, down: HEAVY, right: HEAVY },
  0x252b: { up: HEAVY, down: HEAVY, left: HEAVY },
  0x2533: { down: HEAVY, left: HEAVY, right: HEAVY },
  0x253b: { up: HEAVY, left: HEAVY, right: HEAVY },
  0x254b: { up: HEAVY, down: HEAVY, left: HEAVY, right: HEAVY },
  // Rounded corners（当前矩形网格不支持圆弧，按同等轻线转角绘制，消除接缝）
  0x256d: { down: LIGHT, right: LIGHT },
  0x256e: { down: LIGHT, left: LIGHT },
  0x256f: { up: LIGHT, left: LIGHT },
  0x2570: { up: LIGHT, right: LIGHT },
  // Half lines（╴ left / ╵ up / ╶ right / ╷ down）
  0x2574: { left: LIGHT },
  0x2575: { up: LIGHT },
  0x2576: { right: LIGHT },
  0x2577: { down: LIGHT },
  0x2578: { left: HEAVY },
  0x2579: { up: HEAVY },
  0x257a: { right: HEAVY },
  0x257b: { down: HEAVY },
};

function lineThickness(weight: LineWeight, cellWidth: number): number {
  // Cascadia 框线实测：light ≈ 0.23 格宽，heavy ≈ 0.46 格宽；9px 网格 → 2px / 4px。
  const ratio = weight === 'heavy' ? 4 / 9 : 2 / 9;
  return Math.max(1, Math.round(cellWidth * ratio));
}

function pushRect(out: BlockGlyphRect[], x: number, y: number, w: number, h: number): void {
  if (w > 0 && h > 0) {
    out.push({ x, y, w, h, alpha: 1 });
  }
}

function buildRects(arms: BoxArms, x: number, y: number, w: number, h: number): BlockGlyphRect[] {
  const weights = [arms.up, arms.down, arms.left, arms.right].filter(
    (weight): weight is LineWeight => weight !== undefined,
  );
  // 混合粗细组合由调用方回退字体；此处处理同粗细组合的几何网格。
  const weight = weights[0];
  if (weight === undefined || weights.some((value) => value !== weight)) {
    return [];
  }
  const t = lineThickness(weight, w);
  const midX = x + Math.round(w / 2);
  const midY = y + Math.round(h / 2);
  const lineX = x + Math.round((w - t) / 2);
  const lineY = y + Math.round((h - t) / 2);
  const hasHorizontal = arms.left !== undefined || arms.right !== undefined;
  const hasVertical = arms.up !== undefined || arms.down !== undefined;
  const fullVertical = arms.up !== undefined && arms.down !== undefined;
  const fullHorizontal = arms.left !== undefined && arms.right !== undefined;
  const out: BlockGlyphRect[] = [];

  // 竖线：整条上下贯通时覆盖整格；单侧时接到中心（有横线时留出横带避免重叠）。
  if (fullVertical) {
    pushRect(out, lineX, y, t, h);
  } else if (arms.up !== undefined) {
    const end = hasHorizontal ? lineY : midY;
    pushRect(out, lineX, y, t, end - y);
  } else if (arms.down !== undefined) {
    const start = hasHorizontal ? lineY + t : midY;
    pushRect(out, lineX, start, t, y + h - start);
  }

  // 横线：单侧/双侧；与整高竖线相交时从竖线两侧起笔，转角处覆盖转角方块。
  if (fullHorizontal) {
    if (fullVertical) {
      pushRect(out, x, lineY, lineX - x, t);
      pushRect(out, lineX + t, lineY, x + w - (lineX + t), t);
    } else {
      pushRect(out, x, lineY, w, t);
    }
  } else if (arms.left !== undefined) {
    const end = hasVertical ? (fullVertical ? lineX : lineX + t) : midX;
    pushRect(out, x, lineY, end - x, t);
  } else if (arms.right !== undefined) {
    const start = hasVertical ? (fullVertical ? lineX + t : lineX) : midX;
    pushRect(out, start, lineY, x + w - start, t);
  }
  return out;
}

/** 返回单个 Box Drawing 字符在给定设备像素单元格内的填充矩形；非支持字符返回 null。 */
export function boxDrawingRects(
  text: string,
  x: number,
  y: number,
  w: number,
  h: number,
): BlockGlyphRect[] | null {
  if (!isBoxDrawingText(text)) {
    return null;
  }
  const arms = ARMS[text.charCodeAt(0)];
  if (!arms) {
    return null;
  }
  const rects = buildRects(arms, x, y, w, h);
  return rects.length > 0 ? rects : null;
}
