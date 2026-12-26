import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { WorkspaceTreeNode } from '@adlo/kernel';
import { useAppStore } from '@stores/slicedStore';

const WS_ID = 'ws-lazy';
const WS_PATH = '/fake/lazy';

function workspaceEntry(id = WS_ID, path = WS_PATH) {
  return {
    id,
    path,
    rootPath: path,
    name: id,
    lastOpenedAt: 0,
    isPinned: false,
    pinnedOrder: 0,
    unpinnedOrder: 0,
    removedFromSidebar: false,
    available: true,
  };
}

const dir = (path: string, children: WorkspaceTreeNode[] = []): WorkspaceTreeNode => ({
  path,
  name: path.split('/').pop() ?? path,
  kind: 'directory',
  children,
});
const file = (path: string): WorkspaceTreeNode => ({
  path,
  name: path.split('/').pop() ?? path,
  kind: 'file',
  children: [],
});

function okChildren(children: WorkspaceTreeNode[]) {
  return { ok: true as const, data: { children } };
}

let mockChildren: ReturnType<typeof vi.fn>;
let legacyListTree: ReturnType<typeof vi.fn>;

function resetStore() {
  useAppStore.setState({
    recentWorkspaces: [workspaceEntry() as never],
    externalFileRoots: {},
    workspaceTrees: {},
    workspaceTreeLoadedDirs: {},
    workspaceTreeDirLoading: {},
    workspaceTreeDirErrors: {},
    workspaceTreeLoading: {},
    workspaceTreeErrors: {},
    workspaceTreeRefreshing: {},
    workspaceTreeExpandedInFileNav: {},
    expandedFileTreePaths: {},
    appInfo: undefined,
  });
}

