import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest';
import type { WorkspaceTreeNode } from '@adlo/kernel';
import { createStore } from 'zustand';
import {
  createEditorActions,
  handleExternalBatch,
  resetWorkspaceTreeFollowStateForTest,
} from '../editorActions';
import { clearWorkspaceCaches, dropPendingEditorText, nextFileGen } from '../../shared';
import { setPendingChangePreviewPath } from '../../cacheHelpers';

function makeStore(overrides: Record<string, unknown> = {}) {
  let actionsRef: ReturnType<typeof createEditorActions> | undefined;
  const reportError = vi.fn(() => 'toast-id');
  const showToast = vi.fn(() => 'toast-id');
  const refreshGitSnapshot = vi.fn(async () => {});
  const refreshOneWorkspaceTree = vi.fn(async () => {});
  const refreshWorkspaceTreeDirs = vi.fn(async () => {});
  const refreshAllWorkspaceTrees = vi.fn(async () => {});
  const pushFileConflictNotice = vi.fn(() => 'notice-1');
  const dismissFileOpNotice = vi.fn();
  const store = createStore<Record<string, unknown>>((set, get) => {
    const actions = createEditorActions(set as never, () => get() as never);
    actionsRef = actions;
    return {
      appInfo: { currentWorkspace: { id: 'ws-1', path: '/repo' } },
      recentWorkspaces: [{ id: 'ws-1', path: '/repo' }],
      selectedFilePath: 'note.txt',
      selectedFileWorkspaceId: 'ws-1',
      fileContent: 'v1\n',
      fileLastModifiedAt: 1,
      fileMedia: null,
      fileMediaLoading: false,
      fileOpenError: null,
      outline: [],
      dirtyEditorPaths: [],
      externalFileChange: undefined,
      fileOpNotices: [],
      openTabs: [],
      errorToasts: [],
      reportError,
      showToast,
      refreshGitSnapshot,
      fetchGitStatus: vi.fn(async () => {}),
      refreshOneWorkspaceTree,
      refreshWorkspaceTreeDirs,
      refreshAllWorkspaceTrees,
      workspaceTrees: { 'ws-1': [] },
      workspaceTreeLoadedDirs: { 'ws-1': { '': true } },
      workspaceChangesExpanded: { 'ws-1': true },
      gitSnapshots: {},
      pushFileConflictNotice,
      dismissFileOpNotice,
      clearErrorToasts: vi.fn(),
      ...overrides,
      ...actions,
    } as unknown as Record<string, unknown>;
  });
  return {
    store,
    reportError,
    showToast,
    refreshGitSnapshot,
    refreshOneWorkspaceTree,
    refreshWorkspaceTreeDirs,
    refreshAllWorkspaceTrees,
    pushFileConflictNotice,
    dismissFileOpNotice,
    flushWorkspaceTreeFollow: () => {
      actionsRef?.flushWorkspaceTreeFollow();
    },
  };
}

function bridge() {
  return (
    window as unknown as {
      digitalLife: {
        workspace: {
          updateFileContent: ReturnType<typeof vi.fn>;
          readFile: ReturnType<typeof vi.fn>;
          setEditorDirtyPaths: ReturnType<typeof vi.fn>;
          getChangePreviewForWorkspace: ReturnType<typeof vi.fn>;
        };
      };
    }
  ).digitalLife.workspace;
}

/** 额外桥接替身（保持强类型引用，避免类型擦除式断言 —— check-no-new-any）。 */
const readFileForWorkspaceMock = vi.fn();
const mediaSourceMock = vi.fn();

describe('saveFile', () => {
  beforeEach(() => {
    clearWorkspaceCaches('ws-1');
    dropPendingEditorText('ws-1');
    vi.stubGlobal('digitalLife', {
      workspace: {
        updateFileContent: vi.fn(),
        readFile: vi.fn(),
        setEditorDirtyPaths: vi.fn(async () => ({ ok: true, data: true })),
        getChangePreviewForWorkspace: vi.fn(async () => ({
          ok: true,
          data: {
            path: 'note.txt',
            status: 'modified',
            changeKind: 'modified',
            baseExists: true,
            currentExists: true,
            baseContent: 'v1\n',
            currentContent: 'v2\n',
          },
        })),
      },
    });
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('无待存内容即 no-op（不调桥）', async () => {
    const { store } = makeStore();
    const ok = await (
      store.getState() as unknown as { saveFile: () => Promise<boolean> }
    ).saveFile();
    expect(ok).toBe(true);
    expect(bridge().updateFileContent).not.toHaveBeenCalled();
  });

  it('有草稿即落盘并清灰点、更新基线', async () => {
    const { store } = makeStore();
    const state = store.getState() as unknown as {
      noteEditorText: (p: string, t: string) => void;
      saveFile: () => Promise<boolean>;
    };
    state.noteEditorText('note.txt', 'v2\n');
    bridge().updateFileContent.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v2\n', lastModifiedAt: 2 },
    });
    const ok = await state.saveFile();
    expect(ok).toBe(true);
    expect(bridge().updateFileContent).toHaveBeenCalledWith('note.txt', 'v2\n', undefined);
    const after = store.getState() as unknown as {
      fileContent: string;
      dirtyEditorPaths: string[];
      fileLastModifiedAt: number;
    };
    expect(after.fileContent).toBe('v2\n');
    expect(after.dirtyEditorPaths).toEqual([]);
    expect(after.fileLastModifiedAt).toBe(2);
  });

  it('脏而无暂存：不清盘、只清过期标记（防旧基线回写）', async () => {
    const { store } = makeStore();
    store.setState({ dirtyEditorPaths: ['ws-1:note.txt'] });
    const state = store.getState() as unknown as { saveFile: () => Promise<boolean> };
    const ok = await state.saveFile();
    expect(ok).toBe(true);
    expect(bridge().updateFileContent).not.toHaveBeenCalled();
    expect(
      (store.getState() as unknown as { dirtyEditorPaths: string[] }).dirtyEditorPaths,
    ).toEqual([]);
  });

  it('跨工作区保存：刷新目标工作区快照并按预览归属工作区重开 diff', async () => {
    const { store, refreshGitSnapshot } = makeStore({
      recentWorkspaces: [
        { id: 'ws-1', path: '/repo' },
        { id: 'ws-2', path: '/repo2', rootPath: '/repo2' },
      ],
    });
    store.setState({
      selectedChangePreviewPath: 'note.txt',
      selectedChangePreviewWorkspaceId: 'ws-2',
      selectedChangePreviewWorkspacePath: '/repo2',
      changePreview: {
        path: 'note.txt',
        baseContent: 'v1\n',
        currentContent: 'v2\n',
      } as never,
    });
    const state = store.getState() as {
      noteEditorText: (path: string, text: string, ws?: string) => void;
      saveFile: (
        path: string,
        wsPath?: string,
        options?: { workspaceId?: string },
      ) => Promise<boolean>;
    };
    state.noteEditorText('note.txt', 'v2\n', 'ws-2');
    bridge().updateFileContent.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v2\n', lastModifiedAt: 2 },
    });

    const ok = await state.saveFile('note.txt', '/repo2', { workspaceId: 'ws-2' });
    expect(ok).toBe(true);
    expect(refreshGitSnapshot).toHaveBeenCalledWith('ws-2', '/repo2', { silent: true });
    expect(bridge().getChangePreviewForWorkspace).toHaveBeenCalledWith('/repo2', 'note.txt');
  });

  it('保存当前工作区同名文件时不重开其它工作区的预览', async () => {
    const { store } = makeStore({
      recentWorkspaces: [
        { id: 'ws-1', path: '/repo' },
        { id: 'ws-2', path: '/repo2', rootPath: '/repo2' },
      ],
    });
    store.setState({
      selectedChangePreviewPath: 'note.txt',
      selectedChangePreviewWorkspaceId: 'ws-2',
      selectedChangePreviewWorkspacePath: '/repo2',
      changePreview: { path: 'note.txt' } as never,
    });
    const state = store.getState() as {
      noteEditorText: (path: string, text: string, ws?: string) => void;
      saveFile: (path?: string, wsPath?: string) => Promise<boolean>;
    };
    state.noteEditorText('note.txt', 'v2\n', 'ws-1');
    bridge().updateFileContent.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v2\n', lastModifiedAt: 2 },
    });

    const ok = await state.saveFile();
    expect(ok).toBe(true);
    expect(bridge().getChangePreviewForWorkspace).not.toHaveBeenCalled();
    const after = store.getState();
    expect(after.selectedChangePreviewWorkspaceId).toBe('ws-2');
    expect(after.selectedChangePreviewWorkspacePath).toBe('/repo2');
  });

  it('失败返回 false 并上报（草稿保留）', async () => {
    const { store, reportError } = makeStore();
    const state = store.getState() as unknown as {
      noteEditorText: (p: string, t: string) => void;
      saveFile: () => Promise<boolean>;
    };
    state.noteEditorText('note.txt', 'v2\n');
    bridge().updateFileContent.mockResolvedValue({
      ok: false,
      error: { code: 'IO_ERROR', message: 'disk gone' },
    });
    const ok = await state.saveFile();
    expect(ok).toBe(false);
    expect(reportError).toHaveBeenCalledTimes(1);
  });
});

