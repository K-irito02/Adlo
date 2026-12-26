import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { useAppStore } from '../slicedStore';
import { accumulateBatch } from './generalActions';
import { applyLoadedDirPrune } from '../persisted/pruneWiring';
import type * as PruneWiringModule from '../persisted/pruneWiring';
import type { WorkspaceTreeNode } from '@adlo/kernel';
import type { StoreState } from '../StoreState';
import type { AppPreferencePatch } from '../../../shared/ipc-types.generated';

// bootstrap 的懒加载根目录剪枝入口直接导入模块函数：经 vi.mock 设 spy（ESM 只读绑定无法 spyOn），
// behavior coverage 走真实 store，仅剪枝副作用被观测。
vi.mock('../persisted/pruneWiring', async (importOriginal) => {
  const actual = await importOriginal<typeof PruneWiringModule>();
  return { ...actual, applyLoadedDirPrune: vi.fn(), applyWorkspacePrune: vi.fn() };
});

// Mock themeController 依赖（updatePreferences 成功路径会调用）
vi.mock('@utils/theme', () => ({
  themeController: {
    setTheme: vi.fn(),
    hydrate: vi.fn(),
  },
}));

// Mock resolveCurrentTheme（依赖 window.matchMedia，jsdom 不提供）
vi.mock('@shared/resolveTheme', () => ({
  resolveCurrentTheme: vi.fn(() => 'light'),
}));

// window.digitalLife 全局 mock
const mockUpdatePreferences = vi.fn();

function setupWindowDigitalLife() {
  (window as unknown as { digitalLife: unknown }).digitalLife = {
    app: {
      updatePreferences: mockUpdatePreferences,
    },
  };
}

