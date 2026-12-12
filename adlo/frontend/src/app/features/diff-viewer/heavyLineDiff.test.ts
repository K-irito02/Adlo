import { describe, expect, it } from 'vitest';
import { computeCollapsedUnchangedRangePairs, computeHeavyLineChanges } from './heavyLineDiff';

function joinLines(count: number, make: (index: number) => string = (index) => `line-${index}`) {
  return Array.from({ length: count }, (_, index) => make(index + 1)).join('\n');
}

describe('computeHeavyLineChanges', () => {
  it('identical content returns empty sets', () => {
    const r = computeHeavyLineChanges('a\nb', 'a\nb');
    expect(r).not.toBeNull();
    expect([...r!.removed]).toEqual([]);
    expect([...r!.added]).toEqual([]);
    expect(r!.unchangedRuns).toEqual([{ baseFrom: 1, baseTo: 2, currentFrom: 1, currentTo: 2 }]);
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

describe('computeCollapsedUnchangedRangePairs', () => {
  it('collapses long unchanged blocks while keeping context around changes', () => {
    const base = joinLines(50);
    const current = joinLines(50, (line) => (line === 20 ? 'changed' : `line-${line}`));
    const pairs = computeCollapsedUnchangedRangePairs(computeHeavyLineChanges(base, current)!);
    expect(pairs).toEqual([
      { base: { fromLine: 1, toLine: 16 }, current: { fromLine: 1, toLine: 16 } },
      { base: { fromLine: 24, toLine: 50 }, current: { fromLine: 24, toLine: 50 } },
    ]);
  });

  it('keeps short gaps visible', () => {
    const base = joinLines(20);
    const current = joinLines(20, (line) =>
      line === 5 || line === 10 ? 'changed' : `line-${line}`,
    );
    expect(
      computeCollapsedUnchangedRangePairs(computeHeavyLineChanges(base, current)!, 2, 9),
    ).toEqual([]);
  });

  it('returns no pairs when nothing changed', () => {
    expect(computeCollapsedUnchangedRangePairs(computeHeavyLineChanges('a\nb', 'a\nb')!)).toEqual(
      [],
    );
  });

  it('pairs the same unchanged block on both sides after a pure insertion', () => {
    const base = joinLines(40);
    const inserted = Array.from({ length: 20 }, (_, index) => `inserted-${index + 1}`).join('\n');
    const tail = joinLines(40).split('\n').slice(10).join('\n');
    const current = [joinLines(10), inserted, tail].join('\n');
    const changes = computeHeavyLineChanges(base, current)!;
    const pairs = computeCollapsedUnchangedRangePairs(changes);
    // 只有尾部那段足够长；两侧行号不同，但必须成对出现，供同步展开。
    expect(pairs).toHaveLength(1);
    expect(pairs[0].base).toEqual({ fromLine: 14, toLine: 40 });
    expect(pairs[0].current).toEqual({ fromLine: 34, toLine: 60 });
    expect(changes.unchangedRuns).toEqual([
      { baseFrom: 1, baseTo: 10, currentFrom: 1, currentTo: 10 },
      { baseFrom: 11, baseTo: 40, currentFrom: 31, currentTo: 60 },
    ]);
  });
});