describe('reconcileSelectedFile', () => {
  beforeEach(() => {
    clearWorkspaceCaches('ws-1');
    dropPendingEditorText('ws-1');
    vi.stubGlobal('digitalLife', {
      workspace: {
        updateFileContent: vi.fn(),
        readFile: vi.fn(),
        setEditorDirtyPaths: vi.fn(async () => ({ ok: true, data: true })),
      },
    });
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('磁盘内容变了就更新基线（绕过缓存）', async () => {
    const { store } = makeStore();
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v9\n', lastModifiedAt: 9 },
    });
    await (
      store.getState() as unknown as { reconcileSelectedFile: () => Promise<void> }
    ).reconcileSelectedFile();
    expect(bridge().readFile).toHaveBeenCalledWith('note.txt');
    expect((store.getState() as unknown as { fileContent: string }).fileContent).toBe('v9\n');
  });

  it('内容变新且变更面板正预览该文件：重拍 diff', async () => {
    const { store } = makeStore();
    const openChangePreview = vi.fn(async () => {});
    store.setState({
      selectedChangePreviewPath: 'note.txt',
      selectedChangePreviewWorkspaceId: 'ws-1',
      openChangePreview,
    });
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v-new\n', lastModifiedAt: 9 },
    });
    await (
      store.getState() as unknown as { reconcileSelectedFile: () => Promise<void> }
    ).reconcileSelectedFile();
    expect(openChangePreview).toHaveBeenCalledWith('note.txt');
  });

  it('变更面板没在看该文件：不重拍 diff', async () => {
    const { store } = makeStore();
    const openChangePreview = vi.fn(async () => {});
    store.setState({ selectedChangePreviewPath: 'other.txt', openChangePreview });
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v-new\n', lastModifiedAt: 9 },
    });
    await (
      store.getState() as unknown as { reconcileSelectedFile: () => Promise<void> }
    ).reconcileSelectedFile();
    expect(openChangePreview).not.toHaveBeenCalled();
  });

  it('文件消失且干净则清为空白内容', async () => {
    const { store } = makeStore();
    bridge().readFile.mockResolvedValue({
      ok: false,
      error: { code: 'NOT_FOUND', message: 'gone' },
    });
    await (
      store.getState() as unknown as { reconcileSelectedFile: () => Promise<void> }
    ).reconcileSelectedFile();
    const after = store.getState() as unknown as {
      fileContent: string | undefined;
      fileOpenError: { code: string } | null;
    };
    expect(after.fileContent).toBeUndefined();
    expect(after.fileOpenError?.code).toBe('NOT_FOUND');
  });
});

describe('reconcileSelectedFileAfterWorkspaceSwitch（事项5）', () => {
  beforeEach(() => {
    clearWorkspaceCaches('ws-1');
    dropPendingEditorText('ws-1');
    vi.stubGlobal('digitalLife', {
      workspace: {
        updateFileContent: vi.fn(),
        readFile: vi.fn(),
        setEditorDirtyPaths: vi.fn(async () => ({ ok: true, data: true })),
      },
    });
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  function seedSwitch(
    store: ReturnType<typeof makeStore>['store'],
    opts: {
      currentId: string;
      currentPath: string;
      selectedWsId: string | undefined;
      listed: { id: string; path: string }[];
    },
  ) {
    store.setState({
      appInfo: { currentWorkspace: { id: opts.currentId, path: opts.currentPath } },
      selectedFileWorkspaceId: opts.selectedWsId,
      recentWorkspaces: opts.listed.map((w) => ({
        ...w,
        removedFromSidebar: false,
        available: true,
      })),
    });
  }

  function switchAction(store: ReturnType<typeof makeStore>['store']) {
    return store.getState() as unknown as {
      reconcileSelectedFileAfterWorkspaceSwitch: () => Promise<void>;
    };
  }

  it('源工作区已移除 + 新上下文无此文件 → 清空为空（无错误卡）', async () => {
    const { store } = makeStore();
    seedSwitch(store, {
      currentId: 'ws-new',
      currentPath: '/new',
      selectedWsId: 'ws-old',
      listed: [{ id: 'ws-new', path: '/new' }],
    });
    bridge().readFile.mockResolvedValue({
      ok: false,
      error: { code: 'NOT_FOUND', message: 'gone' },
    });
    await switchAction(store).reconcileSelectedFileAfterWorkspaceSwitch();
    const after = store.getState() as unknown as {
      selectedFilePath?: string;
      fileContent?: string;
      fileOpenError: null;
    };
    expect(bridge().readFile).toHaveBeenCalledWith('note.txt');
    expect(after.selectedFilePath).toBeUndefined();
    expect(after.fileContent).toBeUndefined();
    expect(after.fileOpenError).toBeNull();
  });

  it('源工作区已移除 + 新上下文有此文件 → 内容更新并归属新工作区', async () => {
    const { store } = makeStore();
    seedSwitch(store, {
      currentId: 'ws-new',
      currentPath: '/new',
      selectedWsId: 'ws-old',
      listed: [{ id: 'ws-new', path: '/new' }],
    });
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v-new\n', lastModifiedAt: 9 },
    });
    await switchAction(store).reconcileSelectedFileAfterWorkspaceSwitch();
    const after = store.getState() as unknown as {
      selectedFilePath?: string;
      selectedFileWorkspaceId?: string;
      fileContent?: string;
    };
    expect(after.selectedFilePath).toBe('note.txt');
    expect(after.selectedFileWorkspaceId).toBe('ws-new');
    expect(after.fileContent).toBe('v-new\n');
  });

  it('有未存草稿 → 保持不动（不读盘）', async () => {
    const { store } = makeStore();
    seedSwitch(store, {
      currentId: 'ws-new',
      currentPath: '/new',
      selectedWsId: 'ws-old',
      listed: [{ id: 'ws-new', path: '/new' }],
    });
    (
      store.getState() as unknown as {
        noteEditorText: (p: string, t: string, ws?: string) => void;
      }
    ).noteEditorText('note.txt', 'v2\n', 'ws-old');
    store.setState({ dirtyEditorPaths: ['ws-old:note.txt'] });
    await switchAction(store).reconcileSelectedFileAfterWorkspaceSwitch();
    expect(bridge().readFile).not.toHaveBeenCalled();
    expect((store.getState() as unknown as { fileContent: string }).fileContent).toBe('v1\n');
  });

  it('源仍在侧栏 → 走常规对账（读盘保鲜，不断选中）', async () => {
    const { store } = makeStore();
    store.setState({
      selectedFileWorkspaceId: 'ws-1',
      recentWorkspaces: [{ id: 'ws-1', path: '/repo', removedFromSidebar: false, available: true }],
    });
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v1\n', lastModifiedAt: 1 },
    });
    await switchAction(store).reconcileSelectedFileAfterWorkspaceSwitch();
    expect(bridge().readFile).toHaveBeenCalledWith('note.txt');
    expect((store.getState() as unknown as { selectedFilePath: string }).selectedFilePath).toBe(
      'note.txt',
    );
  });

  it('归属新工作区时不写 lastFile（P4-R1-F6：巧合重名不污染重启恢复）', async () => {
    const { store } = makeStore();
    seedSwitch(store, {
      currentId: 'ws-new',
      currentPath: '/new',
      selectedWsId: 'ws-old',
      listed: [{ id: 'ws-new', path: '/new' }],
    });
    store.setState({ lastOpenedFile: { workspaceId: 'ws-old', relativePath: 'note.txt' } });
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v-new\n', lastModifiedAt: 9 },
    });
    await switchAction(store).reconcileSelectedFileAfterWorkspaceSwitch();
    expect((store.getState() as unknown as { lastOpenedFile: unknown }).lastOpenedFile).toEqual({
      workspaceId: 'ws-old',
      relativePath: 'note.txt',
    });
  });

  it('选中无归属 → 不动（P4-R1-F7：不猜家园）', async () => {
    const { store } = makeStore();
    store.setState({
      appInfo: { currentWorkspace: { id: 'ws-new', path: '/new' } },
      selectedFileWorkspaceId: undefined,
      recentWorkspaces: [
        { id: 'ws-new', path: '/new', removedFromSidebar: false, available: true },
      ],
    });
    await switchAction(store).reconcileSelectedFileAfterWorkspaceSwitch();
    expect(bridge().readFile).not.toHaveBeenCalled();
    expect((store.getState() as unknown as { selectedFilePath: string }).selectedFilePath).toBe(
      'note.txt',
    );
  });
});

