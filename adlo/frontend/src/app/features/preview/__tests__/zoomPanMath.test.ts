import { describe, expect, it } from 'vitest';
import { anchorOffset, clampPanOffset } from '../zoomPanMath';

const CENTER = { x: 400, y: 250 };

describe('anchorOffset', () => {
  it('keeps the offset untouched when the anchor is the viewport center', () => {
    expect(
      anchorOffset({
        offset: { x: 0, y: 0 },
        fromZoom: 1,
        toZoom: 2,
        anchor: CENTER,
        center: CENTER,
      }),
    ).toEqual({ x: 0, y: 0 });
  });

  it('scales the existing pan by the zoom ratio under a center anchor', () => {
    // 中心锚点：off₂ = off₁ · r，已有平移量按比例保留。
    expect(
      anchorOffset({
        offset: { x: 10, y: -20 },
        fromZoom: 1,
        toZoom: 2,
        anchor: CENTER,
        center: CENTER,
      }),
    ).toEqual({ x: 20, y: -40 });
  });

  it('moves the content so the pointer lands on the same pixel after zooming', () => {
    // 锚点 = (600,250)（中心右侧 200px），1 → 2 倍：
    // 屏幕坐标 = C + off + z·(p − C)，要让锚点处内容不动即 off = (1 − r)(A − C) = −200。
    expect(
      anchorOffset({
        offset: { x: 0, y: 0 },
        fromZoom: 1,
        toZoom: 2,
        anchor: { x: 600, y: 250 },
        center: CENTER,
      }),
    ).toEqual({ x: -200, y: 0 });
  });

  it('is reversible: zooming back restores the previous offset', () => {
    const zoomed = anchorOffset({
      offset: { x: 30, y: 12 },
      fromZoom: 1,
      toZoom: 2.5,
      anchor: { x: 550, y: 180 },
      center: CENTER,
    });
    const restored = anchorOffset({
      offset: zoomed,
      fromZoom: 2.5,
      toZoom: 1,
      anchor: { x: 550, y: 180 },
      center: CENTER,
    });
    expect(restored.x).toBeCloseTo(30, 6);
    expect(restored.y).toBeCloseTo(12, 6);
  });
});

describe('clampPanOffset', () => {
  const viewport = { width: 800, height: 500 };

  it('limits each axis to (content·zoom − viewport) / 2', () => {
    const clamped = clampPanOffset({
      offset: { x: 5000, y: -5000 },
      zoom: 2,
      content: { width: 2000, height: 1000 },
      viewport,
    });
    expect(clamped).toEqual({ x: 1600, y: -750 });
  });

  it('centers the axis whose content is still smaller than the viewport', () => {
    // 竖图放大后横向仍窄于视区：横向只允许居中，纵向可正常移动。
    const clamped = clampPanOffset({
      offset: { x: 300, y: 4000 },
      zoom: 2,
      content: { width: 100, height: 3000 },
      viewport,
    });
    expect(clamped).toEqual({ x: 0, y: 2750 });
  });

  it('forbids panning at 100% when the content fits the viewport', () => {
    expect(
      clampPanOffset({
        offset: { x: 120, y: -80 },
        zoom: 1,
        content: { width: 640, height: 480 },
        viewport,
      }),
    ).toEqual({ x: 0, y: 0 });
  });
});
