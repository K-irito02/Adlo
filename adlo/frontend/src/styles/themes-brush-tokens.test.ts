// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, it, expect } from 'vitest';
import { allExactRuleBodies, findRuleGroups } from './testing/cssRules';

const themesCss = readFileSync(new URL('./themes.css', import.meta.url), 'utf-8');

function valueOf(block: string, token: string): string | undefined {
  return block.match(new RegExp(`${token}:\\s*([^;]+);`))?.[1]?.trim();
}

describe('themes.css brush pattern tokens', () => {
  const lightBlocks = findRuleGroups(themesCss, "[data-theme='light']");
  const darkBlocks = findRuleGroups(themesCss, "[data-theme='dark']");

  it('defines the brush pattern tokens in the first (main) light and dark theme blocks', () => {
    const lightBlock = lightBlocks[0];
    const darkBlock = darkBlocks[0];
    expect(lightBlock).toBeDefined();
    expect(darkBlock).toBeDefined();
    expect(lightBlock).toContain('--chart-brush-pattern:');
    expect(lightBlock).toContain('--chart-brush-pattern-opacity:');
    expect(darkBlock).toContain('--chart-brush-pattern:');
    expect(darkBlock).toContain('--chart-brush-pattern-opacity:');
  });

  it('uses different values per theme (guard against cross-theme override regressions)', () => {
    const lightColor = valueOf(lightBlocks[0], '--chart-brush-pattern');
    const darkColor = valueOf(darkBlocks[0], '--chart-brush-pattern');
    const lightOpacity = valueOf(lightBlocks[0], '--chart-brush-pattern-opacity');
    const darkOpacity = valueOf(darkBlocks[0], '--chart-brush-pattern-opacity');
    expect(lightColor).toBe('#94a3b8');
    expect(lightOpacity).toBe('0.5');
    expect(darkColor).toBe('rgba(203, 213, 225, 0.12)');
    expect(darkOpacity).toBe('1');
    expect(lightColor).not.toBe(darkColor);
    expect(lightOpacity).not.toBe(darkOpacity);
  });

  it('keeps the theme-independent :root block free of theme-dependent chart tokens', () => {
    const markerStart = themesCss.indexOf('Theme-Independent Tokens');
    expect(markerStart).toBeGreaterThanOrEqual(0);
    const themeIndependent = themesCss.slice(markerStart);
    expect(themeIndependent).not.toContain('--chart-brush-pattern');
    expect(themeIndependent).not.toContain('--chart-brush-pattern-opacity');
    // Generic guard: no chart token may live after the theme-independent marker
    // (same root cause — a `:root` block overriding themed tokens by cascade order).
    expect(themeIndependent).not.toMatch(/--chart-[a-z0-9-]+:/);
  });

  it('keeps every standalone :root block in themes.css free of theme-dependent chart tokens', () => {
    const rootBodies = allExactRuleBodies(themesCss, ':root');
    expect(rootBodies.length).toBeGreaterThan(0);
    for (const body of rootBodies) {
      expect(body).not.toMatch(/--chart-[a-z0-9-]+:/);
    }
  });
});