describe('prefetchChangePreviewForWorkspace（事项4 hover 预取）', () => {
  beforeEach(() => {
    setPendingChangePreviewPath(undefined);
    vi.stubGlobal('digitalLife', {
      workspace: {
        getChangePreviewForWorkspace: vi.fn(),
        setEditorDirtyPaths: vi.fn(async () => ({ ok: true, data: true })),
      },
    });
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    setPendingChangePreviewPath(undefined);
  });

  function prefetchBridge() {
    return (
      window as unknown as {
        digitalLife: {
          workspace: { getChangePreviewForWorkspace: ReturnType<typeof vi.fn> };
        };
      }
    ).digitalLife.workspace.getChangePreviewForWorkspace;
  }

  function seedWorkspace(store: ReturnType<typeof makeStore>['store']) {
    store.setState({
      recentWorkspaces: [{ id: 'ws-1', path: '/repo', removedFromSidebar: false, available: true }],
    });
  }

  function prefetchAction(store: ReturnType<typeof makeStore>['store']) {
    return store.getState() as unknown as {
      prefetchChangePreviewForWorkspace: (
        workspacePath: string,
        relativePath: string,
      ) => Promise<void>;
    };
  }

  function previewData(path: string): Record<string, unknown> {
    return {
      path,
      changeKind: 'modified',
      status: 'modified',
      baseExists: true,
      currentExists: true,
      baseContent: 'base\n',
      currentContent: 'current\n',
    };
  }

  it('未缓存 → 拉取并写缓存，重复调用不再调桥', async () => {
    const { store } = makeStore();
    seedWorkspace(store);
    const rel = `hover-${Date.now()}.md`;
    prefetchBridge().mockResolvedValue({ ok: true, data: previewData(rel) });
    await prefetchAction(store).prefetchChangePreviewForWorkspace('/repo', rel);
    await prefetchAction(store).prefetchChangePreviewForWorkspace('/repo', rel);
    expect(prefetchBridge()).toHaveBeenCalledTimes(1);
    expect(prefetchBridge()).toHaveBeenCalledWith('/repo', rel);
  });

  it('加载中 → 不调桥', async () => {
    const { store } = makeStore();
    seedWorkspace(store);
    store.setState({ changePreviewLoading: true });
    await prefetchAction(store).prefetchChangePreviewForWorkspace('/repo', 'any.md');
    expect(prefetchBridge()).not.toHaveBeenCalled();
  });

  it('用户请求在途（pending）→ 不调桥', async () => {
    const { store } = makeStore();
    seedWorkspace(store);
    setPendingChangePreviewPath('other.md');
    await prefetchAction(store).prefetchChangePreviewForWorkspace('/repo', 'any.md');
    expect(prefetchBridge()).not.toHaveBeenCalled();
  });

  it('拉取失败 → 不抛错、不写缓存（下次仍会重试）', async () => {
    const { store } = makeStore();
    seedWorkspace(store);
    const rel = `hover-fail-${Date.now()}.md`;
    prefetchBridge().mockResolvedValue({
      ok: false,
      error: { code: 'NOT_FOUND', message: 'gone' },
    });
    await expect(
      prefetchAction(store).prefetchChangePreviewForWorkspace('/repo', rel),
    ).resolves.toBeUndefined();
    prefetchBridge().mockResolvedValue({ ok: true, data: previewData(rel) });
    await prefetchAction(store).prefetchChangePreviewForWorkspace('/repo', rel);
    expect(prefetchBridge()).toHaveBeenCalledTimes(2);
  });

  it('同一时刻只允许一个 hover 预取在途', async () => {
    const { store } = makeStore();
    seedWorkspace(store);
    let resolveFirst: ((value: unknown) => void) | undefined;
    prefetchBridge().mockReturnValue(
      new Promise((resolve) => {
        resolveFirst = resolve;
      }),
    );
    const first = prefetchAction(store).prefetchChangePreviewForWorkspace('/repo', 'a.md');
    const second = prefetchAction(store).prefetchChangePreviewForWorkspace('/repo', 'b.md');
    expect(prefetchBridge()).toHaveBeenCalledTimes(1);
    resolveFirst?.({ ok: true, data: previewData('a.md') });
    await first;
    await second;
  });

  it('重型预览不入缓存（P4-R1-F11）', async () => {
    const { store } = makeStore();
    seedWorkspace(store);
    const rel = `hover-heavy-${Date.now()}.md`;
    const big = 'x'.repeat(1024 * 1024 + 1);
    prefetchBridge().mockResolvedValue({
      ok: true,
      data: { ...previewData(rel), baseContent: big, currentContent: big },
    });
    await prefetchAction(store).prefetchChangePreviewForWorkspace('/repo', rel);
    await prefetchAction(store).prefetchChangePreviewForWorkspace('/repo', rel);
    expect(prefetchBridge()).toHaveBeenCalledTimes(2);
  });
});