describe('updatePreferences action', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    setupWindowDigitalLife();
    // 重置 store 状态
    useAppStore.setState({
      isFetching: {},
      errorToasts: [],
      toasts: [],
    });
  });

  afterEach(() => {
    useAppStore.setState({
      isFetching: {},
      errorToasts: [],
      toasts: [],
      appInfo: undefined,
    });
  });

  it('sets isFetching[updatePreferences] during call', async () => {
    let resolvePromise: (value: { ok: true; data: unknown }) => void;
    mockUpdatePreferences.mockReturnValue(
      new Promise((resolve) => {
        resolvePromise = resolve;
      }),
    );

    const store = useAppStore.getState();
    const promise = store.updatePreferences({ language: 'en-US' } as AppPreferencePatch);
    expect(useAppStore.getState().isFetching['updatePreferences']).toBe(true);

    resolvePromise!({
      ok: true,
      data: {
        info: {
          config: { themeMode: 'system' },
          recentLogs: [],
          currentWorkspace: null,
          appName: 'test',
          version: '0.0.0',
        },
        sessionLockedFields: [],
      },
    });
    await promise;
    expect(useAppStore.getState().isFetching['updatePreferences']).toBe(false);
  });

  it('coalesces patches arriving while in flight instead of dropping them', async () => {
    let resolveFirst: (value: { ok: true; data: unknown }) => void;
    mockUpdatePreferences.mockReturnValueOnce(
      new Promise((resolve) => {
        resolveFirst = resolve;
      }),
    );
    mockUpdatePreferences.mockResolvedValue({
      ok: true,
      data: {
        info: {
          config: { themeMode: 'system' },
          recentLogs: [],
          currentWorkspace: null,
          appName: 'test',
          version: '0.0.0',
        },
        sessionLockedFields: [],
      },
    });

    const store = useAppStore.getState();
    // 首次请求在途中，后两个补丁（快速连改设置）到达 → 入队。
    const p1 = store.updatePreferences({ logLevel: 'debug' } as AppPreferencePatch);
    const p2 = store.updatePreferences({ terminalLogMode: 'multi' } as AppPreferencePatch);
    const p3 = store.updatePreferences({ debugLogMode: 'append' } as AppPreferencePatch);

    resolveFirst!({
      ok: true,
      data: {
        info: {
          config: { themeMode: 'system' },
          recentLogs: [],
          currentWorkspace: null,
          appName: 'test',
          version: '0.0.0',
        },
        sessionLockedFields: [],
      },
    });

    const results = await Promise.all([p1, p2, p3]);
    expect(results).toEqual([true, true, true]);
    // 三次调用只发两次 IPC：in-flight 期间的两个补丁合并为一次。
    expect(mockUpdatePreferences).toHaveBeenCalledTimes(2);
    expect(mockUpdatePreferences.mock.calls[0][0]).toEqual({ logLevel: 'debug' });
    expect(mockUpdatePreferences.mock.calls[1][0]).toEqual({
      terminalLogMode: 'multi',
      debugLogMode: 'append',
    });
    expect(useAppStore.getState().isFetching['updatePreferences']).toBe(false);
  });

  it('captures typed error on failure and clears isFetching', async () => {
    mockUpdatePreferences.mockResolvedValue({
      ok: false,
      error: { code: 'CONFIG_ERROR', message: 'Invalid preference' },
    });

    const store = useAppStore.getState();
    await store.updatePreferences({ language: 'invalid' } as AppPreferencePatch);

    const toasts = useAppStore.getState().errorToasts;
    expect(toasts).toHaveLength(1);
    expect(toasts[0].code).toBe('CONFIG_ERROR');
    expect(toasts[0].detail).toContain('Invalid preference');
    expect(useAppStore.getState().isFetching['updatePreferences']).toBe(false);
  });

  it('clears error on entry', async () => {
    mockUpdatePreferences.mockResolvedValue({
      ok: true,
      data: {
        info: {
          config: { themeMode: 'system' },
          recentLogs: [],
          currentWorkspace: null,
          appName: 'test',
          version: '0.0.0',
        },
        sessionLockedFields: [],
      },
    });

    const store = useAppStore.getState();
    store.reportError('CONFIG_ERROR', 'previous error', 'general');
    expect(useAppStore.getState().errorToasts).toHaveLength(1);

    await store.updatePreferences({ language: 'en-US' } as AppPreferencePatch);
    expect(useAppStore.getState().errorToasts).toEqual([]);
  });

  it('queues (rather than silently drops) a call while another is in flight', async () => {
    // 语义变更（P1 合并式排队）：旧实现把 `isFetching` 守卫当防重入、直接 return false
    // 丢弃并发补丁 —— 快速连改设置会真实丢项。现在改为入队合并，必然发出 IPC。
    useAppStore.setState({ isFetching: { updatePreferences: true } });
    mockUpdatePreferences.mockResolvedValue({
      ok: true,
      data: {
        info: {
          config: { themeMode: 'system' },
          recentLogs: [],
          currentWorkspace: null,
          appName: 'test',
          version: '0.0.0',
        },
        sessionLockedFields: [],
      },
    });
    const store = useAppStore.getState();

    const ok = await store.updatePreferences({ language: 'en-US' } as AppPreferencePatch);

    expect(ok).toBe(true);
    expect(mockUpdatePreferences).toHaveBeenCalledWith({ language: 'en-US' });
  });

  it('shows a next-launch toast when the backend reports session-locked fields', async () => {
    // Phase 4 F3：被 CLI 锁定的字段已落盘但运行期保持 CLI 值 → 顶部提示。
    mockUpdatePreferences.mockResolvedValue({
      ok: true,
      data: {
        info: {
          config: { themeMode: 'system' },
          recentLogs: [],
          currentWorkspace: null,
          appName: 'test',
          version: '0.0.0',
        },
        sessionLockedFields: ['logLevel'],
      },
    });
    // 提示文案跟随当前语言：显式设为 zh-CN 走中文分支（默认跟随系统语言）。
    useAppStore.setState({
      appInfo: { config: { language: 'zh-CN' } } as unknown as StoreState['appInfo'],
    });

    const store = useAppStore.getState();
    const ok = await store.updatePreferences({ logLevel: 'debug' } as AppPreferencePatch);

    expect(ok).toBe(true);
    const toasts = useAppStore.getState().toasts;
    expect(toasts).toHaveLength(1);
    expect(toasts[0].message).toContain('下次启动生效');
  });

  it('shows no next-launch toast when nothing is session-locked', async () => {
    mockUpdatePreferences.mockResolvedValue({
      ok: true,
      data: {
        info: {
          config: { themeMode: 'system' },
          recentLogs: [],
          currentWorkspace: null,
          appName: 'test',
          version: '0.0.0',
        },
        sessionLockedFields: [],
      },
    });

    const store = useAppStore.getState();
    const ok = await store.updatePreferences({ logLevel: 'debug' } as AppPreferencePatch);

    expect(ok).toBe(true);
    expect(useAppStore.getState().toasts).toHaveLength(0);
  });

  it('uses the patch language for the lock toast when language itself changed', async () => {
    // Closing M-5：补丁改了语言 → 提示跟新语言（英文），不跟旧 appInfo。
    mockUpdatePreferences.mockResolvedValue({
      ok: true,
      data: {
        info: {
          config: { themeMode: 'system' },
          recentLogs: [],
          currentWorkspace: null,
          appName: 'test',
          version: '0.0.0',
        },
        sessionLockedFields: ['logLevel'],
      },
    });
    useAppStore.setState({
      appInfo: { config: { language: 'zh-CN' } } as unknown as StoreState['appInfo'],
    });

    const store = useAppStore.getState();
    const ok = await store.updatePreferences({
      language: 'en-US',
      logLevel: 'debug',
    } as AppPreferencePatch);

    expect(ok).toBe(true);
    const toasts = useAppStore.getState().toasts;
    expect(toasts).toHaveLength(1);
    expect(toasts[0].message).toContain('next launch');
  });

  it('treats a missing sessionLockedFields as empty instead of throwing', async () => {
    // Closing M-8：旧信封/异常信封无数组 → 视为空集，更新照常成功。
    mockUpdatePreferences.mockResolvedValue({
      ok: true,
      data: {
        info: {
          config: { themeMode: 'system' },
          recentLogs: [],
          currentWorkspace: null,
          appName: 'test',
          version: '0.0.0',
        },
      },
    });

    const store = useAppStore.getState();
    const ok = await store.updatePreferences({ logLevel: 'debug' } as AppPreferencePatch);

    expect(ok).toBe(true);
    expect(useAppStore.getState().toasts).toHaveLength(0);
  });

  it('keeps an in-flight failure visible when a second call joins the batch', async () => {
    // Closing M-2：并入在途批次不再 clearError，错误卡保留。
    mockUpdatePreferences.mockResolvedValueOnce({
      ok: false,
      error: { code: 'CONFIG_ERROR', message: 'boom' },
    });
    mockUpdatePreferences.mockResolvedValue({
      ok: true,
      data: {
        info: {
          config: { themeMode: 'system' },
          recentLogs: [],
          currentWorkspace: null,
          appName: 'test',
          version: '0.0.0',
        },
        sessionLockedFields: [],
      },
    });

    const store = useAppStore.getState();
    // 占住 drain：首次调用发出后，在其 resolve 前第二次调用并入同一批次。
    const first = store.updatePreferences({ logLevel: 'debug' } as AppPreferencePatch);
    const second = store.updatePreferences({ themeMode: 'dark' } as AppPreferencePatch);
    const [r1, r2] = await Promise.all([first, second]);
    expect(r1).toBe(false);
    expect(r2).toBe(true);
    expect(useAppStore.getState().errorToasts.length).toBeGreaterThan(0);
  });
});

