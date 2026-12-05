import { describe, expect, it } from 'vitest';
import { fallbackVariant } from './pluginLogo';

describe('fallbackVariant', () => {
  it('is stable for the same id', () => {
    expect(fallbackVariant('dev.example.a', 'browser')).toEqual(
      fallbackVariant('dev.example.a', 'browser'),
    );
    // 只比两次对 4 档字形只有 1/4 的捕捉率（随机实现有 25% 概率碰巧相等）。
    // 列表滚动 / 面板重挂载会反复调用，这里按渲染次数连取 50 次，稳定性才有牙。
    const first = fallbackVariant('dev.example.a', 'browser');
    for (let i = 0; i < 50; i += 1) {
      expect(fallbackVariant('dev.example.a', 'browser')).toEqual(first);
    }
  });

  it('never drifts across repeated derivations', () => {
    // 同日同域反复派生也必须一致（含色相），不随调用顺序漂移。
    const variants = Array.from({ length: 20 }, () => fallbackVariant('dev.example.a', 'browser'));
    expect(new Set(variants.map((v) => `${v.glyph}:${v.hue}`)).size).toBe(1);
  });

  it('gives most same-domain ids a distinct look', () => {
    const variants = Array.from({ length: 20 }, (_, i) =>
      fallbackVariant(`dev.example.plugin-${i}`, 'browser'),
    );
    const unique = new Set(variants.map((v) => `${v.glyph}:${v.hue}`));
    expect(unique.size).toBeGreaterThanOrEqual(18);
  });

  it('keeps glyph in the per-domain range', () => {
    for (let i = 0; i < 10; i += 1) {
      const { glyph } = fallbackVariant(`x${i}`, 'browser');
      expect(glyph).toBeGreaterThanOrEqual(0);
      expect(glyph).toBeLessThan(4);
    }
  });
});