describe('markExternalFileChange 方案A 跟手', () => {
  beforeEach(() => {
    clearWorkspaceCaches('ws-1');
    dropPendingEditorText('ws-1');
    vi.useFakeTimers();
    vi.stubGlobal('digitalLife', {
      workspace: {
        updateFileContent: vi.fn(),
        readFile: vi.fn(),
        setEditorDirtyPaths: vi.fn(async () => ({ ok: true, data: true })),
      },
    });
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('干净文件外部变更：防抖后自动重读（静默无 toast，P4 F7）', async () => {
    const { store, showToast, refreshGitSnapshot } = makeStore();
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v-ext\n', lastModifiedAt: 2 },
    });
    (
      store.getState() as unknown as {
        markExternalFileChange: (e: { path: string; lastModifiedAt: number }) => void;
      }
    ).markExternalFileChange({ path: 'note.txt', lastModifiedAt: 2 });
    expect(bridge().readFile).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(500);
    expect(bridge().readFile).toHaveBeenCalledWith('note.txt');
    expect((store.getState() as unknown as { fileContent: string }).fileContent).toBe('v-ext\n');
    expect(showToast).not.toHaveBeenCalled();
    expect(refreshGitSnapshot).toHaveBeenCalledWith('ws-1', '/repo', { silent: true });
  });

  it('脏文件外部变更：提示一次但不覆盖草稿（P4 F7）', async () => {
    const { store, showToast } = makeStore();
    (
      store.getState() as unknown as {
        noteEditorText: (p: string, t: string, ws?: string) => void;
      }
    ).noteEditorText('note.txt', 'v2\n', 'ws-1');
    store.setState({ dirtyEditorPaths: ['ws-1:note.txt'] });
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v-ext\n', lastModifiedAt: 2 },
    });
    (
      store.getState() as unknown as {
        markExternalFileChange: (e: { path: string; lastModifiedAt: number }) => void;
      }
    ).markExternalFileChange({ path: 'note.txt', lastModifiedAt: 2 });
    await vi.advanceTimersByTimeAsync(500);
    expect(showToast).toHaveBeenCalledTimes(1);
    expect(showToast).toHaveBeenCalledWith(expect.any(String), 'warning');
    expect((store.getState() as unknown as { fileContent: string }).fileContent).toBe('v1\n');
    expect(
      (store.getState() as unknown as { externalFileChange: { path: string } | undefined })
        .externalFileChange?.path,
    ).toBe('note.txt');
  });

  it('外部变更不打灰点（脏点只属于用户输入，防自动保存回写覆盖）', async () => {
    const { store } = makeStore();
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v-ext\n', lastModifiedAt: 2 },
    });
    (
      store.getState() as unknown as {
        markExternalFileChange: (e: { path: string; lastModifiedAt: number }) => void;
      }
    ).markExternalFileChange({ path: 'note.txt', lastModifiedAt: 2 });
    await vi.advanceTimersByTimeAsync(500);
    expect(
      (store.getState() as unknown as { dirtyEditorPaths: string[] }).dirtyEditorPaths,
    ).toEqual([]);
    // 干净文件静默重载到磁盘内容，外部旗随之清掉。
    expect((store.getState() as unknown as { fileContent: string }).fileContent).toBe('v-ext\n');
    expect(
      (store.getState() as unknown as { externalFileChange: unknown }).externalFileChange,
    ).toBeUndefined();
  });

  it('自写回声（mtime 一致）直接忽略', async () => {
    const { store, showToast } = makeStore();
    (
      store.getState() as unknown as {
        markExternalFileChange: (e: { path: string; lastModifiedAt: number }) => void;
      }
    ).markExternalFileChange({ path: 'note.txt', lastModifiedAt: 1 });
    await vi.advanceTimersByTimeAsync(500);
    expect(bridge().readFile).not.toHaveBeenCalled();
    expect(showToast).not.toHaveBeenCalled();
  });

  it('非选中文件：不重读不提示，只跟手 git', async () => {
    const { store, showToast, refreshGitSnapshot } = makeStore();
    (
      store.getState() as unknown as {
        markExternalFileChange: (e: { path: string; lastModifiedAt: number }) => void;
      }
    ).markExternalFileChange({ path: 'other.txt', lastModifiedAt: 5 });
    await vi.advanceTimersByTimeAsync(500);
    expect(bridge().readFile).not.toHaveBeenCalled();
    expect(showToast).not.toHaveBeenCalled();
    expect(refreshGitSnapshot).toHaveBeenCalledTimes(1);
  });
});

