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
        selectedFileWorkspaceId: WS,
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

  it('does not auto-expand the same relative path when active workspace switches away from the selected file workspace', () => {
    const MAIN = 'workspace_main';
    const SLOT1 = 'workspace_slot1';
    useAppStore.setState({ expandedFileTreePaths: { [MAIN]: { expanded: { src: true } } } });
    const expandFileTreePathChain = (workspaceId: string, path: string) =>
      useAppStore.getState().expandFileTreePathChain(workspaceId, path);
    const { rerender } = renderHook(
      ({
        activeWorkspaceId,
        selectedFileWorkspaceId,
        selectedFilePath,
      }: {
        activeWorkspaceId: string;
        selectedFileWorkspaceId: string;
        selectedFilePath: string;
      }) => {
        useFileTreeSelectionExpansion({
          navigatorMode: 'tree',
          activeWorkspaceId,
          selectedFileWorkspaceId,
          selectedFilePath,
          expandFileTreePathChain,
        });
      },
      {
        initialProps: {
          activeWorkspaceId: MAIN,
          selectedFileWorkspaceId: MAIN,
          selectedFilePath: 'src/a.ts',
        },
      },
    );
    expect(useAppStore.getState().expandedFileTreePaths[MAIN]?.expanded).toEqual({ src: true });

    // 点击另一个工作区标题只切换 activeWorkspaceId；选中文件仍属于 main。
    rerender({
      activeWorkspaceId: SLOT1,
      selectedFileWorkspaceId: MAIN,
      selectedFilePath: 'src/a.ts',
    });
    expect(useAppStore.getState().expandedFileTreePaths[SLOT1]).toBeUndefined();

    // 只有选中文件真正属于 slot-1 时才自动展开 slot-1 祖先链。
    rerender({
      activeWorkspaceId: SLOT1,
      selectedFileWorkspaceId: SLOT1,
      selectedFilePath: 'src/a.ts',
    });
    expect(useAppStore.getState().expandedFileTreePaths[SLOT1]?.expanded).toEqual({ src: true });
  });
});
