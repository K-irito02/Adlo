import { describe, expect, it } from 'vitest';
import { computeCollapsedUnchangedRanges, computeHeavyLineChanges } from './heavyLineDiff';

describe('computeHeavyLineChanges', () => {
  it('identical content returns empty sets', () => {
    const r = computeHeavyLineChanges('a\nb', 'a\nb');
    expect(r).not.toBeNull();
    expect([...r!.removed]).toEqual([]);
    expect([...r!.added]).toEqual([]);
  });

  it('marks an inserted line green', () => {
    const r = computeHeavyLineChanges('a\nb\nc', 'a\nx\nb\nc');
    expect([...r!.added]).toEqual([2]);
    expect([...r!.removed]).toEqual([]);
  });

  it('marks a deleted line red', () => {
    const r = computeHeavyLineChanges('a\nx\nb\nc', 'a\nb\nc');
    expect([...r!.removed]).toEqual([2]);
    expect([...r!.added]).toEqual([]);
  });

  it('marks a modified line on both sides', () => {
    const r = computeHeavyLineChanges('a\nold\nc', 'a\nnew\nc');
    expect([...r!.removed]).toEqual([2]);
    expect([...r!.added]).toEqual([2]);
  });

  it('handles CRLF line endings without shifting line numbers', () => {
    const r = computeHeavyLineChanges('a\r\nold\r\nc', 'a\r\nnew\r\nc');
    expect([...r!.removed]).toEqual([2]);
    expect([...r!.added]).toEqual([2]);
  });

  it('handles insert and delete in the same block', () => {
    const r = computeHeavyLineChanges('a\nb\nc\nd', 'a\nB\nc\nD');
    expect([...r!.removed]).toEqual([2, 4]);
    expect([...r!.added]).toEqual([2, 4]);
  });

  it('marks all lines when one side is empty', () => {
    expect([...computeHeavyLineChanges('', 'a\nb')!.added]).toEqual([1, 2]);
    expect([...computeHeavyLineChanges('a\nb', '')!.removed]).toEqual([1, 2]);
  });

  it('returns null for a fully reversed file', () => {
    const base = Array.from({ length: 600 }, (_, i) => `line-${i}`).join('\n');
    const reversed = Array.from({ length: 600 }, (_, i) => `line-${599 - i}`).join('\n');
    expect(computeHeavyLineChanges(base, reversed)).toBeNull();
  });

  it('returns null above the line cap', () => {
    const huge = '\n'.repeat(50_000);
    expect(computeHeavyLineChanges(huge, huge + '\nx')).toBeNull();
  });
});

describe('computeCollapsedUnchangedRanges', () => {
  it('collapses long unchanged blocks while keeping context around changes', () => {
    expect(computeCollapsedUnchangedRanges(new Set([20]), 50, 3, 8)).toEqual([
      { fromLine: 1, toLine: 16 },
      { fromLine: 24, toLine: 50 },
    ]);
  });

  it('keeps short gaps visible', () => {
    expect(computeCollapsedUnchangedRanges(new Set([5, 10]), 20, 2, 9)).toEqual([]);
  });

  it('returns no ranges when nothing changed', () => {
    expect(computeCollapsedUnchangedRanges(new Set(), 100)).toEqual([]);
  });
});
