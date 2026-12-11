import { describe, expect, it } from 'vitest';
import {
  clampImageScale,
  fitImageScale,
  imageZoomBounds,
  IMAGE_ZOOM_MAX,
  IMAGE_ZOOM_MIN,
  IMAGE_ZOOM_WHEEL,
} from '../imageZoomPan';

describe('clampImageScale', () => {
  it('caps the scale at the upper and lower bound', () => {
    expect(clampImageScale(5)).toBe(IMAGE_ZOOM_MAX);
    expect(clampImageScale(0.1)).toBe(IMAGE_ZOOM_MIN);
    // 边界值本身不被改写
    expect(clampImageScale(IMAGE_ZOOM_MAX)).toBe(4);
    expect(clampImageScale(IMAGE_ZOOM_MIN)).toBe(0.25);
  });

  it('aligns the result to two decimals so wheel products and rounding stay clean', () => {
    // 滚轮连乘：1.1 × 1.1 = 1.2100000000000002（不对齐两位小数即原样透出尾数）
    expect(clampImageScale(IMAGE_ZOOM_WHEEL * IMAGE_ZOOM_WHEEL)).toBe(1.21);
    // 就地输入/连乘攒出的长尾同样收口到两位
    expect(clampImageScale(2.999999)).toBe(3);
  });

  it('honours a wider lower bound so 适应窗口 stays reachable for very large images', () => {
    expect(clampImageScale(0.1, 0.18, IMAGE_ZOOM_MAX)).toBe(0.18);
    expect(clampImageScale(0.05, 0.18, IMAGE_ZOOM_MAX)).toBe(0.18);
  });
});

describe('fitImageScale', () => {
  it('shrinks a large image to the viewport', () => {
    expect(fitImageScale({ width: 2000, height: 1000 }, { width: 800, height: 500 })).toBe(0.4);
  });

  it('never enlarges a small image (100% = actual pixels is the ceiling)', () => {
    expect(fitImageScale({ width: 200, height: 100 }, { width: 800, height: 500 })).toBe(1);
  });

  it('returns null while the image or the viewport is not measured yet', () => {
    expect(fitImageScale({ width: 0, height: 0 }, { width: 800, height: 500 })).toBeNull();
    expect(fitImageScale({ width: 2000, height: 1000 }, { width: 0, height: 500 })).toBeNull();
  });
});

describe('imageZoomBounds', () => {
  it('widens the lower bound below 25% only when fit itself is smaller', () => {
    expect(imageZoomBounds(0.4)).toEqual({ min: 0.25, max: 4 });
    expect(imageZoomBounds(0.18)).toEqual({ min: 0.18, max: 4 });
    // 尚未测量：维持常规下限，避免出现 0%
    expect(imageZoomBounds(null)).toEqual({ min: 0.25, max: 4 });
  });
});