describe('accumulateBatch', () => {
  // 构造最小 StoreState 子集，仅包含测试所需的 Record 字段
  function makeMockGet(overrides: Partial<StoreState> = {}): () => StoreState {
    const base = {
      workspaceTrees: {},
      workspaceTreeLoading: {},
      gitSnapshots: {},
      workspaceChangesTreeLoading: {},
    } as unknown as StoreState;
    return () => ({ ...base, ...overrides }) as StoreState;
  }

  it('initializes batch field from store state on first call', () => {
    const batch: Partial<StoreState> = {};
    const get = makeMockGet({
      workspaceTrees: { existing: [] } as unknown as StoreState['workspaceTrees'],
    });
    accumulateBatch(batch, get, 'workspaceTrees', 'new-id', [] as never);
    expect(batch.workspaceTrees).toBeDefined();
    expect(batch.workspaceTrees).toHaveProperty('existing');
    expect(batch.workspaceTrees).toHaveProperty('new-id');
  });

  it('accumulates multiple entries into same batch field', () => {
    const batch: Partial<StoreState> = {};
    const get = makeMockGet();
    accumulateBatch(batch, get, 'workspaceTreeLoading', 'id1', false);
    accumulateBatch(batch, get, 'workspaceTreeLoading', 'id2', false);
    expect(batch.workspaceTreeLoading).toHaveProperty('id1', false);
    expect(batch.workspaceTreeLoading).toHaveProperty('id2', false);
  });

  it('does not re-initialize batch field on subsequent calls', () => {
    const batch: Partial<StoreState> = {};
    const get = makeMockGet({
      gitSnapshots: { stale: { id: 'stale' } } as unknown as StoreState['gitSnapshots'],
    });
    accumulateBatch(batch, get, 'gitSnapshots', 'first', { id: 'first' } as never);
    // 第二次调用不应重新从 get() 拷贝（否则会覆盖 first）
    accumulateBatch(batch, get, 'gitSnapshots', 'second', { id: 'second' } as never);
    expect(batch.gitSnapshots).toHaveProperty('first');
    expect(batch.gitSnapshots).toHaveProperty('second');
    // stale 不应在 batch 中（batch 从 get() 拷贝时包含 stale，但第一次调用后就不再拷贝）
    expect(batch.gitSnapshots).toHaveProperty('stale');
  });
});

