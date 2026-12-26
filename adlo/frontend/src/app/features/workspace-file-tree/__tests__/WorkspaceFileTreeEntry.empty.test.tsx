import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { TCopyProvider } from '@i18n';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { zhCN as t } from '@i18n/zh-CN';
import type { RecentWorkspaceEntry, WorkspaceTreeNode } from '@shared/ipc';
import { useAppStore } from '@stores/slicedStore';
import { WorkspaceFileTreeEntry } from '../WorkspaceFileTreeEntry';

const noop = vi.fn();
const persistRef = { current: false };
const highlightRef: { current: (() => void) | undefined } = { current: undefined };

const workspace = {
  id: 'ws-empty',
  name: 'empty-ws',
  path: 'C:/tmp/empty-ws',
  rootPath: 'C:/tmp/empty-ws',
  lastOpenedAt: 1,
  createdAt: 1,
  updatedAt: 1,
  status: 'ready',
  type: 'unknown',
  gitSnapshot: {
    isRepo: false,
    branch: null,
    ahead: null,
    behind: null,
    staged: [],
    unstaged: [],
    untracked: [],
    conflicts: [],
    head: null,
    capturedAt: 1,
  },
} as unknown as RecentWorkspaceEntry;

function entryElement(
  overrides: {
    isLoading?: boolean;
    treeNodes?: WorkspaceTreeNode[];
    expandedPaths?: Record<string, boolean>;
    dirLoadingPaths?: ReadonlySet<string>;
    dirErrorPaths?: Readonly<Record<string, string | undefined>>;
    error?: string;
    onRefreshTree?: () => void;
  } = {},
) {
  return (
    <TCopyProvider t={t} locale="zh-CN">
      <WorkspaceFileTreeEntry
        workspace={workspace}
        isCurrent={false}
        isExpanded
        treeNodes={overrides.treeNodes ?? []}
        isLoading={overrides.isLoading ?? false}
        isRefreshing={false}
        dirLoadingPaths={overrides.dirLoadingPaths}
        dirErrorPaths={overrides.dirErrorPaths}
        error={overrides.error}
        selectedFilePath={undefined}
        selectedFileWorkspaceId={undefined}
        clickedPath={undefined}
        expandedPaths={overrides.expandedPaths ?? {}}
        dirtyPaths={new Set()}
        externalChangePath={undefined}
        onToggleExpand={noop}
        onSelectWorkspace={noop}
        onHideFromRightPanels={noop}
        onRefreshTree={overrides.onRefreshTree ?? noop}
        onToggleFileTreePath={noop}
        onOpenFile={noop}
        onNodeClicked={noop}
        getContextMenuItems={() => []}
        contextMenuPersistRef={persistRef}
        clearMenuHighlightRef={highlightRef}
        expandLabel="expand"
        collapseLabel="collapse"
        t={t}
      />
    </TCopyProvider>
  );
}

function renderEntry(
  overrides: {
    isLoading?: boolean;
    treeNodes?: WorkspaceTreeNode[];
    expandedPaths?: Record<string, boolean>;
    dirLoadingPaths?: ReadonlySet<string>;
    dirErrorPaths?: Readonly<Record<string, string | undefined>>;
    error?: string;
    onRefreshTree?: () => void;
  } = {},
) {
  return render(entryElement(overrides));
}