describe('handleExternalBatch 批次跟手（Tauri 主通道）', () => {
  beforeEach(() => {
    resetWorkspaceTreeFollowStateForTest();
    clearWorkspaceCaches('ws-1');
    dropPendingEditorText('ws-1');
    vi.useFakeTimers();
    vi.stubGlobal('digitalLife', {
      workspace: {
        updateFileContent: vi.fn(),
        readFile: vi.fn(),
        setEditorDirtyPaths: vi.fn(async () => ({ ok: true, data: true })),
        readFileForWorkspace: readFileForWorkspaceMock,
        mediaSource: mediaSourceMock,
      },
    });
    readFileForWorkspaceMock.mockReset();
    mediaSourceMock.mockReset();
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('命中选中文件：调度重载 + git 跟手 + 按已加载父目录树跟手', async () => {
    const { store, refreshGitSnapshot, refreshWorkspaceTreeDirs } = makeStore();
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v-batch\n', lastModifiedAt: 3 },
    });
    handleExternalBatch(() => store.getState() as never, { changed: ['note.txt'], removed: [] });
    await vi.advanceTimersByTimeAsync(500);
    expect(bridge().readFile).toHaveBeenCalledWith('note.txt');
    expect((store.getState() as unknown as { fileContent: string }).fileContent).toBe('v-batch\n');
    expect(refreshGitSnapshot).toHaveBeenCalledWith('ws-1', '/repo', { silent: true });
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledWith('ws-1', '/repo', ['']);
  });

  it('文件面板不可见：只刷新 git 快照，不做树刷新；回到面板后合并补刷一次', async () => {
    const { store, refreshGitSnapshot, refreshWorkspaceTreeDirs, flushWorkspaceTreeFollow } =
      makeStore({
        activeRightTool: 'changes',
        rightCollapsed: false,
      });
    handleExternalBatch(() => store.getState() as never, { changed: ['a.txt'], removed: [] });
    handleExternalBatch(() => store.getState() as never, { changed: ['b.txt'], removed: [] });
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshGitSnapshot).toHaveBeenCalledWith('ws-1', '/repo', { silent: true });
    expect(refreshWorkspaceTreeDirs).not.toHaveBeenCalled();

    store.setState({ activeRightTool: 'files' });
    flushWorkspaceTreeFollow();
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledTimes(1);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledWith('ws-1', '/repo', ['']);
  });

  it('已有大量条目的已加载目录仍按父目录跟手刷新，不再按整树节点数跳过', async () => {
    const hugeTree = Array.from({ length: 25_001 }, (_, index) => ({
      path: `f${index}.txt`,
      name: `f${index}.txt`,
      kind: 'file',
      children: [],
    }));
    const { store, refreshGitSnapshot, refreshWorkspaceTreeDirs } = makeStore({
      activeRightTool: 'files',
      rightCollapsed: false,
      workspaceTrees: { 'ws-1': hugeTree },
    });
    handleExternalBatch(() => store.getState() as never, { changed: ['new.txt'], removed: [] });
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshGitSnapshot).toHaveBeenCalledWith('ws-1', '/repo', { silent: true });
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledWith('ws-1', '/repo', ['']);
  });

  it('只刷新变更路径所在的已加载父目录，不刷新根或其它已加载目录', async () => {
    const deep: WorkspaceTreeNode = {
      path: 'src/deep',
      name: 'deep',
      kind: 'directory',
      children: [],
    };
    const src: WorkspaceTreeNode = {
      path: 'src',
      name: 'src',
      kind: 'directory',
      children: [deep],
    };
    const other: WorkspaceTreeNode = {
      path: 'other',
      name: 'other',
      kind: 'directory',
      children: [],
    };
    const { store, refreshWorkspaceTreeDirs } = makeStore({
      activeRightTool: 'files',
      rightCollapsed: false,
      workspaceTrees: { 'ws-1': [src, other] },
      workspaceTreeLoadedDirs: { 'ws-1': { '': true, src: true, 'src/deep': true } },
    });
    handleExternalBatch(() => store.getState() as never, {
      changed: ['src/deep/a.txt'],
      removed: [],
    });
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledTimes(1);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledWith('ws-1', '/repo', ['src/deep']);
  });

  it('变更路径的父目录尚未加载时不发起树刷新（展开时再按需读取）', async () => {
    const src = { path: 'src', name: 'src', kind: 'directory' as const, children: [] };
    const { store, refreshGitSnapshot, refreshWorkspaceTreeDirs } = makeStore({
      activeRightTool: 'files',
      rightCollapsed: false,
      workspaceTrees: { 'ws-1': [src] },
      workspaceTreeLoadedDirs: { 'ws-1': { '': true } },
    });
    handleExternalBatch(() => store.getState() as never, {
      changed: ['src/a.txt'],
      removed: [],
    });
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshGitSnapshot).toHaveBeenCalled();
    expect(refreshWorkspaceTreeDirs).not.toHaveBeenCalled();
  });

  it('可见→隐藏发生在防抖窗口内：执行前复查可见性，不发起树刷新', async () => {
    const { store, refreshWorkspaceTreeDirs } = makeStore({
      activeRightTool: 'files',
      rightCollapsed: false,
    });
    handleExternalBatch(() => store.getState() as never, { changed: ['a.txt'], removed: [] });
    // 400ms 防抖窗口内切走文件面板。
    store.setState({ activeRightTool: 'changes' });
    await vi.advanceTimersByTimeAsync(700);
    expect(refreshWorkspaceTreeDirs).not.toHaveBeenCalled();
  });

  it('在途刷新后新批次合并补刷，不因树规模丢弃排队', async () => {
    let releaseFirst: (() => void) | undefined;
    const firstScan = new Promise<void>((resolve) => {
      releaseFirst = resolve;
    });
    const hugeTree = Array.from({ length: 25_001 }, (_, index) => ({
      path: `f${index}.txt`,
      name: `f${index}.txt`,
      kind: 'file',
      children: [],
    }));
    const { store, refreshWorkspaceTreeDirs } = makeStore();
    refreshWorkspaceTreeDirs.mockImplementationOnce(() => firstScan);
    handleExternalBatch(() => store.getState() as never, { changed: ['a.txt'], removed: [] });
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledTimes(1);

    handleExternalBatch(() => store.getState() as never, { changed: ['b.txt'], removed: [] });
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledTimes(1);

    store.setState({ workspaceTrees: { 'ws-1': hugeTree } });
    releaseFirst?.();
    await vi.advanceTimersByTimeAsync(0);
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledTimes(2);
  });

  it('树刷新在途时新批次不并发刷新；完成后合并补刷一次', async () => {
    let releaseFirst: (() => void) | undefined;
    const firstScan = new Promise<void>((resolve) => {
      releaseFirst = resolve;
    });
    const { store, refreshWorkspaceTreeDirs } = makeStore();
    refreshWorkspaceTreeDirs.mockImplementationOnce(() => firstScan);
    handleExternalBatch(() => store.getState() as never, { changed: ['a.txt'], removed: [] });
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledTimes(1);

    handleExternalBatch(() => store.getState() as never, { changed: ['b.txt'], removed: [] });
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledTimes(1);

    releaseFirst?.();
    await vi.advanceTimersByTimeAsync(0);
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledTimes(2);
  });

  it('未命中选中文件：只跟手 git + 树，不重读', async () => {
    const { store, refreshGitSnapshot, refreshWorkspaceTreeDirs } = makeStore();
    handleExternalBatch(() => store.getState() as never, { changed: ['other.txt'], removed: [] });
    await vi.advanceTimersByTimeAsync(500);
    expect(bridge().readFile).not.toHaveBeenCalled();
    expect(refreshGitSnapshot).toHaveBeenCalledTimes(1);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledWith('ws-1', '/repo', ['']);
  });

  it('折叠且无快照的工作区仍跟手刷新 Git 快照（事项 3）', async () => {
    const { store, refreshGitSnapshot } = makeStore({
      workspaceChangesExpanded: {},
      gitSnapshots: {},
    });
    handleExternalBatch(() => store.getState() as never, { changed: ['other.txt'], removed: [] });
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshGitSnapshot).toHaveBeenCalledWith('ws-1', '/repo', { silent: true });
  });

  it('溢出批次（无批次归属）：逐根刷新已加载目录与变更快照', async () => {
    const { store, refreshGitSnapshot, refreshWorkspaceTreeDirs } = makeStore();
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v1\n', lastModifiedAt: 1 },
    });
    handleExternalBatch(() => store.getState() as never, {
      changed: [],
      removed: [],
      overflow: true,
    });
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledWith('ws-1', '/repo', ['']);
    expect(refreshGitSnapshot).toHaveBeenCalledWith('ws-1', '/repo', { silent: true });
  });

  it('溢出批次刷新该工作区全部已加载目录（含嵌套已加载目录）', async () => {
    const { store, refreshWorkspaceTreeDirs } = makeStore({
      activeRightTool: 'files',
      rightCollapsed: false,
      selectedFilePath: undefined,
      selectedFileWorkspaceId: undefined,
      workspaceTrees: { 'ws-1': [] },
      workspaceTreeLoadedDirs: { 'ws-1': { '': true, src: true, zeta: true } },
    });
    handleExternalBatch(() => store.getState() as never, {
      rootPath: '/repo',
      changed: [],
      removed: [],
      overflow: true,
    });
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledWith('ws-1', '/repo', ['', 'src', 'zeta']);
  });

  it('带批次归属的批次：只刷新该工作区的已加载目录（非当前工作区也生效）', async () => {
    const { store, refreshGitSnapshot, refreshWorkspaceTreeDirs } = makeStore();
    store.setState({
      recentWorkspaces: [
        { id: 'ws-1', path: '/repo' },
        { id: 'ws-2', path: '/repo-2' },
      ],
      workspaceTrees: { 'ws-1': [], 'ws-2': [] },
      workspaceTreeLoadedDirs: { 'ws-1': { '': true }, 'ws-2': { '': true } },
      workspaceChangesExpanded: { 'ws-1': true, 'ws-2': true },
    });
    handleExternalBatch(() => store.getState() as never, {
      rootPath: '/repo-2',
      changed: ['other.txt'],
      removed: [],
    });
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledTimes(1);
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledWith('ws-2', '/repo-2', ['']);
    expect(refreshGitSnapshot).toHaveBeenCalledTimes(1);
    expect(refreshGitSnapshot).toHaveBeenCalledWith('ws-2', '/repo-2', { silent: true });
    // 选中文件属于当前工作区 ws-1：不被其它工作区的批次触发重读。
    expect(bridge().readFile).not.toHaveBeenCalled();
  });

  it('带批次归属的批次命中选中文件所属工作区：用该工作区通道重读', async () => {
    const { store } = makeStore();
    store.setState({
      recentWorkspaces: [
        { id: 'ws-1', path: '/repo' },
        { id: 'ws-2', path: '/repo-2' },
      ],
      selectedFileWorkspaceId: 'ws-2',
      workspaceTrees: { 'ws-1': [], 'ws-2': [] },
      workspaceTreeLoadedDirs: { 'ws-1': { '': true }, 'ws-2': { '': true } },
      workspaceChangesExpanded: { 'ws-1': true, 'ws-2': true },
    });
    readFileForWorkspaceMock.mockImplementation(async () => ({
      ok: true,
      data: { path: 'note.txt', content: 'v-ws2\n', lastModifiedAt: 9 },
    }));
    handleExternalBatch(() => store.getState() as never, {
      rootPath: '/repo-2',
      changed: ['note.txt'],
      removed: [],
    });
    await vi.advanceTimersByTimeAsync(500);
    expect(readFileForWorkspaceMock).toHaveBeenCalledWith('/repo-2', 'note.txt');
    expect(store.getState().fileContent).toBe('v-ws2\n');
  });

  it('空批次：什么都不做', async () => {
    const { store, refreshGitSnapshot, refreshOneWorkspaceTree, refreshAllWorkspaceTrees } =
      makeStore();
    handleExternalBatch(() => store.getState() as never, { changed: [], removed: [] });
    await vi.advanceTimersByTimeAsync(500);
    expect(bridge().readFile).not.toHaveBeenCalled();
    expect(refreshGitSnapshot).not.toHaveBeenCalled();
    expect(refreshOneWorkspaceTree).not.toHaveBeenCalled();
    expect(refreshAllWorkspaceTrees).not.toHaveBeenCalled();
  });

  it('命中且无草稿：重载后清外部旗（防下次保存误弹冲突卡）', async () => {
    const { store } = makeStore();
    store.setState({ externalFileChange: { path: 'note.txt', lastModifiedAt: 2 } });
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v-batch\n', lastModifiedAt: 3 },
    });
    handleExternalBatch(() => store.getState() as never, { changed: ['note.txt'], removed: [] });
    await vi.advanceTimersByTimeAsync(500);
    const after = store.getState() as unknown as {
      fileContent: string;
      externalFileChange: unknown;
    };
    expect(after.fileContent).toBe('v-batch\n');
    expect(after.externalFileChange).toBeUndefined();
  });

  it('媒体预览：外部变更后重新解析来源并替换 fileMedia', async () => {
    const { store } = makeStore();
    store.setState({
      selectedFilePath: 'pic.png',
      fileMedia: {
        path: 'pic.png',
        mime: 'image/png',
        size: 3,
        lastModifiedAt: 1,
        url: 'http://127.0.0.1:1/workspace/media?path=pic.png&v=1',
      },
      fileLastModifiedAt: 1,
    });
    mediaSourceMock.mockImplementation(async () => ({
      ok: true as const,
      data: {
        path: 'pic.png',
        mime: 'image/png',
        size: 5,
        lastModifiedAt: 9,
        url: 'http://127.0.0.1:1/workspace/media?path=pic.png&v=2',
      },
    }));
    handleExternalBatch(() => store.getState() as never, {
      rootPath: '/repo',
      changed: ['pic.png'],
      removed: [],
    });
    await vi.advanceTimersByTimeAsync(500);
    expect(mediaSourceMock).toHaveBeenCalledWith(expect.any(String), 'pic.png');
    expect(store.getState().fileMedia).toMatchObject({
      url: 'http://127.0.0.1:1/workspace/media?path=pic.png&v=2',
      lastModifiedAt: 9,
    });
  });

  it('媒体预览：文件消失时清空为 NOT_FOUND 错误视图', async () => {
    const { store } = makeStore();
    store.setState({
      selectedFilePath: 'pic.png',
      fileMedia: {
        path: 'pic.png',
        mime: 'image/png',
        size: 3,
        lastModifiedAt: 1,
        url: 'http://127.0.0.1:1/workspace/media?path=pic.png',
      },
      fileLastModifiedAt: 1,
    });
    mediaSourceMock.mockImplementation(async () => ({
      ok: false as const,
      error: { code: 'NOT_FOUND', message: 'file gone' },
    }));
    handleExternalBatch(() => store.getState() as never, {
      rootPath: '/repo',
      changed: ['pic.png'],
      removed: [],
    });
    await vi.advanceTimersByTimeAsync(500);
    const after = store.getState();
    expect(after.fileMedia).toBeNull();
    expect((after.fileOpenError as { code: string }).code).toBe('NOT_FOUND');
  });

  it('媒体预览：旧版 OLE 办公格式不重读字节', async () => {
    const { store } = makeStore();
    store.setState({ selectedFilePath: 'legacy.doc', fileMedia: null });
    handleExternalBatch(() => store.getState() as never, {
      rootPath: '/repo',
      changed: ['legacy.doc'],
      removed: [],
    });
    await vi.advanceTimersByTimeAsync(500);
    expect(mediaSourceMock).not.toHaveBeenCalled();
  });

  it('媒体重载：读盘期间切换选中时不写入旧文件', async () => {
    const { store } = makeStore();
    store.setState({ selectedFilePath: 'pic.png', fileMedia: null });
    let resolveRead!: (value: unknown) => void;
    const gate = new Promise((resolve) => {
      resolveRead = resolve;
    });
    mediaSourceMock.mockImplementation(() => gate);

    handleExternalBatch(() => store.getState() as never, {
      rootPath: '/repo',
      changed: ['pic.png'],
      removed: [],
    });
    await vi.advanceTimersByTimeAsync(500);

    store.setState({ selectedFilePath: 'other.png' });
    resolveRead({
      ok: true,
      data: {
        path: 'pic.png',
        mime: 'image/png',
        size: 5,
        lastModifiedAt: 9,
        url: 'http://127.0.0.1:1/workspace/media?path=pic.png',
      },
    });
    await Promise.resolve();
    await Promise.resolve();

    expect(store.getState().fileMedia).toBeNull();
  });

  it('媒体重载：读盘期间新的媒体打开会作废旧结果', async () => {
    const { store } = makeStore();
    store.setState({ selectedFilePath: 'pic.png', fileMedia: null });
    let resolveRead!: (value: unknown) => void;
    const gate = new Promise((resolve) => {
      resolveRead = resolve;
    });
    mediaSourceMock.mockImplementation(() => gate);

    handleExternalBatch(() => store.getState() as never, {
      rootPath: '/repo',
      changed: ['pic.png'],
      removed: [],
    });
    await vi.advanceTimersByTimeAsync(500);

    // 读盘在途时同一文件发生新的媒体打开（代际推进）：旧结果必须丢弃。
    nextFileGen('media:ws-1:pic.png');
    resolveRead({
      ok: true,
      data: {
        path: 'pic.png',
        mime: 'image/png',
        size: 5,
        lastModifiedAt: 9,
        url: 'http://127.0.0.1:1/workspace/media?path=pic.png',
      },
    });
    await Promise.resolve();
    await Promise.resolve();

    expect(store.getState().fileMedia).toBeNull();
  });

  it('命中且有草稿：磁盘内容不同才立外部旗 + 警告一次', async () => {
    const { store, showToast } = makeStore();
    (
      store.getState() as unknown as {
        noteEditorText: (p: string, t: string, ws?: string) => void;
      }
    ).noteEditorText('note.txt', 'v2\n', 'ws-1');
    store.setState({ dirtyEditorPaths: ['ws-1:note.txt'] });
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v-batch\n', lastModifiedAt: 3 },
    });
    handleExternalBatch(() => store.getState() as never, { changed: ['note.txt'], removed: [] });
    await vi.advanceTimersByTimeAsync(500);
    expect(
      (store.getState() as unknown as { externalFileChange: unknown }).externalFileChange,
    ).toMatchObject({ path: 'note.txt' });
    expect(showToast).toHaveBeenCalledTimes(1);
    // 草稿优先：内容区不动
    expect((store.getState() as unknown as { fileContent: string }).fileContent).toBe('v1\n');
  });
});

