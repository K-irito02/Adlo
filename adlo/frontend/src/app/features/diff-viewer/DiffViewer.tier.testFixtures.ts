/**
 * DiffViewer 分档用例的输入：重型用行数触发（>10k 行），字符数远低于 1MiB，
 * 这样用例只依赖行数门，不把 1MiB 字符串搬进测试。
 */
export const HEAVY_LINE_SAMPLE = {
  base: 'deleted line\n'.repeat(10_001),
  current: 'kept line\n',
};

export const SMALL_DIFF_SAMPLE = {
  base: 'a\nb',
  current: 'a\nc',
};
