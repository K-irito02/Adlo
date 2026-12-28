import { useEffect, useRef } from 'react';
import type { FilesNavigatorMode } from '@stores/types';

interface UseFileTreeSelectionExpansionInput {
  navigatorMode: FilesNavigatorMode;
  activeWorkspaceId: string | undefined;
  selectedFileWorkspaceId: string | undefined;
  selectedFilePath: string | undefined;
  expandFileTreePathChain: (workspaceId: string, path: string) => { blocked: string[] };
}

/**
 * 文件树模式下选中文件变化时展开其祖先链（手动折叠的祖先由 slice 的 blocked 语义保留）。
 *
 * 检索 / 大纲模式只记录上次选中、不写文件树展开状态：检索结果点击等属于另一视图的选择，
 * 不能污染 `expandedFileTreePaths`，切入或切回文件树时也不补展开。
 */
export function useFileTreeSelectionExpansion(input: UseFileTreeSelectionExpansionInput): void {
  const {
    navigatorMode,
    activeWorkspaceId,
    selectedFileWorkspaceId,
    selectedFilePath,
    expandFileTreePathChain,
  } = input;
  const previousSelectionRef = useRef<string | null>(null);

  useEffect(() => {
    // 当前实现只在选中文件属于当前工作区时自动展开：只切换 activeWorkspaceId
    // （点击工作区标题）时，不能把另一个工作区选中文件的相对路径祖先链展开到新工作区。
    if (!activeWorkspaceId || !selectedFilePath || selectedFileWorkspaceId !== activeWorkspaceId) {
      previousSelectionRef.current = null;
      return;
    }
    const currentSelection = `${activeWorkspaceId}\0${selectedFilePath}`;
    const previousSelection = previousSelectionRef.current;
    previousSelectionRef.current = currentSelection;
    if (navigatorMode !== 'tree' || previousSelection === currentSelection) {
      return;
    }
    expandFileTreePathChain(activeWorkspaceId, selectedFilePath);
  }, [
    navigatorMode,
    activeWorkspaceId,
    selectedFileWorkspaceId,
    selectedFilePath,
    expandFileTreePathChain,
  ]);
}