describe('handleExternalBatch git 元数据批次', () => {
  beforeEach(() => {
    clearWorkspaceCaches('ws-1');
    dropPendingEditorText('ws-1');
    vi.useFakeTimers();
    vi.stubGlobal('digitalLife', {
      workspace: {
        updateFileContent: vi.fn(),
        readFile: vi.fn(),
        setEditorDirtyPaths: vi.fn(async () => ({ ok: true, data: true })),
        readFileForWorkspace: readFileForWorkspaceMock,
        mediaSource: mediaSourceMock,
      },
    });
    readFileForWorkspaceMock.mockReset();
    mediaSourceMock.mockReset();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('纯 git 批次：只刷新 git 快照，不做树重扫/文件对账', async () => {
    const { store, refreshGitSnapshot, refreshOneWorkspaceTree } = makeStore();
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v-git\n', lastModifiedAt: 3 },
    });
    handleExternalBatch(() => store.getState() as never, {
      changed: ['.git/index', '.git/refs/heads/main'],
      removed: [],
    });
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshGitSnapshot).toHaveBeenCalledWith('ws-1', '/repo', { silent: true });
    expect(refreshOneWorkspaceTree).not.toHaveBeenCalled();
    expect(bridge().readFile).not.toHaveBeenCalled();
  });

  it('混合批次：树照常刷新，选中文件仍对账，git 快照刷新照拿', async () => {
    const { store, refreshGitSnapshot, refreshWorkspaceTreeDirs } = makeStore();
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v-mix\n', lastModifiedAt: 4 },
    });
    handleExternalBatch(() => store.getState() as never, {
      changed: ['note.txt', '.git/index'],
      removed: [],
    });
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshGitSnapshot).toHaveBeenCalledWith('ws-1', '/repo', { silent: true });
    expect(refreshWorkspaceTreeDirs).toHaveBeenCalledWith('ws-1', '/repo', ['']);
    expect(bridge().readFile).toHaveBeenCalledWith('note.txt');
  });

  it('空批次照旧短路，reset 不触发', async () => {
    const { store, refreshGitSnapshot, refreshOneWorkspaceTree } = makeStore();
    handleExternalBatch(() => store.getState() as never, { changed: [], removed: [] });
    await vi.advanceTimersByTimeAsync(500);
    expect(refreshGitSnapshot).not.toHaveBeenCalled();
    expect(refreshOneWorkspaceTree).not.toHaveBeenCalled();
  });
});