beforeEach(() => {
  resetStore();
  mockChildren = vi.fn(async () => okChildren([]));
  legacyListTree = vi.fn();
  vi.stubGlobal('digitalLife', {
    workspace: {
      listTreeForWorkspace: legacyListTree,
      listTree: legacyListTree,
      listTreeChildrenForWorkspace: mockChildren,
    },
  });
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe('lazy workspace tree actions', () => {
  it('loads root children through the per-directory API without legacy full-tree calls', async () => {
    const root = [dir('docs'), file('AGENTS.md')];
    mockChildren.mockResolvedValueOnce(okChildren(root));

    await useAppStore.getState().loadWorkspaceTree(WS_ID as never, WS_PATH);

    expect(mockChildren).toHaveBeenCalledWith(WS_PATH, '');
    expect(legacyListTree).not.toHaveBeenCalled();
    const state = useAppStore.getState();
    expect(state.workspaceTrees[WS_ID]).toEqual(root);
    expect(state.workspaceTreeLoadedDirs[WS_ID]).toEqual({ '': true });
    expect(state.workspaceTreeLoading[WS_ID]).toBe(false);
    expect(state.workspaceTreeErrors[WS_ID]).toBeUndefined();
  });

  it('loads a directory once on expand, keeps children on collapse, and skips duplicate requests', async () => {
    useAppStore.setState({
      workspaceTrees: { [WS_ID]: [dir('docs')] },
      workspaceTreeLoadedDirs: { [WS_ID]: { '': true } },
    });
    mockChildren.mockResolvedValueOnce(okChildren([dir('docs/sub'), file('docs/a.md')]));

    useAppStore.getState().toggleFileTreePath(WS_ID, 'docs');
    await vi.waitFor(() => {
      expect(useAppStore.getState().workspaceTreeLoadedDirs[WS_ID]?.docs).toBe(true);
    });
    expect(mockChildren).toHaveBeenCalledWith(WS_PATH, 'docs');
    expect(mockChildren).toHaveBeenCalledTimes(1);
    expect(useAppStore.getState().workspaceTrees[WS_ID][0].children).toEqual([
      dir('docs/sub'),
      file('docs/a.md'),
    ]);

    useAppStore.getState().toggleFileTreePath(WS_ID, 'docs');
    useAppStore.getState().toggleFileTreePath(WS_ID, 'docs');
    await Promise.resolve();
    expect(mockChildren).toHaveBeenCalledTimes(1);
  });

  it('records loading and error per directory and retries on next expand', async () => {
    useAppStore.setState({
      workspaceTrees: { [WS_ID]: [dir('docs')] },
      workspaceTreeLoadedDirs: { [WS_ID]: { '': true } },
    });
    mockChildren.mockResolvedValueOnce({
      ok: false,
      error: { code: 'INVALID_INPUT', message: 'read failed' },
    });
    await useAppStore.getState().loadWorkspaceDir(WS_ID as never, WS_PATH, 'docs');
    expect(useAppStore.getState().workspaceTreeDirErrors[WS_ID]?.docs).toBe('read failed');
    expect(useAppStore.getState().workspaceTreeLoadedDirs[WS_ID]?.docs).toBeUndefined();
    expect(useAppStore.getState().workspaceTreeDirLoading[WS_ID]?.docs).toBe(false);

    mockChildren.mockResolvedValueOnce(okChildren([file('docs/ok.md')]));
    await useAppStore.getState().loadWorkspaceDir(WS_ID as never, WS_PATH, 'docs');
    expect(useAppStore.getState().workspaceTreeDirErrors[WS_ID]?.docs).toBeUndefined();
    expect(useAppStore.getState().workspaceTreeLoadedDirs[WS_ID]?.docs).toBe(true);
    expect(useAppStore.getState().workspaceTrees[WS_ID][0].children).toEqual([file('docs/ok.md')]);
  });

  it('exposes a pending directory loading flag while the request is in flight', async () => {
    useAppStore.setState({
      workspaceTrees: { [WS_ID]: [dir('docs')] },
      workspaceTreeLoadedDirs: { [WS_ID]: { '': true } },
    });
    let release!: (value: unknown) => void;
    mockChildren.mockReturnValueOnce(
      new Promise((resolve) => {
        release = resolve;
      }),
    );
    const pending = useAppStore.getState().loadWorkspaceDir(WS_ID as never, WS_PATH, 'docs');
    expect(useAppStore.getState().workspaceTreeDirLoading[WS_ID]?.docs).toBe(true);
    release(okChildren([file('docs/late.md')]));
    await pending;
    expect(useAppStore.getState().workspaceTreeDirLoading[WS_ID]?.docs).toBe(false);
    expect(useAppStore.getState().workspaceTrees[WS_ID][0].children).toEqual([
      file('docs/late.md'),
    ]);
  });

  it('restores persisted expanded directory chains when a workspace section expands', async () => {
    const calls: string[] = [];
    mockChildren.mockImplementation(async (_path: string, relativePath: string) => {
      calls.push(relativePath);
      if (relativePath === '') {
        return okChildren([dir('docs')]);
      }
      if (relativePath === 'docs') {
        return okChildren([dir('docs/sub'), file('docs/a.md')]);
      }
      return okChildren([file('docs/sub/b.txt')]);
    });
    useAppStore.setState({
      expandedFileTreePaths: {
        [WS_ID]: { expanded: { docs: true, 'docs/sub': true } },
      },
    });

    await useAppStore.getState().expandWorkspaceTreeInFileNav(WS_ID as never, WS_PATH);

    expect(calls).toEqual(['', 'docs', 'docs/sub']);
    const docs = useAppStore.getState().workspaceTrees[WS_ID][0];
    expect(docs.children.find((node) => node.path === 'docs/sub')?.children).toEqual([
      file('docs/sub/b.txt'),
    ]);
    expect(useAppStore.getState().workspaceTreeExpandedInFileNav[WS_ID]).toBe(true);
  });

  it('refresh reloads only root and already loaded directories', async () => {
    useAppStore.setState({
      workspaceTrees: { [WS_ID]: [dir('docs', [file('docs/old.md')]), dir('other')] },
      workspaceTreeLoadedDirs: { [WS_ID]: { '': true, docs: true } },
    });
    mockChildren.mockImplementation(async (_path: string, relativePath: string) => {
      if (relativePath === '') {
        return okChildren([dir('docs'), dir('other')]);
      }
      if (relativePath === 'docs') {
        return okChildren([file('docs/new.md')]);
      }
      return okChildren([]);
    });

    await useAppStore.getState().refreshOneWorkspaceTree(WS_ID as never, WS_PATH);

    expect(mockChildren.mock.calls.map((call) => call[1])).toEqual(['', 'docs']);
    const state = useAppStore.getState();
    expect(state.workspaceTreeLoadedDirs[WS_ID]).toEqual({ '': true, docs: true });
    expect(state.workspaceTrees[WS_ID][0].children).toEqual([file('docs/new.md')]);
    expect(legacyListTree).not.toHaveBeenCalled();
  });

  it('refreshing a parent directory preserves already loaded descendants of surviving child directories', async () => {
    useAppStore.setState({
      workspaceTrees: {
        [WS_ID]: [dir('src', [dir('src/deep', [file('src/deep/a.txt')])])],
      },
      workspaceTreeLoadedDirs: { [WS_ID]: { '': true, src: true, 'src/deep': true } },
    });
    mockChildren.mockImplementation(async (_path: string, relativePath: string) => {
      if (relativePath === 'src') {
        return okChildren([dir('src/deep'), file('src/new.txt')]);
      }
      return okChildren([]);
    });

    await useAppStore.getState().refreshWorkspaceTreeDirs(WS_ID as never, WS_PATH, ['src']);

    expect(mockChildren.mock.calls.map((call) => call[1])).toEqual(['src']);
    const state = useAppStore.getState();
    const src = state.workspaceTrees[WS_ID][0];
    expect(src.children.map((node) => node.name)).toEqual(['deep', 'new.txt']);
    expect(src.children[0].children).toEqual([file('src/deep/a.txt')]);
    expect(state.workspaceTreeLoadedDirs[WS_ID]).toEqual({
      '': true,
      src: true,
      'src/deep': true,
    });
  });

  it('refresh root preserves loaded descendants and drops loaded tracking for removed top-level directories', async () => {
    useAppStore.setState({
      workspaceTrees: {
        [WS_ID]: [dir('keep', [file('keep/a.txt')]), dir('gone', [file('gone/b.txt')])],
      },
      workspaceTreeLoadedDirs: { [WS_ID]: { '': true, keep: true, gone: true } },
    });
    mockChildren.mockImplementation(async (_path: string, relativePath: string) => {
      if (relativePath === '') {
        return okChildren([dir('keep'), file('root.txt')]);
      }
      return okChildren([]);
    });

    await useAppStore.getState().refreshWorkspaceTreeDirs(WS_ID as never, WS_PATH, ['']);

    const state = useAppStore.getState();
    expect(state.workspaceTrees[WS_ID].map((node) => node.name)).toEqual(['keep', 'root.txt']);
    expect(state.workspaceTrees[WS_ID][0].children).toEqual([file('keep/a.txt')]);
    expect(state.workspaceTreeLoadedDirs[WS_ID]).toEqual({ '': true, keep: true });
  });

  it('expand-all loads only each workspace root first layer even when deeper paths are persisted', async () => {
    useAppStore.setState({
      recentWorkspaces: [
        workspaceEntry('ws-a', '/fake/a'),
        workspaceEntry('ws-b', '/fake/b'),
      ] as never,
      expandedFileTreePaths: { 'ws-a': { expanded: { docs: true } } },
    });
    const calls: string[] = [];
    mockChildren.mockImplementation(async (path: string, relativePath: string) => {
      calls.push(`${path}#${relativePath}`);
      return okChildren([dir('docs')]);
    });

    await useAppStore.getState().expandAllWorkspaceTreesInFileNav();

    expect(calls).toEqual(['/fake/a#', '/fake/b#']);
    expect(useAppStore.getState().workspaceTreeExpandedInFileNav).toMatchObject({
      'ws-a': true,
      'ws-b': true,
    });
    expect(useAppStore.getState().workspaceTreeLoadedDirs['ws-a']).toEqual({ '': true });
  });

  it('single-workspace expand-all requests only the root first layer and collapse keeps the loaded cache', async () => {
    mockChildren.mockResolvedValueOnce(okChildren([dir('docs'), dir('src'), file('README.md')]));

    await useAppStore.getState().expandAllWorkspaceTreesInFileNav();

    expect(mockChildren.mock.calls.map((call) => call[1])).toEqual(['']);
    expect(useAppStore.getState().workspaceTreeExpandedInFileNav[WS_ID]).toBe(true);
    expect(useAppStore.getState().workspaceTrees[WS_ID].map((node) => node.name)).toEqual([
      'docs',
      'src',
      'README.md',
    ]);
    expect(useAppStore.getState().workspaceTreeLoadedDirs[WS_ID]).toEqual({ '': true });

    useAppStore.getState().collapseAllWorkspaceTreesInFileNav();
    expect(useAppStore.getState().workspaceTreeExpandedInFileNav).toEqual({});
    expect(useAppStore.getState().workspaceTrees[WS_ID].map((node) => node.name)).toEqual([
      'docs',
      'src',
      'README.md',
    ]);

    await useAppStore.getState().expandAllWorkspaceTreesInFileNav();
    expect(mockChildren).toHaveBeenCalledTimes(1);
    expect(useAppStore.getState().workspaceTreeExpandedInFileNav[WS_ID]).toBe(true);
  });

  it('uses directory-first ordering supplied by the backend for loaded children', async () => {
    useAppStore.setState({
      workspaceTrees: { [WS_ID]: [dir('docs')] },
      workspaceTreeLoadedDirs: { [WS_ID]: { '': true } },
    });
    mockChildren.mockResolvedValueOnce(okChildren([dir('docs/sub'), file('docs/a.md')]));
    await useAppStore.getState().loadWorkspaceDir(WS_ID as never, WS_PATH, 'docs');
    expect(
      useAppStore.getState().workspaceTrees[WS_ID][0].children.map((node) => node.name),
    ).toEqual(['sub', 'a.md']);
  });

  it('normalizes loading when the target directory disappears before the response lands', async () => {
    useAppStore.setState({
      workspaceTrees: { [WS_ID]: [dir('docs')] },
      workspaceTreeLoadedDirs: { [WS_ID]: { '': true } },
    });
    let release!: (value: unknown) => void;
    mockChildren.mockReturnValueOnce(
      new Promise((resolve) => {
        release = resolve;
      }),
    );
    const pending = useAppStore.getState().loadWorkspaceDir(WS_ID as never, WS_PATH, 'docs');
    useAppStore.setState({ workspaceTrees: { [WS_ID]: [file('replaced.txt')] } });
    release(okChildren([file('docs/lost.md')]));
    await pending;
    const state = useAppStore.getState();
    expect(state.workspaceTreeDirLoading[WS_ID]?.docs).toBe(false);
    expect(state.workspaceTreeLoadedDirs[WS_ID]?.docs).toBeUndefined();
    expect(state.workspaceTrees[WS_ID]).toEqual([file('replaced.txt')]);
  });

  it('ensureWorkspacePathLoaded loads only the ancestor chain in order and returns canonical case', async () => {
    mockChildren.mockImplementation(async (_path: string, relativePath: string) => {
      if (relativePath === '') {
        return okChildren([dir('Docs'), file('README.md')]);
      }
      if (relativePath === 'Docs') {
        return okChildren([dir('Docs/Guide'), file('Docs/a.md')]);
      }
      if (relativePath === 'Docs/Guide') {
        return okChildren([file('Docs/Guide/Intro.md')]);
      }
      return okChildren([]);
    });

    const canonical = await useAppStore
      .getState()
      .ensureWorkspacePathLoaded(WS_ID as never, WS_PATH, 'docs\\guide\\intro.md', 'file');

    expect(canonical).toBe('Docs/Guide/Intro.md');
    expect(mockChildren.mock.calls.map((call) => call[1])).toEqual(['', 'Docs', 'Docs/Guide']);
    expect(legacyListTree).not.toHaveBeenCalled();
    expect(useAppStore.getState().workspaceTreeLoadedDirs[WS_ID]).toEqual({
      '': true,
      Docs: true,
      'Docs/Guide': true,
    });

    // 已加载链再次定位不重复请求。
    const again = await useAppStore
      .getState()
      .ensureWorkspacePathLoaded(WS_ID as never, WS_PATH, 'DOCS/GUIDE/INTRO.MD', 'file');
    expect(again).toBe('Docs/Guide/Intro.md');
    expect(mockChildren).toHaveBeenCalledTimes(3);
  });

  it('ensureWorkspacePathLoaded checks kinds and returns null on missing or failed directories', async () => {
    useAppStore.setState({
      workspaceTrees: { [WS_ID]: [dir('docs'), file('README.md')] },
      workspaceTreeLoadedDirs: { [WS_ID]: { '': true } },
      workspaceTreeDirLoading: {},
      workspaceTreeDirErrors: {},
    });
    mockChildren.mockResolvedValueOnce(okChildren([file('docs/a.md')]));

    expect(
      await useAppStore
        .getState()
        .ensureWorkspacePathLoaded(WS_ID as never, WS_PATH, 'README.md', 'file'),
    ).toBe('README.md');
    expect(
      await useAppStore
        .getState()
        .ensureWorkspacePathLoaded(WS_ID as never, WS_PATH, 'README.md', 'directory'),
    ).toBeNull();
    expect(
      await useAppStore
        .getState()
        .ensureWorkspacePathLoaded(WS_ID as never, WS_PATH, 'docs', 'directory'),
    ).toBe('docs');
    expect(mockChildren).not.toHaveBeenCalled();
    expect(
      await useAppStore
        .getState()
        .ensureWorkspacePathLoaded(WS_ID as never, WS_PATH, 'docs/missing.md', 'any'),
    ).toBeNull();
    expect(mockChildren).toHaveBeenCalledWith(WS_PATH, 'docs');
    expect(
      await useAppStore
        .getState()
        .ensureWorkspacePathLoaded(WS_ID as never, WS_PATH, 'docs/a.md', 'directory'),
    ).toBeNull();

    mockChildren.mockResolvedValueOnce({
      ok: false,
      error: { code: 'INTERNAL_ERROR', message: 'denied' },
    });
    useAppStore.setState({
      workspaceTrees: { [WS_ID]: [dir('secret')] },
      workspaceTreeLoadedDirs: { [WS_ID]: { '': true } },
    });
    expect(
      await useAppStore
        .getState()
        .ensureWorkspacePathLoaded(WS_ID as never, WS_PATH, 'secret/file.txt', 'file'),
    ).toBeNull();
    expect(useAppStore.getState().workspaceTreeDirErrors[WS_ID]?.secret).toBe('denied');
  });

  it('expandFileTreePathChain lazily loads unloaded ancestor directories', async () => {
    const calls: string[] = [];
    mockChildren.mockImplementation(async (_path: string, relativePath: string) => {
      calls.push(relativePath);
      if (relativePath === 'docs') {
        return okChildren([dir('docs/guide'), file('docs/a.md')]);
      }
      if (relativePath === 'docs/guide') {
        return okChildren([file('docs/guide/b.md')]);
      }
      return okChildren([]);
    });
    useAppStore.setState({
      workspaceTrees: { [WS_ID]: [dir('docs')] },
      workspaceTreeLoadedDirs: { [WS_ID]: { '': true } },
    });

    const result = useAppStore.getState().expandFileTreePathChain(WS_ID, 'docs/guide/b.md');

    expect(result.blocked).toEqual([]);
    await vi.waitFor(() => {
      expect(useAppStore.getState().workspaceTreeLoadedDirs[WS_ID]?.['docs/guide']).toBe(true);
    });
    expect(calls).toEqual(['docs', 'docs/guide']);
    expect(useAppStore.getState().workspaceTrees[WS_ID][0].children[0].children).toEqual([
      file('docs/guide/b.md'),
    ]);
    expect(useAppStore.getState().expandedFileTreePaths[WS_ID]?.expanded).toMatchObject({
      docs: true,
      'docs/guide': true,
    });
  });

  it('setFileTreePathExpanded(true) lazily loads the directory children', async () => {
    const calls: string[] = [];
    mockChildren.mockImplementation(async (_path: string, relativePath: string) => {
      calls.push(relativePath);
      if (relativePath === 'docs') {
        return okChildren([file('docs/a.md')]);
      }
      return okChildren([]);
    });
    useAppStore.setState({
      workspaceTrees: { [WS_ID]: [dir('docs')] },
      workspaceTreeLoadedDirs: { [WS_ID]: { '': true } },
    });

    useAppStore.getState().setFileTreePathExpanded(WS_ID, 'docs', true);

    await vi.waitFor(() => {
      expect(useAppStore.getState().workspaceTreeLoadedDirs[WS_ID]?.docs).toBe(true);
    });
    expect(calls).toEqual(['docs']);
    expect(useAppStore.getState().workspaceTrees[WS_ID][0].children).toEqual([file('docs/a.md')]);
  });

  it('cleans lazy state when a workspace is removed', () => {
    useAppStore.setState({
      workspaceTrees: { [WS_ID]: [dir('docs')] },
      workspaceTreeLoadedDirs: { [WS_ID]: { '': true } },
      workspaceTreeDirLoading: { [WS_ID]: { docs: true } },
      workspaceTreeDirErrors: { [WS_ID]: { docs: 'err' } },
      workspaceTreeLoading: { [WS_ID]: false },
      workspaceTreeErrors: { [WS_ID]: undefined },
    });

    useAppStore.getState().cleanupRemovedWorkspaceTree(WS_ID as never);

    const state = useAppStore.getState();
    expect(state.workspaceTrees[WS_ID]).toBeUndefined();
    expect(state.workspaceTreeLoadedDirs[WS_ID]).toBeUndefined();
    expect(state.workspaceTreeDirLoading[WS_ID]).toBeUndefined();
    expect(state.workspaceTreeDirErrors[WS_ID]).toBeUndefined();
  });
});
