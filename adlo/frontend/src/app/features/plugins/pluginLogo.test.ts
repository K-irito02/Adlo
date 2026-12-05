import { describe, expect, it } from 'vitest';
import { IconDeepSeek, IconProfileBash, IconProfileCmd, IconProfilePowerShell } from '@icons';
import { DEFAULT_GLYPHS, DOMAIN_GLYPHS, fallbackVariant } from './pluginLogo';

/** 单域 20 个 id 的派生集合（测试数据统一在这里生成）。 */
function variantsFor(domain: string, count = 20) {
  return Array.from({ length: count }, (_, i) =>
    fallbackVariant(`dev.example.plugin-${i}`, domain),
  );
}

function looksFor(domain: string): Set<string> {
  return new Set(variantsFor(domain).map((v) => `${v.glyph}:${v.hue}`));
}

/**
 * 「双维相乘」判据：不同外观数必须同时多于字形数**和**色相数。
 *
 * 任一维度塌成常量时，外观数会退化到另一维度，下面的两个 `>` 比较就会失败——
 * 这让字形与色相都必须真实参与区分，而不是纸面上乘了一个看不见的维度。
 */
function expectDimensionsMultiply(domain: string): Set<string> {
  const looks = looksFor(domain);
  const glyphs = new Set(variantsFor(domain).map((v) => v.glyph));
  const hues = new Set(variantsFor(domain).map((v) => v.hue));
  expect(looks.size).toBeGreaterThan(glyphs.size);
  expect(looks.size).toBeGreaterThan(hues.size);
  return looks;
}

describe('fallbackVariant', () => {
  it('is stable for the same id', () => {
    expect(fallbackVariant('dev.example.a', 'browser')).toEqual(
      fallbackVariant('dev.example.a', 'browser'),
    );
    // 单次两连比只能捕捉一部分随机漂移；列表滚动 / 面板重挂载会反复调用，
    // 这里按渲染次数连取 50 次，稳定性才有牙。
    const first = fallbackVariant('dev.example.a', 'browser');
    for (let i = 0; i < 50; i += 1) {
      expect(fallbackVariant('dev.example.a', 'browser')).toEqual(first);
    }
  });

  it('never drifts across repeated derivations', () => {
    const variants = Array.from({ length: 20 }, () => fallbackVariant('dev.example.a', 'browser'));
    expect(new Set(variants.map((v) => `${v.glyph}:${v.hue}`)).size).toBe(1);
  });

  it('gives most same-domain ids a distinct look (browser)', () => {
    // 判据是用户能看到的外观：字形 × 色相。把 `hue` 改成常量 0 时外观退化到
    // 只剩字形数，把 `glyph` 改成常量 0 时退化到只剩色相数；两种塌陷分别让
    // `expectDimensionsMultiply` 里的一个 `>` 比较失败。
    const looks = expectDimensionsMultiply('browser');
    expect(looks.size).toBeGreaterThanOrEqual(18);
  });

  it('gives most same-domain ids a distinct look (terminal)', () => {
    const looks = expectDimensionsMultiply('terminal');
    expect(looks.size).toBeGreaterThanOrEqual(18);
  });

  it('gives most same-domain ids a distinct look (app / unknown domain)', () => {
    for (const domain of ['app', 'unknown-domain']) {
      const looks = expectDimensionsMultiply(domain);
      expect(looks.size).toBeGreaterThanOrEqual(18);
    }
  });

  it('keeps glyph in the per-domain range', () => {
    const counts: Record<string, number> = {
      browser: DOMAIN_GLYPHS.browser.length,
      terminal: DOMAIN_GLYPHS.terminal.length,
      app: DEFAULT_GLYPHS.length,
      'unknown-domain': DEFAULT_GLYPHS.length,
    };
    for (const [domain, count] of Object.entries(counts)) {
      for (let i = 0; i < 40; i += 1) {
        const { glyph } = fallbackVariant(`x${i}`, domain);
        expect(Number.isInteger(glyph)).toBe(true);
        expect(glyph).toBeGreaterThanOrEqual(0);
        expect(glyph).toBeLessThan(count);
      }
    }
  });

  it('derives a hue on the 10-degree grid in [0, 350]', () => {
    for (const domain of ['browser', 'terminal', 'app', 'unknown-domain']) {
      for (let i = 0; i < 40; i += 1) {
        const { hue } = fallbackVariant(`x${i}`, domain);
        expect(hue % 10).toBe(0);
        expect(hue).toBeGreaterThanOrEqual(0);
        expect(hue).toBeLessThanOrEqual(350);
      }
    }
  });

  it('spreads glyphs across the whole family rather than clustering', () => {
    // 20 个 id 应覆盖几乎整个字形族；把 `glyph` 压成常量 0 时只剩 1 种。
    expect(new Set(variantsFor('browser').map((v) => v.glyph)).size).toBeGreaterThanOrEqual(5);
    expect(new Set(variantsFor('terminal').map((v) => v.glyph)).size).toBeGreaterThanOrEqual(4);
    expect(new Set(variantsFor('app').map((v) => v.glyph)).size).toBeGreaterThanOrEqual(5);
  });

  it('spreads hues across the whole circle rather than clustering', () => {
    // 20 个 id 落在 36 档色相上应当铺开；把 `hue` 压成常量 0 时只剩 1 档。
    const hues = new Set(variantsFor('browser').map((v) => v.hue));
    expect(hues.size).toBeGreaterThanOrEqual(12);
  });

  it('keeps glyph families at their documented sizes', () => {
    expect(DOMAIN_GLYPHS.browser).toHaveLength(6);
    expect(DOMAIN_GLYPHS.terminal).toHaveLength(5);
    expect(DEFAULT_GLYPHS).toHaveLength(6);
  });

  it('never uses a brand logo as a generic fallback glyph', () => {
    // 品牌图标（PowerShell / Bash / Cmd / DeepSeek）用给通用插件会误导，
    // 因此三个字形族都不包含它们。
    const brand = [IconProfilePowerShell, IconProfileBash, IconProfileCmd, IconDeepSeek];
    const families = [DOMAIN_GLYPHS.browser, DOMAIN_GLYPHS.terminal, DEFAULT_GLYPHS];
    for (const family of families) {
      for (const icon of family) {
        expect(brand).not.toContain(icon);
      }
    }
  });
});