describe('saveFile 写前比对（外部已改 + 本地草稿 → 冲突拦截）', () => {
  beforeEach(() => {
    clearWorkspaceCaches('ws-1');
    dropPendingEditorText('ws-1');
    vi.useFakeTimers();
    vi.stubGlobal('digitalLife', {
      workspace: {
        updateFileContent: vi.fn(),
        readFile: vi.fn(),
        setEditorDirtyPaths: vi.fn(async () => ({ ok: true, data: true })),
      },
    });
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  function conflictedStore() {
    const { store, pushFileConflictNotice } = makeStore();
    const state = store.getState() as unknown as {
      noteEditorText: (p: string, t: string) => void;
    };
    state.noteEditorText('note.txt', 'v2\n');
    store.setState({
      externalFileChange: { path: 'note.txt', lastModifiedAt: 99 },
    });
    return { store, pushFileConflictNotice };
  }

  it('命中外部旗：读盘确认 external 后拦截落盘、推冲突卡片、返回 false', async () => {
    const { store, pushFileConflictNotice } = conflictedStore();
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'external\n', lastModifiedAt: 99 },
    });
    const ok = await (
      store.getState() as unknown as { saveFile: () => Promise<boolean> }
    ).saveFile();
    expect(ok).toBe(false);
    expect(bridge().readFile).toHaveBeenCalledWith('note.txt');
    expect(bridge().updateFileContent).not.toHaveBeenCalled();
    expect(pushFileConflictNotice).toHaveBeenCalledWith('note.txt', 'ws-1', '/repo');
  });

  it('force=true：放行本次覆盖（冲突卡片"用我的覆盖"）', async () => {
    const { store, pushFileConflictNotice } = conflictedStore();
    bridge().updateFileContent.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v2\n', lastModifiedAt: 100 },
    });
    const ok = await (
      store.getState() as unknown as {
        saveFile: (p?: string, w?: string, o?: { force?: boolean }) => Promise<boolean>;
      }
    ).saveFile(undefined, undefined, { force: true });
    expect(ok).toBe(true);
    expect(bridge().updateFileContent).toHaveBeenCalledWith('note.txt', 'v2\n', undefined);
    expect(pushFileConflictNotice).not.toHaveBeenCalled();
  });
});

