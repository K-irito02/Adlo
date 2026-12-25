import { describe, expect, it } from 'vitest';
import { paneLabelPatch } from '../terminalPaneActions';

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
