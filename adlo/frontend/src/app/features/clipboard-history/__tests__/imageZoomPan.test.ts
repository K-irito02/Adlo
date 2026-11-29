import { describe, expect, it } from 'vitest';
import { clampImageScale, IMAGE_ZOOM_MAX, IMAGE_ZOOM_MIN, IMAGE_ZOOM_WHEEL } from '../imageZoomPan';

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
});
