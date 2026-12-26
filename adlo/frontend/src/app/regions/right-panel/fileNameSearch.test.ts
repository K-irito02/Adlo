import { afterEach, describe, expect, it, vi } from 'vitest';
import type { RecentWorkspaceEntry } from '@adlo/kernel';
import { searchFileNamesAcrossWorkspaces } from './fileNameSearch';

function workspaceEntry(id: string, path: string): RecentWorkspaceEntry {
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

afterEach(() => {
  vi.restoreAllMocks();
  (window as unknown as { digitalLife?: unknown }).digitalLife = undefined;
});

describe('searchFileNamesAcrossWorkspaces', () => {
  it('queries every target workspace with its filters, matchCase and window', async () => {
    const searchFileNames = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        data: { hits: [{ path: 'src/a.ts', name: 'a.ts' }], hasMore: false },
      })
      .mockResolvedValueOnce({
        ok: true,
        data: { hits: [{ path: 'docs/a.md', name: 'a.md' }], hasMore: true },
      });
    (window as unknown as { digitalLife: unknown }).digitalLife = {
      workspace: { searchFileNames },
    };
    const result = await searchFileNamesAcrossWorkspaces({
      targets: [workspaceEntry('ws-1', '/repo-1'), workspaceEntry('ws-2', '/repo-2')],
      query: 'a',
      matchCase: true,
      excludedPathsByWorkspace: { 'ws-1': ['ignored'], 'ws-2': ['dist'] },
      useGitignoreByWorkspace: { 'ws-1': true, 'ws-2': false },
      limit: 200,
    });
    expect(searchFileNames).toHaveBeenNthCalledWith(
      1,
      'a',
      { offset: 0, limit: 200 },
      { excludedPaths: ['ignored'], useGitignore: true },
      '/repo-1',
      { matchCase: true },
    );
    expect(searchFileNames).toHaveBeenNthCalledWith(
      2,
      'a',
      { offset: 0, limit: 200 },
      { excludedPaths: ['dist'], useGitignore: false },
      '/repo-2',
      { matchCase: true },
    );
    expect(result).toEqual({
      hits: [
        { workspaceId: 'ws-1', path: 'src/a.ts', name: 'a.ts' },
        { workspaceId: 'ws-2', path: 'docs/a.md', name: 'a.md' },
      ],
      truncated: true,
      failures: [],
    });
  });

  it('caps merged results at the global limit and flags truncation', async () => {
    const searchFileNames = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        data: {
          hits: [
            { path: 'a1.ts', name: 'a1.ts' },
            { path: 'a2.ts', name: 'a2.ts' },
          ],
          hasMore: false,
        },
      })
      .mockResolvedValueOnce({
        ok: true,
        data: { hits: [{ path: 'a3.ts', name: 'a3.ts' }], hasMore: false },
      });
    (window as unknown as { digitalLife: unknown }).digitalLife = {
      workspace: { searchFileNames },
    };
    const result = await searchFileNamesAcrossWorkspaces({
      targets: [workspaceEntry('ws-1', '/repo-1'), workspaceEntry('ws-2', '/repo-2')],
      query: 'a',
      matchCase: false,
      excludedPathsByWorkspace: {},
      useGitignoreByWorkspace: {},
      limit: 2,
    });
    expect(result.hits.map((hit) => hit.path)).toEqual(['a1.ts', 'a2.ts']);
    expect(result.truncated).toBe(true);
  });

  it('skips backend calls for an empty query and isolates failed workspaces', async () => {
    const searchFileNames = vi
      .fn()
      .mockResolvedValueOnce({ ok: false, error: { code: 'INVALID_INPUT', message: 'boom' } })
      .mockResolvedValueOnce({
        ok: true,
        data: { hits: [{ path: 'ok.ts', name: 'ok.ts' }], hasMore: false },
      });
    (window as unknown as { digitalLife: unknown }).digitalLife = {
      workspace: { searchFileNames },
    };
    const empty = await searchFileNamesAcrossWorkspaces({
      targets: [workspaceEntry('ws-1', '/repo-1')],
      query: '   ',
      matchCase: false,
      excludedPathsByWorkspace: {},
      useGitignoreByWorkspace: {},
      limit: 200,
    });
    expect(empty).toEqual({ hits: [], truncated: false, failures: [] });
    expect(searchFileNames).not.toHaveBeenCalled();

    const partial = await searchFileNamesAcrossWorkspaces({
      targets: [workspaceEntry('ws-1', '/repo-1'), workspaceEntry('ws-2', '/repo-2')],
      query: 'ok',
      matchCase: false,
      excludedPathsByWorkspace: {},
      useGitignoreByWorkspace: {},
      limit: 200,
    });
    expect(partial.hits).toEqual([{ workspaceId: 'ws-2', path: 'ok.ts', name: 'ok.ts' }]);
    expect(partial.truncated).toBe(false);
    expect(partial.failures).toEqual([{ workspaceId: 'ws-1', message: 'boom' }]);
  });

  it('records thrown workspace search failures while preserving successful hits', async () => {
    const searchFileNames = vi
      .fn()
      .mockRejectedValueOnce(new Error('bridge closed'))
      .mockResolvedValueOnce({
        ok: true,
        data: { hits: [{ path: 'ok.ts', name: 'ok.ts' }], hasMore: false },
      });
    (window as unknown as { digitalLife: unknown }).digitalLife = {
      workspace: { searchFileNames },
    };
    const result = await searchFileNamesAcrossWorkspaces({
      targets: [workspaceEntry('ws-1', '/repo-1'), workspaceEntry('ws-2', '/repo-2')],
      query: 'ok',
      matchCase: false,
      excludedPathsByWorkspace: {},
      useGitignoreByWorkspace: {},
      limit: 200,
    });
    expect(result.hits).toEqual([{ workspaceId: 'ws-2', path: 'ok.ts', name: 'ok.ts' }]);
    expect(result.failures).toEqual([{ workspaceId: 'ws-1', message: 'bridge closed' }]);
  });
});
