import { describe, expect, it } from 'vitest';
import { isPlainObject, sanitizeWorkspaceBuckets } from '../workspaceScopedState';

describe('isPlainObject', () => {
  it('只接受非数组的普通对象', () => {
    expect(isPlainObject({})).toBe(true);
    expect(isPlainObject({ a: 1 })).toBe(true);
    expect(isPlainObject([])).toBe(false);
    expect(isPlainObject(null)).toBe(false);
    expect(isPlainObject('x')).toBe(false);
  });
});

describe('sanitizeWorkspaceBuckets', () => {
  const bucket = (value: unknown) =>
    isPlainObject(value) && typeof value.name === 'string' ? { name: value.name } : undefined;

  it('保留合法桶并按工作区分组', () => {
    const state = sanitizeWorkspaceBuckets(
      { workspaces: { 'ws-1': { name: 'a' }, 'ws-2': { name: 'b' } } },
      bucket,
    );
    expect(state).toEqual({ workspaces: { 'ws-1': { name: 'a' }, 'ws-2': { name: 'b' } } });
  });

  it('丢弃畸形桶而不是整份状态', () => {
    const state = sanitizeWorkspaceBuckets(
      { workspaces: { 'ws-1': { name: 'a' }, 'ws-2': { name: 2 }, 'ws-3': null } },
      bucket,
    );
    expect(state).toEqual({ workspaces: { 'ws-1': { name: 'a' } } });
  });

  it('顶层形状非法时返回空状态', () => {
    expect(sanitizeWorkspaceBuckets(null, bucket)).toEqual({ workspaces: {} });
    expect(sanitizeWorkspaceBuckets([], bucket)).toEqual({ workspaces: {} });
    expect(sanitizeWorkspaceBuckets({ workspaces: [] }, bucket)).toEqual({ workspaces: {} });
  });
});
