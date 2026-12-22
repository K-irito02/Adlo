import { describe, expect, it, vi } from 'vitest';
import type { MutableRefObject } from 'react';
import { render } from '@testing-library/react';
import type { RecentWorkspaceEntry, WorkspaceTreeNode } from '@shared/ipc';
import { MultiWorkspaceFileTree } from '@features/workspace-file-tree/MultiWorkspaceFileTree';
import { MultiWorkspaceChangesTree } from '@features/workspace-changes-tree/MultiWorkspaceChangesTree';

vi.mock('@i18n/useTCopy', () => ({
  useTCopy: () => ({
    t: new Proxy({}, { get: (_target, key) => String(key) }),
    locale: 'zh-CN',
    formatT: (value: string) => value,
  }),
}));

const noop = () => {};
const persistRef = { current: false } as MutableRefObject<boolean>;
const clearMenuRef = { current: undefined } as MutableRefObject<(() => void) | undefined>;

function makeWorkspace(id: string): RecentWorkspaceEntry {
  return {
    id,
    path: `C:/${id}`,
    rootPath: `C:/${id}`,
    name: id,
    lastOpenedAt: 0,
    isPinned: false,
    pinnedOrder: 0,
    unpinnedOrder: 0,
    removedFromSidebar: false,
    available: true,
  };
}

const workspaces = [makeWorkspace('ws-main'), makeWorkspace('ws-wt')];
const readmeNode: WorkspaceTreeNode = {
  path: 'README.md',
  name: 'README.md',
  kind: 'file',
  children: [],
};
const treeData = {
  'ws-main': [readmeNode],
  'ws-wt': [readmeNode],
};
const expandedStates = { 'ws-main': true, 'ws-wt': true };

describe('脏编辑标记按工作区隔离', () => {
  it('编辑 worktree 的同名文件时，主仓文件不显示灰色小圆点（文件面板）', () => {
    const { container } = render(
      <MultiWorkspaceFileTree
        workspaces={workspaces}
        activeWorkspaceId={undefined}
        treeData={treeData}
        loadingStates={{}}
        errorStates={{}}
        expandedStates={expandedStates}
        selectedFilePath={undefined}
        selectedFileWorkspaceId={undefined}
        clickedPath={undefined}
        clickedWorkspaceId={undefined}
        expandedPaths={{}}
        dirtyEditorPaths={['ws-wt:README.md']}
        externalChangePath={undefined}
        onToggleExpand={noop}
        onRefreshOne={noop}
        onSelectWorkspace={noop}
        onHideFromRightPanels={noop}
        onToggleFileTreePath={noop}
        onOpenFileForWorkspace={noop}
        onNodeClicked={noop}
        getContextMenuItems={() => []}
        contextMenuPersistRef={persistRef}
        clearMenuHighlightRef={clearMenuRef}
      />,
    );

    const mainEntry = container.querySelector('.adl-multitree-entry[data-workspace-id="ws-main"]');
    const wtEntry = container.querySelector('.adl-multitree-entry[data-workspace-id="ws-wt"]');
    expect(mainEntry?.querySelector('.adl-filetree__dirty-dot')).toBeNull();
    expect(wtEntry?.querySelector('.adl-filetree__dirty-dot')).not.toBeNull();
  });

  it('编辑 worktree 的同名文件时，变更面板只有一个工作区显示灰色小圆点', () => {
    const { container } = render(
      <MultiWorkspaceChangesTree
        workspaces={workspaces}
        activeWorkspaceId={undefined}
        expandedStates={expandedStates}
        treeData={treeData}
        loadingStates={{}}
        errorStates={{}}
        selectedChangePreviewPath={undefined}
        selectedChangePreviewWorkspaceId={undefined}
        clickedPath={undefined}
        clickedWorkspaceId={undefined}
        expandedPaths={{}}
        dirtyEditorPaths={['ws-wt:README.md']}
        externalChangePath={undefined}
        onToggleExpand={noop}
        onRefreshOne={noop}
        changeCounts={{}}
        onHideFromRightPanels={noop}
        onToggleFileTreePath={noop}
        onOpenChangePreview={noop}
        onNodeClicked={noop}
        onWorkspaceRootClick={noop}
        onClearSelection={noop}
        getContextMenuItems={() => []}
        contextMenuPersistRef={persistRef}
        clearMenuHighlightRef={clearMenuRef}
      />,
    );

    expect(container.querySelectorAll('.adl-filetree__dirty-dot')).toHaveLength(1);
  });
});
