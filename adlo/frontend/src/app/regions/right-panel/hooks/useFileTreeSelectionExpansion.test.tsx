import { beforeEach, describe, expect, it } from 'vitest';
import { renderHook } from '@testing-library/react';
import { useAppStore } from '@stores/slicedStore';
import { flushCrossSliceWrites } from '@stores/storageHelpers';
import { useFileTreeSelectionExpansion } from './useFileTreeSelectionExpansion';

const WS = 'workspace_tree_selection';
const DIR_KEY = 'adl:files.dirExpanded';

function expanded() {
  return useAppStore.getState().expandedFileTreePaths[WS]?.expanded ?? {};
}

function renderSelection(initialMode: 'tree' | 'search' | 'outline', initialPath: string) {
  const expandFileTreePathChain = (workspaceId: string, path: string) =>
    useAppStore.getState().expandFileTreePathChain(workspaceId, path);
  return renderHook(
    ({ navigatorMode, selectedFilePath }) => {
      useFileTreeSelectionExpansion({
        navigatorMode,
        activeWorkspaceId: WS,
        selectedFilePath,
        expandFileTreePathChain,
      });
    },
    { initialProps: { navigatorMode: initialMode, selectedFilePath: initialPath } },
  );
}

describe('useFileTreeSelectionExpansion', () => {
  beforeEach(() => {
    localStorage.clear();
    useAppStore.setState({ expandedFileTreePaths: {} });
  });

  it('expands ancestors when selection changes inside tree mode', () => {
    const { rerender } = renderSelection('tree', 'src/a.ts');
    expect(expanded()).toEqual({ src: true });

    rerender({ navigatorMode: 'tree', selectedFilePath: 'docs/guide/b.md' });
    flushCrossSliceWrites();
    expect(expanded()).toMatchObject({ src: true, docs: true, 'docs/guide': true });
  });

  it('does not mutate file-tree expansion for search-mode result clicks or switching back to tree', () => {
    const { rerender } = renderSelection('search', 'docs/guide/a.md');
    expect(expanded()).toEqual({});
    expect(localStorage.getItem(DIR_KEY)).toBeNull();

    rerender({ navigatorMode: 'search', selectedFilePath: 'src/deep/b.ts' });
    expect(expanded()).toEqual({});
    expect(localStorage.getItem(DIR_KEY)).toBeNull();

    rerender({ navigatorMode: 'tree', selectedFilePath: 'src/deep/b.ts' });
    expect(expanded()).toEqual({});
    expect(localStorage.getItem(DIR_KEY)).toBeNull();
  });

  it('does not mutate file-tree expansion for outline-mode selection changes', () => {
    const { rerender } = renderSelection('outline', 'src/a.ts');
    rerender({ navigatorMode: 'outline', selectedFilePath: 'nested/dir/b.ts' });
    expect(expanded()).toEqual({});
  });
});
