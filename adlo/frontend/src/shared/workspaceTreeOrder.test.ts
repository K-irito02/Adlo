import { describe, expect, it } from 'vitest';
import { compareTreeNameOrder, compareWorkspaceTreeNodes } from './workspaceTreeOrder';

describe('compareTreeNameOrder', () => {
  it('matches Rust byte/Unicode order instead of localeCompare collation', () => {
    // localeCompare 会把小写 n 排在 README 前，后端字节序是 R(82) < n(110)。
    expect(compareTreeNameOrder('README.md', 'no-upstream-2-change.txt')).toBeLessThan(0);
    // localeCompare 会把中文排在 ASCII 前/后不同；后端字节序 ASCII `perf-3` 必在中文前。
    expect(compareTreeNameOrder('perf-3', '演示')).toBeLessThan(0);
    // 码点序：新(0x65B0) < 演(0x6F14)。
    expect(compareTreeNameOrder('新建文件夹', '演示')).toBeLessThan(0);
  });

  it('orders supplementary code points above BMP code points like Rust UTF-8 byte order', () => {
    // UTF-16 code unit 比较会把代理对(0xD83D)排到 0xFFFD 前，码点序相反。
    expect(compareTreeNameOrder('\uFFFD', '\u{1F600}')).toBeLessThan(0);
  });

  it('returns 0 for equal names and is deterministic for prefixes', () => {
    expect(compareTreeNameOrder('src', 'src')).toBe(0);
    expect(compareTreeNameOrder('src', 'src/app')).toBeLessThan(0);
  });
});

describe('compareWorkspaceTreeNodes', () => {
  it('keeps directories before files then compares names in backend order', () => {
    const nodes = [
      { kind: 'file', name: 'README.md' },
      { kind: 'directory', name: '演示' },
      { kind: 'directory', name: 'perf-3' },
      { kind: 'file', name: 'no-upstream-2-change.txt' },
    ];
    expect(nodes.sort(compareWorkspaceTreeNodes).map((node) => node.name)).toEqual([
      'perf-3',
      '演示',
      'README.md',
      'no-upstream-2-change.txt',
    ]);
  });
});
