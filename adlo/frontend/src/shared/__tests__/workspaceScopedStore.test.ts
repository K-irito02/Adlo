import { describe, expect, it } from 'vitest';
import { isPlainObject } from '../workspaceScopedState';
import {
  createLocalStorageAdapter,
  createMemoryAdapter,
  createWorkspaceScopedStore,
} from '../workspaceScopedStore';

const bucket = (value: unknown) =>
  isPlainObject(value) && typeof value.name === 'string' ? { name: value.name } : undefined;

const state = {
  workspaces: {
    'ws-1': { name: 'a' },
    'ws-2': { name: 'b' },
    'ws-ghost': { name: 'ghost' },
  },
};

describe('createWorkspaceScopedStore', () => {
  it('读取时按有效工作区剪枝并回写，单桶畸形被丢弃', async () => {
    const adapter = createMemoryAdapter(
      JSON.stringify({ workspaces: { ...state.workspaces, 'ws-bad': { name: 2 } } }),
    );
    const store = createWorkspaceScopedStore<{ name: string }>({
      adapter,
      sanitizeBucket: bucket,
      activeWorkspaceIds: () => new Set(['ws-1', 'ws-2']),
    });

    expect(await store.load()).toEqual({
      workspaces: { 'ws-1': { name: 'a' }, 'ws-2': { name: 'b' } },
    });
    // 剪枝结果已回写：下一次读取看不到幽灵桶。
    expect(JSON.parse(String(await adapter.read()))).toEqual({
      workspaces: { 'ws-1': { name: 'a' }, 'ws-2': { name: 'b' } },
    });
  });

  it('有效集合为空时跳过剪枝（未加载不代表全删）', async () => {
    const adapter = createMemoryAdapter(JSON.stringify(state));
    const store = createWorkspaceScopedStore<{ name: string }>({
      adapter,
      sanitizeBucket: bucket,
      activeWorkspaceIds: () => new Set(),
    });

    expect((await store.load()).workspaces).toHaveProperty('ws-ghost');
  });

  it('没有 activeWorkspaceIds 时只做 schema 收敛，不猜剪枝', async () => {
    const adapter = createMemoryAdapter(JSON.stringify(state));
    const store = createWorkspaceScopedStore<{ name: string }>({ adapter, sanitizeBucket: bucket });
    expect((await store.load()).workspaces).toHaveProperty('ws-ghost');
  });

  it('save 先剪枝再写，旧写入无法复活已删工作区', async () => {
    const adapter = createMemoryAdapter();
    const store = createWorkspaceScopedStore<{ name: string }>({
      adapter,
      sanitizeBucket: bucket,
      activeWorkspaceIds: async () => new Set(['ws-2']),
    });

    await store.save({ workspaces: { 'ws-1': { name: 'a' }, 'ws-2': { name: 'b' } } });

    expect(JSON.parse(String(await adapter.read()))).toEqual({
      workspaces: { 'ws-2': { name: 'b' } },
    });
  });

  it('remove 只删点名工作区，并返回是否真的删掉了', async () => {
    const adapter = createMemoryAdapter(JSON.stringify(state));
    const store = createWorkspaceScopedStore<{ name: string }>({ adapter, sanitizeBucket: bucket });

    expect(await store.remove('ws-1')).toBe(true);
    expect(await store.remove('ws-1')).toBe(false);
    expect(JSON.parse(String(await adapter.read())).workspaces).toEqual({
      'ws-2': { name: 'b' },
      'ws-ghost': { name: 'ghost' },
    });
  });

  it('坏 JSON 与非法顶层形状都收敛成空状态', async () => {
    for (const raw of ['{oops', '[]', JSON.stringify({ workspaces: [] })]) {
      const store = createWorkspaceScopedStore<{ name: string }>({
        adapter: createMemoryAdapter(raw),
        sanitizeBucket: bucket,
      });
      expect(await store.load()).toEqual({ workspaces: {} });
    }
  });

  it('localStorage 适配器按调用方给的键读写', async () => {
    const key = 'adl:test:workspace-scoped';
    localStorage.removeItem(key);
    const store = createWorkspaceScopedStore<{ name: string }>({
      adapter: createLocalStorageAdapter(key),
      sanitizeBucket: bucket,
    });

    await store.save({ workspaces: { 'ws-1': { name: 'a' } } });
    expect(JSON.parse(localStorage.getItem(key) ?? 'null')).toEqual({
      workspaces: { 'ws-1': { name: 'a' } },
    });
    expect(await store.load()).toEqual({ workspaces: { 'ws-1': { name: 'a' } } });
    localStorage.removeItem(key);
  });
});
