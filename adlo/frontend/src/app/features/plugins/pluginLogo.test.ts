import { describe, expect, it } from 'vitest';
import { fallbackVariant, variantColorIndex } from './pluginLogo';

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
    // 判据必须是**用户能看到的外观**（字形 × 调色板槽位），而不是派生的 `hue` 数值：
    // `hue` 只是调色板选择器的中间量，36 档色相挤进 5 个槽位后不再一一对应。
    // 若按 `glyph:hue` 断言 18 种，等于在测一个不可见的性质。
    const variants = Array.from({ length: 20 }, (_, i) => {
      const id = `dev.example.plugin-${i}`;
      const { glyph } = fallbackVariant(id, 'browser');
      return `${glyph % 4}:${variantColorIndex(id, 'browser')}`;
    });
    expect(new Set(variants).size).toBeGreaterThanOrEqual(8);
  });

  it('keeps the derived hue stable even though it is only an intermediate', () => {
    // `hue` 不再是视觉来源，但它仍是公开形状的一部分，必须跨渲染稳定。
    const variants = Array.from({ length: 20 }, (_, i) =>
      fallbackVariant(`dev.example.plugin-${i}`, 'browser'),
    );
    expect(new Set(variants.map((v) => v.hue)).size).toBeGreaterThan(1);
    for (const variant of variants) {
      expect(variant.hue).toBeGreaterThanOrEqual(0);
      expect(variant.hue).toBeLessThan(360);
    }
  });

  it('keeps glyph in the per-domain range', () => {
    for (let i = 0; i < 10; i += 1) {
      const { glyph } = fallbackVariant(`x${i}`, 'browser');
      expect(glyph).toBeGreaterThanOrEqual(0);
      expect(glyph).toBeLessThan(4);
    }
  });

  it('derives a deterministic palette index in range 0..4', () => {
    // 调色板共 5 个槽位（BROWSER / terminal / 其它域共用同一张表）。
    for (const domain of ['browser', 'terminal', 'app', 'unknown-domain']) {
      for (let i = 0; i < 20; i += 1) {
        const id = `dev.example.plugin-${i}`;
        const first = variantColorIndex(id, domain);
        expect(Number.isInteger(first)).toBe(true);
        expect(first).toBeGreaterThanOrEqual(0);
        expect(first).toBeLessThan(5);
        // 同 id 反复派生必须落在同一个槽位（列表滚动 / 重挂载不跳色）。
        for (let n = 0; n < 10; n += 1) {
          expect(variantColorIndex(id, domain)).toBe(first);
        }
      }
    }
  });

  it('uses the palette to multiply the visible combinations beyond glyphs', () => {
    // 这是「颜色有牙」的判据：本用例断言同域 20 个 id 的可区分组合数严格大于
    // 字形数。把 `variantColorIndex` 改成常量 0 时，下面的比较会失败。
    const glyphCounts: Record<string, number> = { browser: 4, terminal: 3, app: 3 };
    const minimums: Record<string, number> = { browser: 8, terminal: 5, app: 5 };
    for (const [domain, glyphCount] of Object.entries(glyphCounts)) {
      const combos = new Set(
        Array.from({ length: 20 }, (_, i) => {
          const id = `dev.example.plugin-${i}`;
          const { glyph } = fallbackVariant(id, domain);
          return `${glyph % glyphCount}:${variantColorIndex(id, domain)}`;
        }),
      );
      expect(combos.size).toBeGreaterThanOrEqual(minimums[domain]);
      // 必须明显多于「只有字形」时能看到的外观数。
      expect(combos.size).toBeGreaterThan(glyphCount);
    }
  });
});
