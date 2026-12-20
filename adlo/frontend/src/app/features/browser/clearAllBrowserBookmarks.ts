import { useAppStore } from '@stores/slicedStore';

/** 清空工作区与自建目录的全部书签，并清理遗留的孤立书签条目。 */
export function clearAllBrowserBookmarks(): void {
  const state = useAppStore.getState();
  state.browserClearAllFolderBookmarks();
  state.browserClearAllWorkspaceBookmarks();
  state.browserRemoveOrphanedBookmarks();
}