describe('WorkspaceFileTreeEntry empty branch', () => {
  it('uses the workspace-level empty message, not the global no-workspace one', () => {
    renderEntry();
    expect(screen.getByText(t.workspaceTreeEmpty)).toBeTruthy();
    expect(screen.queryByText(t.workspaceEmpty)).toBeNull();
  });

  it('delays the root loading row until 150ms and shows nothing during the grace period', () => {
    vi.useFakeTimers();
    try {
      renderEntry({ isLoading: true });
      expect(screen.queryByText(t.workspaceTreeEmpty)).toBeNull();
      expect(screen.queryByText(t.loading)).toBeNull();
      act(() => {
        vi.advanceTimersByTime(149);
      });
      expect(screen.queryByText(t.loading)).toBeNull();
      act(() => {
        vi.advanceTimersByTime(1);
      });
      expect(screen.queryByText(t.workspaceTreeEmpty)).toBeNull();
      expect(screen.getByText(t.loading)).toBeTruthy();
    } finally {
      vi.useRealTimers();
    }
  });

  it('never flashes the root loading row when a quick load finishes before the delay', () => {
    vi.useFakeTimers();
    try {
      const { rerender } = renderEntry({ isLoading: true });
      act(() => {
        vi.advanceTimersByTime(100);
      });
      rerender(
        entryElement({
          isLoading: false,
          treeNodes: [{ path: 'README.md', name: 'README.md', kind: 'file', children: [] }],
        }),
      );
      expect(screen.queryByText(t.loading)).toBeNull();
      expect(screen.queryByText(t.workspaceTreeEmpty)).toBeNull();
      expect(document.querySelector('[data-path="README.md"]')).not.toBeNull();
      act(() => {
        vi.advanceTimersByTime(1000);
      });
      expect(screen.queryByText(t.loading)).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it('keeps the root loading row visible for at least 300ms once shown', () => {
    vi.useFakeTimers();
    try {
      const { rerender } = renderEntry({ isLoading: true });
      act(() => {
        vi.advanceTimersByTime(150);
      });
      expect(screen.getByText(t.loading)).toBeTruthy();
      rerender(entryElement({ isLoading: false, treeNodes: [] }));
      act(() => {
        vi.advanceTimersByTime(299);
      });
      expect(screen.getByText(t.loading)).toBeTruthy();
      act(() => {
        vi.advanceTimersByTime(1);
      });
      expect(screen.queryByText(t.loading)).toBeNull();
      expect(screen.getByText(t.workspaceTreeEmpty)).toBeTruthy();
    } finally {
      vi.useRealTimers();
    }
  });

  it('delays the directory spinner and keeps it for the minimum duration once shown', () => {
    vi.useFakeTimers();
    try {
      const treeNodes: WorkspaceTreeNode[] = [
        { path: 'docs', name: 'docs', kind: 'directory', children: [] },
      ];
      const { container, rerender } = renderEntry({
        treeNodes,
        expandedPaths: { docs: true },
        dirLoadingPaths: new Set(['docs']),
      });
      const docsRow = () => container.querySelector('[data-path="docs"]');
      expect(docsRow()).not.toBeNull();
      expect(docsRow()?.querySelector('.adl-spinner')).toBeNull();
      act(() => {
        vi.advanceTimersByTime(149);
      });
      expect(docsRow()?.querySelector('.adl-spinner')).toBeNull();
      act(() => {
        vi.advanceTimersByTime(1);
      });
      expect(docsRow()?.querySelector('.adl-spinner')).not.toBeNull();

      rerender(
        entryElement({ treeNodes, expandedPaths: { docs: true }, dirLoadingPaths: new Set() }),
      );
      act(() => {
        vi.advanceTimersByTime(299);
      });
      expect(docsRow()?.querySelector('.adl-spinner')).not.toBeNull();
      act(() => {
        vi.advanceTimersByTime(1);
      });
      expect(docsRow()?.querySelector('.adl-spinner')).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it('never flashes a directory spinner when the directory loads before the delay', () => {
    vi.useFakeTimers();
    try {
      const treeNodes: WorkspaceTreeNode[] = [
        { path: 'docs', name: 'docs', kind: 'directory', children: [] },
      ];
      const { container, rerender } = renderEntry({
        treeNodes,
        expandedPaths: { docs: true },
        dirLoadingPaths: new Set(['docs']),
      });
      act(() => {
        vi.advanceTimersByTime(100);
      });
      rerender(entryElement({ treeNodes, expandedPaths: { docs: true } }));
      expect(container.querySelector('[data-path="docs"] .adl-spinner')).toBeNull();
      act(() => {
        vi.advanceTimersByTime(1000);
      });
      expect(container.querySelector('[data-path="docs"] .adl-spinner')).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it('shows a retryable root error with the refresh action wired', () => {
    const onRefreshTree = vi.fn();
    const { container } = renderEntry({ error: 'root failed', onRefreshTree });
    expect(screen.getByText('root failed')).toBeTruthy();
    const retry = container.querySelector('.adl-multitree-entry__error button');
    expect(retry).not.toBeNull();
    fireEvent.click(retry as HTMLElement);
    expect(onRefreshTree).toHaveBeenCalledTimes(1);
  });

  it('marks a directory row with its load error title', () => {
    const { container } = renderEntry({
      treeNodes: [{ path: 'docs', name: 'docs', kind: 'directory', children: [] }],
      expandedPaths: { docs: true },
      dirErrorPaths: { docs: 'permission denied' },
    });
    expect(container.querySelector('[title="permission denied"]')).not.toBeNull();
  });
});

describe('WorkspaceFileTreeEntry 工作区菜单粘贴', () => {
  const originalDuplicate = useAppStore.getState().duplicateWorkspaceFile;

  afterEach(() => {
    useAppStore.setState({ duplicateWorkspaceFile: originalDuplicate });
    useAppStore.getState().clearClipboard();
  });

  it('无剪贴板时「粘贴」禁用，有剪贴板时可用', () => {
    renderEntry();
    fireEvent.click(screen.getByLabelText(t.fileMoreActions));

    expect(screen.getByRole('menuitem', { name: t.fileContextPaste })).toBeDisabled();

    act(() => {
      useAppStore.getState().setClipboard('copy', 'a.txt', 'C:/tmp/empty-ws');
    });
    expect(screen.getByRole('menuitem', { name: t.fileContextPaste })).toBeEnabled();
  });

  it('粘贴到工作区根目录：目标相对路径 = 源文件名', async () => {
    const duplicate = vi.fn(async () => true);
    useAppStore.setState({ duplicateWorkspaceFile: duplicate });
    useAppStore.getState().setClipboard('copy', 'docs/a.txt', 'C:/tmp/empty-ws');
    renderEntry();
    fireEvent.click(screen.getByLabelText(t.fileMoreActions));

    fireEvent.click(screen.getByRole('menuitem', { name: t.fileContextPaste }));

    await waitFor(() =>
      expect(duplicate).toHaveBeenCalledWith('docs/a.txt', 'a.txt', 'C:/tmp/empty-ws'),
    );
  });
});
