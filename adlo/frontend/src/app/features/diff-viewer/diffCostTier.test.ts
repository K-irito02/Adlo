import { describe, expect, it } from 'vitest';
import {
  classifyDiffTier,
  getHeavyPreviewPanes,
  heavyChangePreviewLength,
  profileDiffCost,
  shouldSkipChangeOutline,
  TEXT_HEAVY_PREVIEW_CHARS,
} from './diffCostTier';

describe('profileDiffCost', () => {
  it('counts lines without splitting the string', () => {
    const profile = profileDiffCost('a\nb\nc', 'a\nb\nc\nd');
    expect(profile.baseLines).toBe(3);
    expect(profile.currentLines).toBe(4);
  });

  it('treats empty content as zero lines', () => {
    const profile = profileDiffCost('', 'x\ny');
    expect(profile.baseLines).toBe(0);
    expect(profile.currentLines).toBe(2);
    expect(profile.baseChars).toBe(0);
  });

  it('counts trailing newline as an extra line', () => {
    expect(profileDiffCost('a\n', '').baseLines).toBe(2);
  });
});

describe('shouldSkipChangeOutline', () => {
  it('skips only the heavy tier (same source as the panel tier)', () => {
    expect(shouldSkipChangeOutline('a', 'b')).toBe(false);
    expect(shouldSkipChangeOutline('x', 'x\n'.repeat(3000))).toBe(false);
    expect(shouldSkipChangeOutline('x', 'x\n'.repeat(10000))).toBe(true);
    const large = 'x'.repeat(TEXT_HEAVY_PREVIEW_CHARS + 1);
    expect(shouldSkipChangeOutline(large, large)).toBe(true);
  });
});

describe('classifyDiffTier', () => {
  it('keeps small diffs in the light tier', () => {
    expect(classifyDiffTier(profileDiffCost('a\nb', 'a\nc'))).toBe('light');
  });

  it('does not degrade a normal 1500-line code diff (cells signal is not a viewer cost)', () => {
    const base = 'a\n'.repeat(1500);
    const current = 'b\n'.repeat(1500);
    expect(classifyDiffTier(profileDiffCost(base, current))).toBe('light');
  });

  it('degrades by line count alone', () => {
    // base 1 行、current 3001 行、字符很少：只由行数触发。
    const profile = profileDiffCost('x', 'x\n'.repeat(3000));
    expect(profile.currentChars).toBeLessThan(TEXT_HEAVY_PREVIEW_CHARS);
    expect(classifyDiffTier(profile)).toBe('degraded');
  });

  it('promotes by line count alone', () => {
    const profile = profileDiffCost('x', 'x\n'.repeat(10001));
    expect(profile.currentChars).toBeLessThan(TEXT_HEAVY_PREVIEW_CHARS);
    expect(classifyDiffTier(profile)).toBe('heavy');
  });

  it('degrades past the light character budget', () => {
    const content = 'x'.repeat(300 * 1024);
    expect(classifyDiffTier(profileDiffCost(content, content))).toBe('degraded');
  });

  it('promotes to heavy past the character gate', () => {
    const content = 'x'.repeat(TEXT_HEAVY_PREVIEW_CHARS + 1);
    expect(classifyDiffTier(profileDiffCost(content, content))).toBe('heavy');
  });

  it('locks the absolute 1 MiB character gate', () => {
    expect(TEXT_HEAVY_PREVIEW_CHARS).toBe(1024 * 1024);
    const gate = 'x'.repeat(TEXT_HEAVY_PREVIEW_CHARS);
    expect(classifyDiffTier(profileDiffCost(gate, gate))).toBe('degraded');
    const over = 'x'.repeat(TEXT_HEAVY_PREVIEW_CHARS + 1);
    expect(classifyDiffTier(profileDiffCost(over, over))).toBe('heavy');
  });

  it('keeps the exact threshold values inside the lighter tier', () => {
    expect(classifyDiffTier(profileDiffCost('x', 'x\n'.repeat(2999)))).toBe('light');
    expect(classifyDiffTier(profileDiffCost('x', 'x\n'.repeat(3000)))).toBe('degraded');
    expect(classifyDiffTier(profileDiffCost('x', 'x\n'.repeat(9999)))).toBe('degraded');
    expect(classifyDiffTier(profileDiffCost('x', 'x\n'.repeat(10000)))).toBe('heavy');
    const gate = 'x'.repeat(TEXT_HEAVY_PREVIEW_CHARS);
    expect(classifyDiffTier(profileDiffCost(gate, gate))).toBe('degraded');
  });
});

describe('heavyChangePreviewLength (事项3：删除型大文件也要进门）', () => {
  it('新增型：current 巨大时取 current', () => {
    expect(heavyChangePreviewLength('', 'x'.repeat(100))).toBe(100);
  });

  it('删除型：current 为空、base 巨大时取 base（此前取 current=0 导致直渲染白屏）', () => {
    expect(heavyChangePreviewLength('y'.repeat(100), '')).toBe(100);
  });

  it('两侧都大时取较大者', () => {
    expect(heavyChangePreviewLength('a'.repeat(10), 'b'.repeat(50))).toBe(50);
    expect(heavyChangePreviewLength('a'.repeat(50), 'b'.repeat(10))).toBe(50);
  });

  it('删除型 2MB base 的体积显示值超过 1MiB', () => {
    const len = heavyChangePreviewLength('z'.repeat(2 * 1024 * 1024), '');
    expect(len).toBeGreaterThan(TEXT_HEAVY_PREVIEW_CHARS);
  });

  it('小文件两侧都不超限', () => {
    expect(heavyChangePreviewLength('base', 'current')).toBeLessThanOrEqual(
      TEXT_HEAVY_PREVIEW_CHARS,
    );
  });
});

describe('getHeavyPreviewPanes (方案A-2：重型确认后 plain 展示分 pane）', () => {
  it('删除型（current 空）只展 base', () => {
    expect(getHeavyPreviewPanes('base-content', '')).toEqual(['base']);
  });

  it('新增型（base 空）只展 current', () => {
    expect(getHeavyPreviewPanes('', 'current-content')).toEqual(['current']);
  });

  it('双侧都有内容展双 pane（独立滚动，各自虚拟化）', () => {
    expect(getHeavyPreviewPanes('a', 'b')).toEqual(['base', 'current']);
  });

  it('双侧都空展空（调用端回退原有渲染）', () => {
    expect(getHeavyPreviewPanes('', '')).toEqual([]);
  });
});
