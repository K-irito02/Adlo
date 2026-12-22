import type { StoreState } from './StoreState';
import { dirtyEditorPathsForServer } from '@utils/workspacePaths';

/**
 * 把前端按工作区隔离的脏编辑标记同步给后端补丁安全校验。
 * 后端只校验当前工作区，因此只上报当前工作区作用域内的相对路径。
 */
export function syncEditorDirtyPathsToServer(
  state: Pick<StoreState, 'appInfo'>,
  dirtyEditorPaths: string[],
): void {
  void window.digitalLife.workspace.setEditorDirtyPaths(
    dirtyEditorPathsForServer(dirtyEditorPaths, state.appInfo?.currentWorkspace?.id),
  );
}