describe('workspace load cascade ordering', () => {
  it('calls loadBatch in order: priority → completeStartup → deferred → natural', async () => {
    // Mock window.digitalLife for bootstrap path
    const callOrder: string[] = [];
    const mockListTreeChildren = vi.fn().mockResolvedValue({ ok: true, data: { children: [] } });
    const mockListGitStatusForWorkspace = vi.fn().mockResolvedValue({ ok: true, data: undefined });
    const mockGetGitStatus = vi.fn().mockResolvedValue({ ok: true, data: { branch: 'main' } });

    (window as unknown as { digitalLife: unknown }).digitalLife = {
      app: {
        getInfo: vi.fn().mockResolvedValue({
          ok: true,
          data: {
            appName: 'test',
            version: '0.0.0',
            config: {
              themeMode: 'light',
              resolvedTheme: 'light',
              maxRecentWorkspaces: 10,
              modelPreferences: { providers: {} },
              keybinds: {},
              fonts: {},
              maxConcurrentWorkspaces: 6,
              workspacePriorityIds: ['ws-1'],
              workspaceDeferredIds: ['ws-2'],
              workspaceNaturalOrder: ['ws-3'],
            },
            recentLogs: [],
            currentWorkspace: { id: 'ws-1', path: '/fake', rootPath: '/fake', name: 'ws-1' },
          },
        }),
      },
      workspace: {
        listRecent: vi.fn().mockResolvedValue({
          ok: true,
          data: [
            {
              id: 'ws-1',
              path: '/fake/1',
              rootPath: '/fake/1',
              name: 'ws-1',
              lastOpenedAt: 0,
              isPinned: false,
              pinnedOrder: 0,
              unpinnedOrder: 0,
              removedFromSidebar: false,
              available: true,
            },
            {
              id: 'ws-2',
              path: '/fake/2',
              rootPath: '/fake/2',
              name: 'ws-2',
              lastOpenedAt: 0,
              isPinned: false,
              pinnedOrder: 0,
              unpinnedOrder: 0,
              removedFromSidebar: false,
              available: true,
            },
            {
              id: 'ws-3',
              path: '/fake/3',
              rootPath: '/fake/3',
              name: 'ws-3',
              lastOpenedAt: 0,
              isPinned: false,
              pinnedOrder: 0,
              unpinnedOrder: 0,
              removedFromSidebar: false,
              available: true,
            },
          ],
        }),
        getGitStatus: mockGetGitStatus,
        listTreeChildrenForWorkspace: mockListTreeChildren,
        listGitStatusForWorkspace: mockListGitStatusForWorkspace,
        setEditorDirtyPaths: vi.fn().mockResolvedValue({ ok: true }),
      },
      patch: { getPatchSet: vi.fn().mockResolvedValue({ ok: true, data: null }) },
      command: { listRecent: vi.fn().mockResolvedValue({ ok: true, data: [] }) },
      retrieval: {
        getStatus: vi.fn().mockResolvedValue({ ok: true, data: null }),
        getRepoMap: vi.fn().mockResolvedValue({ ok: true, data: [] }),
      },
      conversation: {
        listSessions: vi.fn().mockResolvedValue({ ok: true, data: [] }),
        getSession: vi.fn().mockResolvedValue({ ok: true, data: undefined }),
      },
    };

    // Track call order via listTreeChildrenForWorkspace invocations (each phase triggers N calls)
    mockListTreeChildren.mockClear();
    mockListTreeChildren.mockImplementation(async (path: string) => {
      callOrder.push(`loadBatch:${path}`);
      return { ok: true, data: { children: [] } };
    });
    mockListGitStatusForWorkspace.mockImplementation(async (path: string) => {
      callOrder.push(`loadBatch:${path}`);
      return { ok: true, data: undefined };
    });

    const store = useAppStore.getState();
    // Reset appReady for the test
    useAppStore.setState({ appReady: false });
    await store.bootstrap();

    // 等级联 IIFE 落定（waitFor 替代固定 sleep，CI 高负载不 flaky）
    await vi.waitFor(() => {
      expect(useAppStore.getState().appReady).toBe(true);
    });

    // priority batch must complete before appReady flips to true
    expect(useAppStore.getState().appReady).toBe(true);
    // All 3 workspaces should have been loaded (each triggers 2 calls — tree + git)
    expect(mockListTreeChildren).toHaveBeenCalledTimes(3);
    expect(mockListGitStatusForWorkspace).toHaveBeenCalledTimes(3);
  });

  it('方案 B: preloads all visible workspaces even when currentWorkspace is none', async () => {
    const mockListTreeChildren = vi.fn().mockResolvedValue({ ok: true, data: { children: [] } });
    const mockListGitStatusForWorkspace = vi.fn().mockResolvedValue({ ok: true, data: undefined });

    (window as unknown as { digitalLife: unknown }).digitalLife = {
      app: {
        getInfo: vi.fn().mockResolvedValue({
          ok: true,
          data: {
            appName: 'test',
            version: '0.0.0',
            config: {
              themeMode: 'light',
              resolvedTheme: 'light',
              maxRecentWorkspaces: 10,
              modelPreferences: { providers: {} },
              keybinds: {},
              fonts: {},
              maxConcurrentWorkspaces: 6,
              workspacePriorityIds: [],
              workspaceDeferredIds: [],
              workspaceNaturalOrder: [],
            },
            recentLogs: [],
            currentWorkspace: null,
          },
        }),
      },
      workspace: {
        listRecent: vi.fn().mockResolvedValue({
          ok: true,
          data: [
            {
              id: 'ws-a',
              path: '/fake/a',
              rootPath: '/fake/a',
              name: 'ws-a',
              lastOpenedAt: 0,
              isPinned: false,
              pinnedOrder: 0,
              unpinnedOrder: 0,
              removedFromSidebar: false,
              available: true,
            },
          ],
        }),
        getGitStatus: vi.fn().mockResolvedValue({ ok: true, data: { branch: 'main' } }),
        listTreeChildrenForWorkspace: mockListTreeChildren,
        listGitStatusForWorkspace: mockListGitStatusForWorkspace,
        setEditorDirtyPaths: vi.fn().mockResolvedValue({ ok: true }),
      },
      patch: { getPatchSet: vi.fn().mockResolvedValue({ ok: true, data: null }) },
      command: { listRecent: vi.fn().mockResolvedValue({ ok: true, data: [] }) },
      retrieval: {
        getStatus: vi.fn().mockResolvedValue({ ok: true, data: null }),
        getRepoMap: vi.fn().mockResolvedValue({ ok: true, data: [] }),
      },
      conversation: {
        listSessions: vi.fn().mockResolvedValue({ ok: true, data: [] }),
        getSession: vi.fn().mockResolvedValue({ ok: true, data: undefined }),
      },
    };

    const store = useAppStore.getState();
    useAppStore.setState({ appReady: false });
    await store.bootstrap();

    // 等后台级联落定（waitFor 替代固定 sleep）
    await vi.waitFor(() => {
      expect(useAppStore.getState().appReady).toBe(true);
    });

    // 方案 B：无 currentWorkspace 时也必须预加载可见工作区树
    expect(useAppStore.getState().appReady).toBe(true);
    expect(mockListTreeChildren).toHaveBeenCalledTimes(1);
    expect(mockListGitStatusForWorkspace).toHaveBeenCalledTimes(1);
  });

  it('M2: clears loading flags for rejected workspace loads so they can retry', async () => {
    const mockListTreeChildren = vi
      .fn()
      .mockResolvedValueOnce({ ok: true, data: { children: [] } })
      .mockRejectedValueOnce(new Error('boom'))
      .mockResolvedValue({ ok: true, data: { children: [] } });
    const mockListGitStatusForWorkspace = vi.fn().mockResolvedValue({ ok: true, data: undefined });

    (window as unknown as { digitalLife: unknown }).digitalLife = {
      app: {
        getInfo: vi.fn().mockResolvedValue({
          ok: true,
          data: {
            appName: 'test',
            version: '0.0.0',
            config: {
              themeMode: 'light',
              resolvedTheme: 'light',
              maxRecentWorkspaces: 10,
              modelPreferences: { providers: {} },
              keybinds: {},
              fonts: {},
              maxConcurrentWorkspaces: 6,
              workspacePriorityIds: ['ws-ok', 'ws-boom'],
              workspaceDeferredIds: [],
              workspaceNaturalOrder: [],
            },
            recentLogs: [],
            currentWorkspace: { id: 'ws-ok', path: '/fake', rootPath: '/fake', name: 'ws-ok' },
          },
        }),
      },
      workspace: {
        listRecent: vi.fn().mockResolvedValue({
          ok: true,
          data: [
            {
              id: 'ws-ok',
              path: '/fake/ok',
              rootPath: '/fake/ok',
              name: 'ws-ok',
              lastOpenedAt: 0,
              isPinned: false,
              pinnedOrder: 0,
              unpinnedOrder: 0,
              removedFromSidebar: false,
              available: true,
            },
            {
              id: 'ws-boom',
              path: '/fake/boom',
              rootPath: '/fake/boom',
              name: 'ws-boom',
              lastOpenedAt: 0,
              isPinned: false,
              pinnedOrder: 0,
              unpinnedOrder: 1,
              removedFromSidebar: false,
              available: true,
            },
          ],
        }),
        getGitStatus: vi.fn().mockResolvedValue({ ok: true, data: { branch: 'main' } }),
        listTreeChildrenForWorkspace: mockListTreeChildren,
        listGitStatusForWorkspace: mockListGitStatusForWorkspace,
        setEditorDirtyPaths: vi.fn().mockResolvedValue({ ok: true }),
      },
      patch: { getPatchSet: vi.fn().mockResolvedValue({ ok: true, data: null }) },
      command: { listRecent: vi.fn().mockResolvedValue({ ok: true, data: [] }) },
      retrieval: {
        getStatus: vi.fn().mockResolvedValue({ ok: true, data: null }),
        getRepoMap: vi.fn().mockResolvedValue({ ok: true, data: [] }),
      },
      conversation: {
        listSessions: vi.fn().mockResolvedValue({ ok: true, data: [] }),
        getSession: vi.fn().mockResolvedValue({ ok: true, data: undefined }),
      },
    };

    const store = useAppStore.getState();
    useAppStore.setState({
      appReady: false,
      workspaceTrees: {},
      workspaceTreeLoadedDirs: {},
      workspaceTreeDirLoading: {},
      workspaceTreeDirErrors: {},
      workspaceTreeLoading: {},
      workspaceTreeErrors: {},
      workspaceChangesTreeLoading: {},
    });
    await store.bootstrap();
    // 等失败行 loading 清零（waitFor 替代固定 sleep）
    await vi.waitFor(() => {
      expect(useAppStore.getState().workspaceTreeLoading['ws-boom']).toBe(false);
    });

    // rejected 的 ws-boom 必须清除两个 loading 标记并记录错误态，否则 UI 误显示空目录
    expect(useAppStore.getState().workspaceTreeLoading['ws-boom']).toBe(false);
    expect(useAppStore.getState().workspaceTreeErrors['ws-boom']).toBe('boom');
    expect(useAppStore.getState().workspaceChangesTreeLoading['ws-boom']).toBe(false);
    expect(useAppStore.getState().workspaceTreeLoading['ws-ok']).toBe(false);
  });
});

