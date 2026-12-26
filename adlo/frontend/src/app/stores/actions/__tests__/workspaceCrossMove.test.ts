import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createStore } from 'zustand';
import { createWorkspaceActions } from '../workspaceActions';

interface CrossBridge {
  moveFileAcross: ReturnType<typeof vi.fn>;
  copyFileAcross: ReturnType<typeof vi.fn>;
  reorderSidebar: ReturnType<typeof vi.fn>;
  renameFile: ReturnType<typeof vi.fn>;
}

let bridge: CrossBridge;

function makeStore() {
  let actions: ReturnType<typeof createWorkspaceActions> | undefined;
  const saveDirtyEditors = vi.fn(async () => ({ saved: 1, failed: 0 }));
  const refreshWorkspaceTreeDirs = vi.fn(async () => {});
  const refreshWorkspaceTree = vi.fn(async () => {});
  const store = createStore<Record<string, unknown>>((set, get) => {
    actions = createWorkspaceActions(set as never, () => get() as never);
    return {
      appInfo: {},
      recentWorkspaces: [
        { id: 'ws-a', path: '/a' },
        { id: 'ws-b', path: '/b' },
      ],
      workspaceTrees: { 'ws-a': [], 'ws-b': [] },
      workspaceTreeLoadedDirs: {
        'ws-a': { '': true, notes: true },
        'ws-b': { '': true, docs: true },
      },
      expandedFileTreePaths: {},
      expandedChangesTreePaths: {},
      fileChildOrder: {},
      filePreviewModeByPath: {},
      errorToasts: [],
      clearErrorToasts: vi.fn(),
      reportError: vi.fn(() => 'toast'),
      ...actions,
      saveDirtyEditors,
      refreshWorkspaceTreeDirs,
      refreshWorkspaceTree,
    };
  });
  if (!actions) {
    throw new Error('workspace actions were not created');
  }
  return { store, actions, saveDirtyEditors, refreshWorkspaceTreeDirs, refreshWorkspaceTree };
}

const input = {
  sourceWorkspacePath: '/a',
  sourceRelativePath: 'notes/a.txt',
  targetWorkspacePath: '/b',
  targetRelativePath: 'docs/a.txt',
};

describe('跨工作区移动 / 复制 / 侧栏排序', () => {
  beforeEach(() => {
    bridge = {
      moveFileAcross: vi.fn(async () => ({ ok: true, data: true })),
      copyFileAcross: vi.fn(async () => ({ ok: true, data: true })),
      reorderSidebar: vi.fn(async () => ({ ok: true, data: [{ id: 'ws-b' }, { id: 'ws-a' }] })),
      renameFile: vi.fn(async () => ({ ok: true, data: true })),
    };
    vi.stubGlobal('digitalLife', { workspace: bridge });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('跨区移动前 flush 草稿，成功后只刷新源/目标受影响父目录', async () => {
    const { actions, saveDirtyEditors, refreshWorkspaceTreeDirs, refreshWorkspaceTree } =
      makeStore();

    const ok = await actions.moveWorkspaceFileAcross(input);

    expect(ok).toBe(true);
    expect(saveDirtyEditors).toHaveBeenCalledTimes(1);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledWith('ws-a', '/a', ['notes']);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledWith('ws-b', '/b', ['docs']);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledTimes(2);
    expect(refreshWorkspaceTree).not.toHaveBeenCalled();
  });

  it('跨区移动失败返回 false，不刷新树', async () => {
    bridge.moveFileAcross.mockResolvedValueOnce({
      ok: false,
      error: { code: 'IO', message: 'target already exists' },
    });
    const { actions, refreshWorkspaceTreeDirs } = makeStore();

    const ok = await actions.moveWorkspaceFileAcross(input);

    expect(ok).toBe(false);
    expect(refreshWorkspaceTreeDirs).not.toHaveBeenCalled();
  });

  it('跨区复制成功后只刷新目标工作区受影响父目录', async () => {
    const { actions, refreshWorkspaceTreeDirs, refreshWorkspaceTree } = makeStore();

    const ok = await actions.copyWorkspaceFileAcross(input);

    expect(ok).toBe(true);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledTimes(1);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledWith('ws-b', '/b', ['docs']);
    expect(refreshWorkspaceTree).not.toHaveBeenCalled();
  });

  it('rename 只刷新受影响父目录，不触达其它已加载目录', async () => {
    const { store, actions, refreshWorkspaceTreeDirs } = makeStore();
    store.setState({
      workspaceTrees: { 'ws-a': [], 'ws-b': [] },
      workspaceTreeLoadedDirs: {
        'ws-a': { '': true, src: true, other: true },
        'ws-b': { '': true, docs: true },
      },
    });
    await actions.renameWorkspaceFile('src/a.txt', 'b.txt', '/a');
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledTimes(1);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledWith('ws-a', '/a', ['src']);
  });

  it('侧栏排序写入接口返回的最新列表', async () => {
    const { store, actions } = makeStore();

    await actions.reorderSidebarWorkspaces(['ws-b', 'ws-a']);

    expect(bridge.reorderSidebar).toHaveBeenCalledWith(['ws-b', 'ws-a']);
    expect(store.getState().recentWorkspaces).toEqual([{ id: 'ws-b' }, { id: 'ws-a' }]);
  });
});
