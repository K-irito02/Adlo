import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createSearchActions } from '../searchActions';
import type { StoreState } from '../../StoreState';

function setup(initial: Record<string, unknown>) {
  const searchInFiles = vi.fn().mockResolvedValue({ ok: true, data: { hits: [], hasMore: false } });
  const searchFiles = vi.fn().mockResolvedValue(undefined);
  const fetchGitStatus = vi.fn(async () => {});
  const refreshAllWorkspaceTrees = vi.fn(async () => {});
  const onFilesChanged = vi.fn();
  vi.stubGlobal('digitalLife', {
    workspace: {
      searchInFiles,
      search: vi.fn().mockResolvedValue({ ok: true, data: { hits: [], hasMore: false } }),
      onFilesChanged,
    },
  });
  const initialState: Partial<StoreState> = {
    searchQuery: 'foo',
    searchEntries: [],
    searchSessionId: 1,
    searchWorkspaceId: 'ws-1',
    filesSearchScope: 'content',
    searchHasMore: false,
    searchLimit: 200,
    searchPageSize: 200,
    searchMaxResults: 5000,
    searchIgnoredPaths: {},
    searchUseGitignore: {},
    searchFiles,
    fetchGitStatus,
    refreshAllWorkspaceTrees,
    activeRightTool: 'files',
    rightCollapsed: false,
    ...initial,
  };
  let current = initialState as StoreState;
  const set = vi.fn((partial: Partial<StoreState> | ((s: StoreState) => Partial<StoreState>)) => {
    const patch = typeof partial === 'function' ? partial(current) : partial;
    current = { ...current, ...patch } as StoreState;
  });
  const get = () => current;
  const actions = createSearchActions(set as never, get as never);
  actions.subscribeWorkspaceFilesChanged();
  const schedule = onFilesChanged.mock.calls[0][0] as (batch: {
    changed: string[];
    removed: string[];
    overflow?: boolean;
  }) => void;
  return { searchInFiles, searchFiles, fetchGitStatus, refreshAllWorkspaceTrees, schedule };
}

describe('searchActions performance guards', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it('增量重算不再重复触发 git 与全量文件树刷新', async () => {
    const { searchInFiles, fetchGitStatus, refreshAllWorkspaceTrees, schedule } = setup({});
    schedule({ changed: ['src/a.ts'], removed: [] });
    await vi.advanceTimersByTimeAsync(500);
    expect(searchInFiles).toHaveBeenCalledTimes(1);
    expect(fetchGitStatus).not.toHaveBeenCalled();
    expect(refreshAllWorkspaceTrees).not.toHaveBeenCalled();
  });

  it('文件面板隐藏时 watcher 批次不再触发隐藏搜索重算', async () => {
    const { searchInFiles, schedule } = setup({
      activeRightTool: 'changes',
      rightCollapsed: false,
    });
    schedule({ changed: ['src/a.ts'], removed: [] });
    await vi.advanceTimersByTimeAsync(500);
    expect(searchInFiles).not.toHaveBeenCalled();
  });
});
