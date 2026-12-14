import { describe, expect, it } from 'vitest';
import { paneLabelPatch, reorderPaneIds } from '../terminalPaneActions';

describe('reorderPaneIds', () => {
  it('按索引移动窗格 id', () => {
    expect(reorderPaneIds(['a', 'b', 'c'], 0, 2)).toEqual(['b', 'c', 'a']);
    expect(reorderPaneIds(['a', 'b', 'c'], 2, 0)).toEqual(['c', 'a', 'b']);
  });

  it('原地移动或越界返回 null（调用方不写 store）', () => {
    expect(reorderPaneIds(['a', 'b'], 1, 1)).toBeNull();
    expect(reorderPaneIds(['a', 'b'], -1, 0)).toBeNull();
    expect(reorderPaneIds(['a', 'b'], 0, 2)).toBeNull();
    expect(reorderPaneIds([], 0, 0)).toBeNull();
  });

  it('不修改传入数组', () => {
    const ids = ['a', 'b', 'c'];
    reorderPaneIds(ids, 0, 1);
    expect(ids).toEqual(['a', 'b', 'c']);
  });
});

describe('paneLabelPatch', () => {
  it('多码点标注只保留第一个码点', () => {
    expect(paneLabelPatch('ab')).toEqual({ label: 'a' });
  });

  it('空标注写 undefined（JSON 序列化时省略该键）', () => {
    expect(paneLabelPatch('')).toEqual({ label: undefined });
  });

  it('单个 emoji 作为完整码点保留', () => {
    expect(paneLabelPatch('😀x')).toEqual({ label: '😀' });
  });
});