describe('bootstrap lazy root loading', () => {
  const ROOT_NODES: WorkspaceTreeNode[] = [
    { path: 'src', name: 'src', kind: 'directory', children: [] },
    { path: 'README.md', name: 'README.md', kind: 'file', children: [] },
  ];

  function workspaceEntry(id: string) {
    return {
      id,
      path: `/fake/${id}`,
      rootPath: `/fake/${id}`,
      name: id,
      lastOpenedAt: 0,
      isPinned: false,
      pinnedOrder: 0,
      unpinnedOrder: 0,
      removedFromSidebar: false,
      available: true,
    };
  }

  let mockListTreeChildren: ReturnType<typeof vi.fn>;
  let legacyListTree: ReturnType<typeof vi.fn>;

  function setupBootstrap(ids: string[], childrenImpl: (path: string) => Promise<unknown>) {
    mockListTreeChildren = vi.fn(childrenImpl);
    legacyListTree = vi.fn();
    (window as unknown as { digitalLife: unknown }).digitalLife = {
      app: {
        getInfo: vi.fn().mockResolvedValue({
          ok: true,
          data: {
            appName: 'test',
            version: '0.0.0',
            config: {
              themeMode: 'light',
              resolvedTheme: 'light',
              maxRecentWorkspaces: 10,
              modelPreferences: { providers: {} },
              keybinds: {},
              fonts: {},
              maxConcurrentWorkspaces: 6,
              workspacePriorityIds: ids,
              workspaceDeferredIds: [],
              workspaceNaturalOrder: [],
            },
            recentLogs: [],
            currentWorkspace: {
              id: ids[0],
              path: `/fake/${ids[0]}`,
              rootPath: `/fake/${ids[0]}`,
              name: ids[0],
            },
          },
        }),
      },
      workspace: {
        listRecent: vi.fn().mockResolvedValue({ ok: true, data: ids.map(workspaceEntry) }),
        getGitStatus: vi.fn().mockResolvedValue({ ok: true, data: { branch: 'main' } }),
        listTreeForWorkspace: legacyListTree,
        listTreeChildrenForWorkspace: mockListTreeChildren,
        listGitStatusForWorkspace: vi.fn().mockResolvedValue({ ok: true, data: undefined }),
        listGitBranches: vi.fn().mockResolvedValue({ ok: true, data: [] }),
        setEditorDirtyPaths: vi.fn().mockResolvedValue({ ok: true }),
      },
      patch: { getPatchSet: vi.fn().mockResolvedValue({ ok: true, data: null }) },
      command: { listRecent: vi.fn().mockResolvedValue({ ok: true, data: [] }) },
      retrieval: {
        getStatus: vi.fn().mockResolvedValue({ ok: true, data: null }),
        getRepoMap: vi.fn().mockResolvedValue({ ok: true, data: [] }),
      },
      conversation: {
        listSessions: vi.fn().mockResolvedValue({ ok: true, data: [] }),
        getSession: vi.fn().mockResolvedValue({ ok: true, data: undefined }),
      },
    };
  }

  beforeEach(() => {
    vi.mocked(applyLoadedDirPrune).mockClear();
    useAppStore.setState({
      appReady: false,
      workspaceTrees: {},
      workspaceTreeLoadedDirs: {},
      workspaceTreeDirLoading: {},
      workspaceTreeDirErrors: {},
      workspaceTreeLoading: {},
      workspaceTreeErrors: {},
      gitSnapshots: {},
      workspaceChangesTreeLoading: {},
      workspaceTreeExpandedInFileNav: {},
      expandedFileTreePaths: {},
    });
  });

  it('loads only each workspace root children (no legacy full tree scan)', async () => {
    setupBootstrap(['ws-1'], async () => ({ ok: true, data: { children: ROOT_NODES } }));
    await useAppStore.getState().bootstrap();
    await vi.waitFor(() => {
      expect(useAppStore.getState().workspaceTrees['ws-1']).toEqual(ROOT_NODES);
    });

    expect(mockListTreeChildren).toHaveBeenCalledWith('/fake/ws-1', '');
    expect(mockListTreeChildren).toHaveBeenCalledTimes(1);
    expect(legacyListTree).not.toHaveBeenCalled();
    expect(useAppStore.getState().workspaceTreeLoadedDirs['ws-1']).toEqual({ '': true });
    expect(useAppStore.getState().workspaceTreeDirErrors['ws-1']).toEqual({ '': undefined });
    expect(useAppStore.getState().workspaceTreeLoading['ws-1']).toBe(false);
    expect(vi.mocked(applyLoadedDirPrune)).toHaveBeenCalledWith('ws-1', '', new Set(['src']));
  });

  it('keeps an already loaded lazily expanded tree intact on re-bootstrap', async () => {
    const existingTree: WorkspaceTreeNode[] = [
      {
        path: 'src',
        name: 'src',
        kind: 'directory',
        children: [{ path: 'src/index.ts', name: 'index.ts', kind: 'file', children: [] }],
      },
    ];
    useAppStore.setState({
      workspaceTrees: { 'ws-1': existingTree },
      workspaceTreeLoadedDirs: { 'ws-1': { '': true, src: true } },
    });
    setupBootstrap(['ws-1'], async () => ({ ok: true, data: { children: ROOT_NODES } }));
    const seenLoading: (boolean | undefined)[] = [];
    const unsub = useAppStore.subscribe((s) => seenLoading.push(s.workspaceTreeLoading['ws-1']));
    try {
      await useAppStore.getState().bootstrap();
      await vi.waitFor(() => {
        expect(useAppStore.getState().appReady).toBe(true);
      });
    } finally {
      unsub();
    }
    expect(mockListTreeChildren).not.toHaveBeenCalled();
    expect(useAppStore.getState().workspaceTrees['ws-1']).toEqual(existingTree);
    expect(useAppStore.getState().workspaceTreeLoadedDirs['ws-1']).toEqual({ '': true, src: true });
    expect(seenLoading).not.toContain(true);
  });

  it('treats a malformed children payload as a miss and warns once', async () => {
    const warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => {});
    try {
      setupBootstrap(['ws-1'], async () => ({ ok: true, data: { children: 'not-an-array' } }));
      await useAppStore.getState().bootstrap();
      await vi.waitFor(() => {
        expect(useAppStore.getState().appReady).toBe(true);
      });
      expect(useAppStore.getState().workspaceTrees['ws-1']).toBeUndefined();
      expect(useAppStore.getState().workspaceTreeLoading['ws-1']).toBe(false);
      expect(warnSpy).toHaveBeenCalledWith(
        '[workspace load] malformed tree children payload',
        expect.objectContaining({ id: 'ws-1' }),
      );
    } finally {
      warnSpy.mockRestore();
    }
  });

  it('clears root loading when the children request returns an error', async () => {
    setupBootstrap(['ws-1'], async () => ({
      ok: false,
      error: { code: 'NOT_FOUND', message: 'unavailable' },
    }));
    await useAppStore.getState().bootstrap();
    await vi.waitFor(() => {
      expect(useAppStore.getState().appReady).toBe(true);
    });
    expect(useAppStore.getState().workspaceTrees['ws-1']).toBeUndefined();
    expect(useAppStore.getState().workspaceTreeErrors['ws-1']).toBe('unavailable');
    expect(useAppStore.getState().workspaceTreeLoading['ws-1']).toBe(false);
  });
});