describe('resolveFileConflict 冲突裁决', () => {
  beforeEach(() => {
    clearWorkspaceCaches('ws-1');
    dropPendingEditorText('ws-1');
    vi.useFakeTimers();
    vi.stubGlobal('digitalLife', {
      workspace: {
        updateFileContent: vi.fn(),
        readFile: vi.fn(),
        setEditorDirtyPaths: vi.fn(async () => ({ ok: true, data: true })),
      },
    });
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  function resolvedStore() {
    const fixture = makeStore();
    const { store } = fixture;
    (
      store.getState() as unknown as {
        noteEditorText: (p: string, t: string) => void;
      }
    ).noteEditorText('note.txt', 'v2\n');
    store.setState({
      dirtyEditorPaths: ['ws-1:note.txt'],
      externalFileChange: { path: 'note.txt', lastModifiedAt: 99 },
      fileOpNotices: [
        {
          id: 'n1',
          kind: 'conflict',
          name: 'note.txt',
          path: 'note.txt',
          workspaceId: 'ws-1',
          workspacePath: '/repo',
          timestamp: 1,
        },
      ],
    });
    return fixture;
  }

  it('later：仅关卡片，草稿与外部旗保留', async () => {
    const { store, dismissFileOpNotice } = resolvedStore();
    await (
      store.getState() as unknown as {
        resolveFileConflict: (id: string, c: 'later') => Promise<void>;
      }
    ).resolveFileConflict('n1', 'later');
    expect(dismissFileOpNotice).toHaveBeenCalledWith('n1');
    expect(bridge().updateFileContent).not.toHaveBeenCalled();
    expect(bridge().readFile).not.toHaveBeenCalled();
    expect(
      (store.getState() as unknown as { dirtyEditorPaths: string[] }).dirtyEditorPaths,
    ).toEqual(['ws-1:note.txt']);
  });

  it('mine：force 落盘覆盖磁盘', async () => {
    const { store } = resolvedStore();
    bridge().updateFileContent.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'v2\n', lastModifiedAt: 100 },
    });
    await (
      store.getState() as unknown as {
        resolveFileConflict: (id: string, c: 'mine') => Promise<void>;
      }
    ).resolveFileConflict('n1', 'mine');
    // 显式工作区路径透传给桥接，保证跨工作区同名文件定向正确
    expect(bridge().updateFileContent).toHaveBeenCalledWith('note.txt', 'v2\n', '/repo');
  });

  it('disk：丢草稿、清旗、重读磁盘', async () => {
    const { store } = resolvedStore();
    bridge().readFile.mockResolvedValue({
      ok: true,
      data: { path: 'note.txt', content: 'disk\n', lastModifiedAt: 99 },
    });
    await (
      store.getState() as unknown as {
        resolveFileConflict: (id: string, c: 'disk') => Promise<void>;
      }
    ).resolveFileConflict('n1', 'disk');
    expect(bridge().updateFileContent).not.toHaveBeenCalled();
    expect(bridge().readFile).toHaveBeenCalled();
    const after = store.getState() as unknown as {
      dirtyEditorPaths: string[];
      externalFileChange: unknown;
      fileContent: string;
    };
    expect(after.dirtyEditorPaths).toEqual([]);
    expect(after.externalFileChange).toBeUndefined();
    expect(after.fileContent).toBe('disk\n');
  });
});

describe('跨工作区定向 (P4 F1/F14)', () => {
  beforeEach(() => {
    clearWorkspaceCaches('ws-1');
    clearWorkspaceCaches('ws-2');
    dropPendingEditorText('ws-1');
    dropPendingEditorText('ws-2');
    vi.stubGlobal('digitalLife', {
      workspace: {
        updateFileContent: vi.fn(),
        readFile: vi.fn(),
        setEditorDirtyPaths: vi.fn(async () => ({ ok: true, data: true })),
      },
    });
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('选中非当前工作区文件：保存写进所属工作区', async () => {
    const { store } = makeStore();
    store.setState({
      appInfo: { currentWorkspace: { id: 'ws-1', path: '/repo1' } },
      recentWorkspaces: [
        { id: 'ws-1', path: '/repo1' },
        { id: 'ws-2', path: '/repo2' },
      ],
      selectedFilePath: 'a.txt',
      selectedFileWorkspaceId: 'ws-2',
    });
    const state = store.getState() as unknown as {
      noteEditorText: (p: string, t: string, ws?: string) => void;
      saveFile: () => Promise<boolean>;
    };
    state.noteEditorText('a.txt', 'cross\n', 'ws-2');
    bridge().updateFileContent.mockResolvedValue({
      ok: true,
      data: { path: 'a.txt', content: 'cross\n', lastModifiedAt: 7 },
    });
    const ok = await state.saveFile();
    expect(ok).toBe(true);
    expect(bridge().updateFileContent).toHaveBeenCalledWith('a.txt', 'cross\n', '/repo2');
  });

  it('跨工作区对账：经所属工作区重读', async () => {
    const { store } = makeStore();
    store.setState({
      appInfo: { currentWorkspace: { id: 'ws-1', path: '/repo1' } },
      recentWorkspaces: [
        { id: 'ws-1', path: '/repo1' },
        { id: 'ws-2', path: '/repo2' },
      ],
      selectedFilePath: 'a.txt',
      selectedFileWorkspaceId: 'ws-2',
      fileContent: 'old\n',
    });
    const readForWorkspace = vi.fn(async () => ({
      ok: true,
      data: { path: 'a.txt', content: 'new\n', lastModifiedAt: 8 },
    }));
    (
      window as unknown as {
        digitalLife: { workspace: { readFileForWorkspace: unknown } };
      }
    ).digitalLife.workspace.readFileForWorkspace = readForWorkspace;
    await (
      store.getState() as unknown as { reconcileSelectedFile: () => Promise<void> }
    ).reconcileSelectedFile();
    expect(readForWorkspace).toHaveBeenCalledWith('/repo2', 'a.txt');
    expect((store.getState() as unknown as { fileContent: string }).fileContent).toBe('new\n');
    expect(bridge().readFile).not.toHaveBeenCalled();
  });
});

describe('saveDirtyEditors 计数语义 (P4 F4/F14)', () => {
  beforeEach(() => {
    clearWorkspaceCaches('ws-1');
    dropPendingEditorText('ws-1');
    vi.stubGlobal('digitalLife', {
      workspace: {
        updateFileContent: vi.fn(),
        readFile: vi.fn(),
        setEditorDirtyPaths: vi.fn(async () => ({ ok: true, data: true })),
      },
    });
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('只计真写盘；失败计数；过期标记清理不计', async () => {
    const { store } = makeStore();
    const state = store.getState() as unknown as {
      noteEditorText: (p: string, t: string) => void;
      saveDirtyEditors: () => Promise<{ saved: number; failed: number }>;
    };
    state.noteEditorText('a.txt', 'A\n');
    state.noteEditorText('b.txt', 'B\n');
    bridge().updateFileContent.mockImplementation(async (path: string) =>
      path === 'a.txt'
        ? { ok: true, data: { path, content: 'A\n', lastModifiedAt: 1 } }
        : { ok: false, error: { code: 'IO_ERROR', message: 'boom' } },
    );
    store.setState({
      dirtyEditorPaths: ['ws-1:a.txt', 'ws-1:b.txt', 'ws-1:stale.txt'],
    });
    const result = await state.saveDirtyEditors();
    expect(result).toEqual({ saved: 1, failed: 1 });
    expect(
      (store.getState() as unknown as { dirtyEditorPaths: string[] }).dirtyEditorPaths,
    ).toEqual(['ws-1:b.txt']);
  });
});

describe('reconcileSelectedFile 草稿优先', () => {
  beforeEach(() => {
    clearWorkspaceCaches('ws-1');
    dropPendingEditorText('ws-1');
    vi.stubGlobal('digitalLife', {
      workspace: {
        updateFileContent: vi.fn(),
        readFile: vi.fn(),
        setEditorDirtyPaths: vi.fn(async () => ({ ok: true, data: true })),
      },
    });
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('文件消失但有草稿则保留并警告', async () => {
    const { store, showToast } = makeStore();
    (
      store.getState() as unknown as {
        noteEditorText: (p: string, t: string, ws?: string) => void;
      }
    ).noteEditorText('note.txt', 'v2\n', 'ws-1');
    store.setState({ dirtyEditorPaths: ['ws-1:note.txt'] });
    bridge().readFile.mockResolvedValue({
      ok: false,
      error: { code: 'NOT_FOUND', message: 'gone' },
    });
    await (
      store.getState() as unknown as { reconcileSelectedFile: () => Promise<void> }
    ).reconcileSelectedFile();
    expect((store.getState() as unknown as { fileContent: string }).fileContent).toBe('v1\n');
    expect(showToast).toHaveBeenCalledWith(expect.any(String), 'warning');
  });
});
