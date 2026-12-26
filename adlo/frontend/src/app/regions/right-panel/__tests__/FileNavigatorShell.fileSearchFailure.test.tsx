// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import { TCopyProvider } from '@i18n';
import { zhCN as t } from '@i18n/zh-CN';
import type { RecentWorkspaceEntry } from '@adlo/kernel';
import { useAppStore } from '@stores/slicedStore';
import { FileNavigatorShell } from '../FileNavigatorShell';

vi.mock('../hooks', () => ({
  useFileCreation: () => ({
    createTarget: undefined,
    createPathValue: '',
    createInputRef: { current: null },
    setCreatePathValue: vi.fn(),
    submitCreate: vi.fn(),
    cancelCreate: vi.fn(),
  }),
  useSearchPanel: () => ({
    filteredResults: [],
    matchCase: false,
    matchWholeWord: false,
    useRegex: false,
    setMatchCase: vi.fn(),
    setMatchWholeWord: vi.fn(),
    setUseRegex: vi.fn(),
    replaceOpen: false,
    setReplaceOpen: vi.fn(),
    replaceQuery: '',
    setReplaceQuery: vi.fn(),
    handleReplace: vi.fn(),
  }),
  useFileTreeSelectionExpansion: () => undefined,
}));

vi.mock('../hooks/useFileTreeRevealOnRequest', () => ({
  useFileTreeRevealOnRequest: () => undefined,
}));

vi.mock('../FileNavigatorToolbar', () => ({
  FileNavigatorToolbar: () => null,
}));
vi.mock('../FileNavigatorTree', () => ({
  FileNavigatorTree: () => null,
}));
vi.mock('../SearchSettingsDialog', () => ({
  SearchSettingsDialog: () => null,
}));
vi.mock('../FileNavigatorRenaming', () => ({
  FileNavigatorRenaming: () => null,
}));
vi.mock('../FileCreationDialog', () => ({
  FileCreationDialog: () => null,
}));
vi.mock('../FileNavigatorContextMenu', () => ({
  useFileNavigatorContextMenu: () => ({
    getContextMenuItems: () => [],
    contextMenuPersistRef: { current: false },
    clearMenuHighlightRef: { current: undefined },
  }),
}));

const workspace = {
  id: 'ws-1',
  name: 'ws',
  path: '/repo',
  rootPath: '/repo',
  lastOpenedAt: 0,
  isPinned: false,
  pinnedOrder: 0,
  unpinnedOrder: 0,
  removedFromSidebar: false,
  available: true,
} as RecentWorkspaceEntry;

function renderShell() {
  const noop = vi.fn();
  return render(
    <TCopyProvider t={t} locale="zh-CN">
      <FileNavigatorShell
        selectedFilePath={undefined}
        selectedFileWorkspaceId={undefined}
        workspaceTrees={{}}
        recentWorkspaces={[workspace]}
        allExpanded={false}
        outline={[]}
        searchQuery="needle"
        searchEntries={[]}
        externalChangePath={undefined}
        dirtyEditorPaths={[]}
        appInfo={{
          currentWorkspace: { name: 'ws', path: '/repo', rootPath: '/repo' },
          config: { language: 'zh-CN' },
        }}
        onOpenFile={noop}
        onOpenFileForWorkspace={noop}
        onOpenFileAtLine={noop}
        onSearch={noop}
        onSearchChange={noop}
        onExpandAll={noop}
        onCollapseAll={noop}
        onRefreshAll={noop}
        onRefreshOneWorkspace={noop}
        onToggleExpandInFileNav={noop}
        onHideFromRightPanels={noop}
        onCreateWorkspaceFile={noop}
        onCreateWorkspaceFolder={noop}
        onEditorChange={noop}
        onNavigateLine={noop}
        workspaceTreeExpandedInFileNav={{}}
        workspaceTreeLoading={{}}
        workspaceTreeErrors={{}}
      />
    </TCopyProvider>,
  );
}

describe('FileNavigatorShell file search failure notice', () => {
  beforeEach(() => {
    const state = useAppStore.getState();
    useAppStore.setState({
      filesNavigatorMode: 'search',
      navigatorCollapsedByTool: { ...state.navigatorCollapsedByTool, files: false },
      filesSearchScope: 'file',
      filesSearchView: 'list',
      searchQuery: 'needle',
      searchEntries: [],
      searching: false,
      searchHasMore: false,
      searchLimit: 200,
      searchMaxResults: 5000,
      searchPageSize: 200,
      searchIgnoredPaths: {},
      searchUseGitignore: {},
      filesNavigatorWidth: 260,
      fileNavigatorActiveWorkspaceId: undefined,
      searchTargetWorkspaceId: undefined,
    });
    vi.stubGlobal('digitalLife', {
      workspace: {
        searchFileNames: vi.fn(async () => ({
          ok: false,
          error: { code: 'IO', message: 'denied' },
        })),
      },
    });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('shows the failure alert instead of noResults when the only workspace search fails', async () => {
    renderShell();
    await waitFor(() => {
      expect(screen.getByRole('alert').textContent).toContain(t.searchFileFailed);
    });
    expect(screen.queryByText(t.noResults)).toBeNull();
  });
});