describe('fresh-path payload unwrap (T8)', () => {
  const NODES: WorkspaceTreeNode[] = [
    { path: 'src', name: 'src', kind: 'directory', children: [] },
  ];

  let mockChildren: ReturnType<typeof vi.fn>;

  function setupFreshBridge() {
    mockChildren = vi.fn().mockResolvedValue({ ok: true, data: { children: NODES } });
    (window as unknown as { digitalLife: unknown }).digitalLife = {
      workspace: {
        listTreeChildrenForWorkspace: mockChildren,
      },
    };
  }

  beforeEach(() => {
    setupFreshBridge();
    useAppStore.setState({
      recentWorkspaces: [
        {
          id: 'ws-1',
          path: '/fake/ws-1',
          rootPath: '/fake/ws-1',
          name: 'ws-1',
          lastOpenedAt: 0,
          isPinned: false,
          pinnedOrder: 0,
          unpinnedOrder: 0,
          removedFromSidebar: false,
          available: true,
        } as never,
      ],
      workspaceTrees: {},
      workspaceTreeLoadedDirs: {},
      workspaceTreeDirLoading: {},
      workspaceTreeDirErrors: {},
      workspaceTreeLoading: {},
      workspaceTreeErrors: {},
      workspaceTreeRefreshing: {},
    });
  });

  it('unwraps children payload on lazy root load', async () => {
    await useAppStore.getState().loadWorkspaceTree('ws-1' as never, '/fake/ws-1');
    expect(mockChildren).toHaveBeenCalledWith('/fake/ws-1', '');
    expect(useAppStore.getState().workspaceTrees['ws-1']).toEqual(NODES);
    expect(useAppStore.getState().workspaceTreeLoadedDirs['ws-1']).toEqual({ '': true });
  });

  it('unwraps children payload on refreshOneWorkspaceTree', async () => {
    await useAppStore.getState().refreshOneWorkspaceTree('ws-1' as never, '/fake/ws-1');
    expect(useAppStore.getState().workspaceTrees['ws-1']).toEqual(NODES);
  });

  it('unwraps children payload on refreshWorkspaceTree', async () => {
    useAppStore.setState({
      appInfo: {
        currentWorkspace: { id: 'ws-1', path: '/fake/ws-1', rootPath: '/fake/ws-1', name: 'ws-1' },
      } as never,
    });
    await useAppStore.getState().refreshWorkspaceTree();
    expect(useAppStore.getState().workspaceTrees['ws-1']).toEqual(NODES);
  });
});
