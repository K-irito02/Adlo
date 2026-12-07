import { describe, expect, it } from 'vitest';
import { IconDeepSeek, IconProfileBash, IconProfileCmd, IconProfilePowerShell } from '@icons';
import { PLUGIN_GLYPHS, fallbackVariant } from './pluginLogo';

/** 20 个 id 的派生集合（测试数据统一在这里生成）。 */
function variantsFor(count = 20) {
  return Array.from({ length: count }, (_, i) => fallbackVariant(`dev.example.plugin-${i}`));
}

describe('fallbackVariant', () => {
  it('is stable for the same id', () => {
    expect(fallbackVariant('dev.example.a')).toEqual(fallbackVariant('dev.example.a'));
    // 单次两连比只能捕捉一部分随机漂移；列表滚动 / 面板重挂载会反复调用，
    // 这里按渲染次数连取 50 次，稳定性才有牙。
    const first = fallbackVariant('dev.example.a');
    for (let i = 0; i < 50; i += 1) {
      expect(fallbackVariant('dev.example.a')).toEqual(first);
    }
  });

  it('never drifts across repeated derivations', () => {
    const variants = Array.from({ length: 20 }, () => fallbackVariant('dev.example.a'));
    expect(new Set(variants.map((v) => `${v.glyph}:${v.hue}`)).size).toBe(1);
  });

  /**
   * 「双维相乘」判据：任一维度塌成常量时，外观数会退化到另一维度。
   * 忘了为什么用 `>=`：20 个 id 若恰好命中 20 个互不相同的组合，那是更优结果。
   */
  it('gives most ids a distinct look', () => {
    const looks = new Set(variantsFor().map((v) => `${v.glyph}:${v.hue}`));
    const glyphSpan = PLUGIN_GLYPHS.length;
    const hueSpan = 36;
    expect(looks.size).toBeGreaterThanOrEqual(18);
    // 超过任一维度的上限即证明两维都在起作用。
    expect(looks.size).toBeGreaterThan(Math.min(glyphSpan, hueSpan));
  });

  it('keeps glyph in the family range', () => {
    for (let i = 0; i < 40; i += 1) {
      const { glyph } = fallbackVariant(`x${i}`);
      expect(Number.isInteger(glyph)).toBe(true);
      expect(glyph).toBeGreaterThanOrEqual(0);
      expect(glyph).toBeLessThan(PLUGIN_GLYPHS.length);
    }
  });

  it('derives a hue on the 10-degree grid in [0, 350]', () => {
    for (let i = 0; i < 40; i += 1) {
      const { hue } = fallbackVariant(`x${i}`);
      expect(hue % 10).toBe(0);
      expect(hue).toBeGreaterThanOrEqual(0);
      expect(hue).toBeLessThanOrEqual(350);
    }
  });

  it('spreads glyphs across the whole family rather than clustering', () => {
    // 20 个 id 应覆盖几乎整个字形族；把 `glyph` 压成常量 0 时只剩 1 种。
    expect(new Set(variantsFor().map((v) => v.glyph)).size).toBeGreaterThanOrEqual(5);
  });

  it('spreads hues across the whole circle rather than clustering', () => {
    // 20 个 id 落在 36 档色相上应当铺开；把 `hue` 压成常量 0 时只剩 1 档。
    expect(new Set(variantsFor().map((v) => v.hue)).size).toBeGreaterThanOrEqual(12);
  });

  it('keeps the glyph family at its documented size', () => {
    expect(PLUGIN_GLYPHS).toHaveLength(6);
  });

  it('never uses a brand logo as a generic fallback glyph', () => {
    // 品牌图标（PowerShell / Bash / Cmd / DeepSeek）用给通用插件会误导。
    const brand = [IconProfilePowerShell, IconProfileBash, IconProfileCmd, IconDeepSeek];
    for (const icon of PLUGIN_GLYPHS) {
      expect(brand).not.toContain(icon);
    }
  });
});
