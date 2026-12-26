import type { StoreState } from '../StoreState';
import { asWorkspaceID } from '../../../shared/branded';
import { clearError, captureError, invalidateCachedPathTree } from '../shared';
import { dropPendingEditorText } from '../cacheHelpers';
import type { StoreApi } from 'zustand';
import { createBrowserCleanupActions } from './browserCleanupActions';
import { createWorkspaceTreeActions } from './workspaceTreeActions';
import { createWorkspaceLifecycleActions } from './workspaceLifecycleActions';
import { renameTreeNodePaths, remapTreeExpansion, removeTreeNode } from './workspaceTreeRename';
import { persistField } from '../persisted/apply';
import { normalizeWorkspaceRelativePath, removeDirtyEditorPathTree } from '@utils/workspacePaths';
import { syncEditorDirtyPathsToServer } from '../editorDirtyPathsSync';
import { prunePathPrefix } from '../persisted/prune';
import { repairManualCollapsed } from '../persisted/parsers';
import { dropChildOrderUnder, remapChildOrderForRename } from '@features/file-tree/childOrder';
const SCOPE = 'workspace';

// Re-export for test convenience (tests import from workspaceActions)
export { type BrowserCleanupResult, stripWorkspaceFromBrowserState } from './browserCleanupHelpers';

function parentDirOfRelativePath(rawPath: string): string {
  const normalized = normalizeWorkspaceRelativePath(rawPath);
  const slash = normalized.lastIndexOf('/');
  return slash <= 0 ? '' : normalized.slice(0, slash);
}

/**
 * 按工作区路径刷新对应文件树：只刷新受影响相对路径所属的已加载父目录
 * （根路径仅在其已加载时刷新）；未加载目录跳过，展开时再读取。
 * 未提供工作区路径或找不到工作区时降级刷新当前工作区树。
 */
export async function refreshTreeByWorkspacePath(
  get: () => StoreState,
  workspacePath: string | undefined,
  affectedRelativePaths: string[],
) {
  if (!workspacePath) {
    await get().refreshWorkspaceTree();
    return;
  }
  const state = get();
  const ws = state.recentWorkspaces.find((r) => r.path === workspacePath);
  if (!ws) {
    await get().refreshWorkspaceTree();
    return;
  }
  if (state.workspaceTrees?.[ws.id] === undefined) {
    return;
  }
  const loaded = state.workspaceTreeLoadedDirs?.[ws.id] ?? {};
  const dirs = Array.from(new Set(affectedRelativePaths.map(parentDirOfRelativePath))).filter(
    (dir) => dir === '' || loaded[dir] === true,
  );
  if (dirs.length === 0) {
    return;
  }
  await get().refreshWorkspaceTreeDirs(asWorkspaceID(ws.id), workspacePath, dirs);
}

export type PostRenameOpenTarget =
  | { kind: 'openFileForWorkspace'; workspaceId: string; workspacePath: string; path: string }
  | { kind: 'openFile'; path: string };

/**
 * 决定重命名成功后是否重新打开被重命名的文件。
 * 若被重命名的正是当前打开文件，且已知其工作区路径，则用带显式工作区的
 * openFileForWorkspace（避免走无 path 的 readFile 依赖服务端 active workspace）；
 * 否则回退为无 path 的 openFile。
 */
export function resolvePostRenameOpenTarget(
  currentPath: string | undefined,
  relativePath: string,
  newName: string,
  workspacePath: string | undefined,
  recentWorkspaces: { id: string; path: string }[],
): PostRenameOpenTarget | null {
  if (!currentPath || currentPath !== relativePath) {
    return null;
  }
  const parts = currentPath.split('/');
  parts[parts.length - 1] = newName;
  const newPath = parts.join('/');
  const ws = workspacePath ? recentWorkspaces.find((r) => r.path === workspacePath) : undefined;
  if (ws && workspacePath) {
    return { kind: 'openFileForWorkspace', workspaceId: ws.id, workspacePath, path: newPath };
  }
  return { kind: 'openFile', path: newPath };
}

export function createWorkspaceActions(
  set: StoreApi<StoreState>['setState'],
  get: () => StoreState,
) {
  return {
    ...createBrowserCleanupActions(set, get),
    ...createWorkspaceTreeActions(set, get),
    ...createWorkspaceLifecycleActions(set, get),

    /**
     * [carryExpandedPathsForRename - 重命名后搬运文件树展开态 + 目录自定义顺序]
     * @reads uiSlice.expandedFileTreePaths, uiSlice.fileChildOrder
     * @writes 两者（内存 + 经 persistField 落盘）
     * @see workspaceTreeRename.ts → remapTreeExpansion
     * @see file-tree/childOrder.ts → remapChildOrderForRename
     */
    carryExpandedPathsForRename: (workspaceId: string, oldPath: string, newPath: string) =>
      set((state) => {
        const current = state.expandedFileTreePaths[workspaceId];
        const workspacePath = state.recentWorkspaces.find((w) => w.id === workspaceId)?.path;
        const remapped = current ? remapTreeExpansion(current, oldPath, newPath) : undefined;
        const currentOrder = state.fileChildOrder;
        const orderRemapped =
          workspacePath === undefined
            ? currentOrder
            : remapChildOrderForRename(currentOrder, workspacePath, oldPath, newPath);
        let expandedPatch: Partial<StoreState> = {};
        if (current && remapped && remapped !== current) {
          expandedPatch = persistField('adl:files.dirExpanded', {
            ...state.expandedFileTreePaths,
            [workspaceId]: remapped,
          });
        }
        const orderChanged = orderRemapped !== currentOrder;
        if (Object.keys(expandedPatch).length === 0 && !orderChanged) {
          return state;
        }
        return {
          ...expandedPatch,
          ...(orderChanged ? persistField('adl:files.childOrder', orderRemapped) : {}),
        };
      }),

    /**
     * [dropExpandedPathsUnder - 删除目录后剔除文件树展开态 + 目录自定义顺序]
     * @writes uiSlice.expandedFileTreePaths, uiSlice.fileChildOrder（内存 + 经 persistField 落盘）
     * @see persisted/prune.ts → prunePathPrefix（剔除路径自身及其子孙）
     * @see file-tree/childOrder.ts → dropChildOrderUnder
     */
    dropExpandedPathsUnder: (workspaceId: string, removedPath: string) =>
      set((state) => {
        const current = state.expandedFileTreePaths[workspaceId];
        const workspacePath = state.recentWorkspaces.find((w) => w.id === workspaceId)?.path;
        const expandedPruned = current
          ? prunePathPrefix(current.expanded, removedPath)
          : { value: {}, changed: false };
        const manualPruned = current
          ? prunePathPrefix<Record<string, true>>(current.manualCollapsed ?? {}, removedPath)
          : { value: {}, changed: false };
        const currentOrder = state.fileChildOrder;
        const orderPruned =
          workspacePath === undefined
            ? currentOrder
            : dropChildOrderUnder(currentOrder, workspacePath, removedPath);
        const expandedChanged = expandedPruned.changed || manualPruned.changed;
        const orderChanged = orderPruned !== currentOrder;
        if (!expandedChanged && !orderChanged) {
          return state;
        }
        return {
          ...(expandedChanged
            ? persistField('adl:files.dirExpanded', {
                ...state.expandedFileTreePaths,
                [workspaceId]: {
                  expanded: expandedPruned.value,
                  manualCollapsed: repairManualCollapsed(expandedPruned.value, manualPruned.value),
                },
              })
            : {}),
          ...(orderChanged ? persistField('adl:files.childOrder', orderPruned) : {}),
        };
      }),

    /**
     * [carryChangesExpandedPathsForRename - 重命名后搬运变更树展开态]
     * 文件侧 carryExpandedPathsForRename 的同构（键 adl:changes.dirExpanded + 表 expandedChangesTreePaths）。
     */
    carryChangesExpandedPathsForRename: (workspaceId: string, oldPath: string, newPath: string) =>
      set((state) => {
        const current = state.expandedChangesTreePaths[workspaceId];
        if (!current) {
          return state;
        }
        const remapped = remapTreeExpansion(current, oldPath, newPath);
        if (remapped === current) {
          return state;
        }
        return persistField('adl:changes.dirExpanded', {
          ...state.expandedChangesTreePaths,
          [workspaceId]: remapped,
        });
      }),

    /**
     * [dropChangesExpandedPathsUnder - 删除目录后剔除变更树展开态]
     * 文件侧 dropExpandedPathsUnder 的同构。
     */
    dropChangesExpandedPathsUnder: (workspaceId: string, removedPath: string) =>
      set((state) => {
        const current = state.expandedChangesTreePaths[workspaceId];
        if (!current) {
          return state;
        }
        const expandedPruned = prunePathPrefix(current.expanded, removedPath);
        const manualPruned = prunePathPrefix<Record<string, true>>(
          current.manualCollapsed ?? {},
          removedPath,
        );
        if (!expandedPruned.changed && !manualPruned.changed) {
          return state;
        }
        return persistField('adl:changes.dirExpanded', {
          ...state.expandedChangesTreePaths,
          [workspaceId]: {
            expanded: expandedPruned.value,
            manualCollapsed: repairManualCollapsed(expandedPruned.value, manualPruned.value),
          },
        });
      }),

    /**
     * [renameWorkspaceFile - 重命名工作区中的文件]
     * @reads editorSlice.selectedFilePath
     * @writes workspaceSlice.workspaceTrees (乐观重命名节点 + refreshTreeByWorkspacePath 静默校准)
     * @writes editorSlice.selectedFilePath, editorSlice.fileContent, editorSlice.openTabs (通过 openFile)
     * @see shared/ipc.ts → workspace.renameFile
     * @see mock-bridge.ts → workspace.renameFile
     * @see preview-bridge/index.ts → workspace.renameFile
     */
    renameWorkspaceFile: async (relativePath: string, newName: string, workspacePath?: string) => {
      clearError(get, SCOPE);
      // 改名后暂存键/磁盘路径会分叉：先把草稿落到旧路径，失败则中止改名，
      // 避免旧键草稿在改名后触发读盘失败 / 冲突卡，或内容丢失。
      const flush = await get().saveDirtyEditors();
      if (flush.failed > 0) {
        return;
      }
      const result = await window.digitalLife.workspace.renameFile(
        relativePath,
        newName,
        workspacePath,
      );
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        return;
      }
      const segments = relativePath.split('/');
      segments[segments.length - 1] = newName;
      const newPath = segments.join('/');
      const ws = workspacePath
        ? get().recentWorkspaces.find((r) => r.path === workspacePath)
        : undefined;
      if (ws) {
        const workspaceId = asWorkspaceID(ws.id);
        const tree = get().workspaceTrees[workspaceId];
        if (tree) {
          set({
            workspaceTrees: {
              ...get().workspaceTrees,
              [workspaceId]: renameTreeNodePaths(tree, relativePath, newPath),
            },
          });
        }
        // 展开态/目录顺序与 `workspaceTrees` 缓存无关：从变更面板改名时文件树可能尚未加载，
        // 仍必须搬运，否则子目录顺序键留在旧路径、父目录顺序仍是旧名字。
        get().carryExpandedPathsForRename(workspaceId, relativePath, newPath);
        get().carryChangesExpandedPathsForRename(ws.id, relativePath, newPath);
        if (get().filePreviewModeByPath[ws.id]?.[relativePath] !== undefined) {
          get().carryFilePreviewModeForRename(ws.id, relativePath, newPath);
        }
      }
      void refreshTreeByWorkspacePath(get, workspacePath, [relativePath, newPath]);
      const target = resolvePostRenameOpenTarget(
        get().selectedFilePath,
        relativePath,
        newName,
        workspacePath,
        get().recentWorkspaces,
      );
      if (target) {
        if (target.kind === 'openFileForWorkspace') {
          await get().openFileForWorkspace(target.workspaceId, target.workspacePath, target.path);
        } else {
          await get().openFile(target.path);
        }
      }
    },

    /**
     * [deleteWorkspaceFile - 删除工作区中的文件]
     * @reads editorSlice.selectedFilePath, editorSlice.openTabs
     * @writes workspaceSlice.workspaceTrees (乐观移除节点 + refreshTreeByWorkspacePath 校准)
     * @writes editorSlice.selectedFilePath, editorSlice.fileContent, editorSlice.openTabs
     * @see shared/ipc.ts → workspace.deleteFile
     * @see mock-bridge.ts → workspace.deleteFile
     * @see preview-bridge/index.ts → workspace.deleteFile
     */
    deleteWorkspaceFile: async (relativePath: string, workspacePath?: string) => {
      clearError(get, SCOPE);
      // 乐观更新：先从文件树移除节点，让 UI 立即反馈，再异步删除并以刷新校准结果。
      const ws = workspacePath
        ? get().recentWorkspaces.find((r) => r.path === workspacePath)
        : undefined;
      const workspaceId = ws ? asWorkspaceID(ws.id) : undefined;
      if (workspaceId && get().workspaceTrees[workspaceId]) {
        set({
          workspaceTrees: {
            ...get().workspaceTrees,
            [workspaceId]: removeTreeNode(get().workspaceTrees[workspaceId], relativePath),
          },
        });
      }
      const result = await window.digitalLife.workspace.deleteFile(relativePath, workspacePath);
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        // 删除失败：刷新受影响父目录以恢复乐观移除的节点。
        await refreshTreeByWorkspacePath(get, workspacePath, [relativePath]);
        return;
      }
      // 删除成功后：被删路径自身及子孙的标签一律关闭（收尾 F-19：
      // 此前仅精确路径匹配，删除文件夹时其下已打开文件的残留标签点击即跌入失败视图），
      // 再清空当前文件内容。路径归一化复用编辑器脏路径同口径。
      const normDeleted = normalizeWorkspaceRelativePath(relativePath);
      const isUnderDeleted = (p: string) => {
        const norm = normalizeWorkspaceRelativePath(p);
        return norm === normDeleted || norm.startsWith(`${normDeleted}/`);
      };
      set({
        openTabs: get().openTabs.filter((t) => !isUnderDeleted(t.path)),
      });
      // P4 F2/F12：删暂存草稿 + 脏标记（防下次 flush 复活文件）；
      // 选中/外部态按同一后代边界清理（P4 F12，归一化比较）。
      // P4 N3/L5：回落链——显式工作区 > 被删即选中文件所属 > 当前（未知条目不再默认清当前区）；
      // 缓存失效与暂存清理共用同一 dropWsId（此前两段回落不一致）。
      const selectedNow = get().selectedFilePath;
      const dropWsId =
        ws?.id ??
        (selectedNow !== undefined && normalizeWorkspaceRelativePath(selectedNow) === normDeleted
          ? get().selectedFileWorkspaceId
          : undefined) ??
        get().appInfo?.currentWorkspace?.id;
      // 失效被删路径（含后代）的文件/预览缓存，防旧内容复活。
      invalidateCachedPathTree(dropWsId ?? 'global', relativePath);
      // 删除成功后：剔除被删路径自身及其子孙的展开态（内存 + 落盘），
      // 否则内存与磁盘分叉、重启后回落旧路径（与重命名搬运同一不变量）。
      if (workspaceId && ws) {
        get().dropExpandedPathsUnder(workspaceId, relativePath);
        get().dropChangesExpandedPathsUnder(ws.id, relativePath);
      }
      if (dropWsId) {
        dropPendingEditorText(dropWsId, relativePath);
      }
      set((state: StoreState) => {
        const nextDirty = removeDirtyEditorPathTree(
          state.dirtyEditorPaths,
          dropWsId ?? 'global',
          relativePath,
        );
        let nextExternal = state.externalFileChange;
        if (nextExternal && isUnderDeleted(nextExternal.path)) {
          nextExternal = undefined;
        }
        const selectedGone =
          state.selectedFilePath !== undefined && isUnderDeleted(state.selectedFilePath);
        if (
          nextDirty.length === state.dirtyEditorPaths.length &&
          nextExternal === state.externalFileChange &&
          !selectedGone
        ) {
          return state;
        }
        syncEditorDirtyPathsToServer(state, nextDirty);
        return {
          dirtyEditorPaths: nextDirty,
          ...(selectedGone
            ? {
                selectedFilePath: undefined,
                fileContent: undefined,
                fileMedia: null,
                fileMediaLoading: false,
                fileLastModifiedAt: undefined,
                outline: [],
              }
            : {}),
          externalFileChange: nextExternal,
        };
      });
      await refreshTreeByWorkspacePath(get, workspacePath, [relativePath]);
    },

    /**
     * [moveWorkspaceFile - 移动工作区中的文件]
     * @writes workspaceSlice.workspaceTrees (通过 refreshTreeByWorkspacePath 静默校准)
     * @see shared/ipc.ts → workspace.moveFile
     * @see mock-bridge.ts → workspace.moveFile
     * @see preview-bridge/index.ts → workspace.moveFile
     */
    moveWorkspaceFile: async (relativePath: string, newPath: string, workspacePath?: string) => {
      clearError(get, SCOPE);
      // 同 rename：移动前先 flush，避免暂存键继续指向旧路径。
      const flush = await get().saveDirtyEditors();
      if (flush.failed > 0) {
        return false;
      }
      const result = await window.digitalLife.workspace.moveFile(
        relativePath,
        newPath,
        workspacePath,
      );
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        return false;
      }
      await refreshTreeByWorkspacePath(get, workspacePath, [relativePath, newPath]);
      return true;
    },

    /**
     * [moveWorkspaceFileAcross - 跨工作区移动文件/目录]
     * @writes workspaceSlice.workspaceTrees (源/目标两棵树分别静默校准)
     * @see shared/ipc.ts → workspace.moveFileAcross
     */
    moveWorkspaceFileAcross: async (input: {
      sourceWorkspacePath: string;
      sourceRelativePath: string;
      targetWorkspacePath: string;
      targetRelativePath: string;
    }) => {
      clearError(get, SCOPE);
      // 与同区移动同口径：先把脏编辑器落盘，避免暂存键继续指向旧路径。
      const flush = await get().saveDirtyEditors();
      if (flush.failed > 0) {
        return false;
      }
      const result = await window.digitalLife.workspace.moveFileAcross(input);
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        return false;
      }
      await refreshTreeByWorkspacePath(get, input.sourceWorkspacePath, [input.sourceRelativePath]);
      if (input.targetWorkspacePath !== input.sourceWorkspacePath) {
        await refreshTreeByWorkspacePath(get, input.targetWorkspacePath, [
          input.targetRelativePath,
        ]);
      }
      return true;
    },

    /**
     * [copyWorkspaceFileAcross - 跨工作区复制文件/目录]
     * @writes workspaceSlice.workspaceTrees (目标工作区树静默校准)
     * @see shared/ipc.ts → workspace.copyFileAcross
     */
    copyWorkspaceFileAcross: async (input: {
      sourceWorkspacePath: string;
      sourceRelativePath: string;
      targetWorkspacePath: string;
      targetRelativePath: string;
    }) => {
      clearError(get, SCOPE);
      const result = await window.digitalLife.workspace.copyFileAcross(input);
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        return false;
      }
      await refreshTreeByWorkspacePath(get, input.targetWorkspacePath, [input.targetRelativePath]);
      return true;
    },

    /**
     * [reorderSidebarWorkspaces - 重排侧栏非置顶工作区]
     * @writes workspaceSlice.recentWorkspaces（所有右侧面板共用该数组，顺序自动同步）
     * @see shared/ipc.ts → workspace.reorderSidebar
     */
    reorderSidebarWorkspaces: async (orderedIds: string[]) => {
      clearError(get, SCOPE);
      const result = await window.digitalLife.workspace.reorderSidebar(orderedIds);
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        return;
      }
      set({ recentWorkspaces: result.data });
    },

    /**
     * [duplicateWorkspaceFile - 复制工作区中的文件]
     * @writes workspaceSlice.workspaceTrees (通过 refreshTreeByWorkspacePath 静默校准)
     * @see shared/ipc.ts → workspace.duplicateFile
     * @see mock-bridge.ts → workspace.duplicateFile
     * @see preview-bridge/index.ts → workspace.duplicateFile
     */
    duplicateWorkspaceFile: async (
      srcRelativePath: string,
      dstRelativePath: string,
      workspacePath?: string,
    ) => {
      clearError(get, SCOPE);
      const flush = await get().saveDirtyEditors();
      if (flush.failed > 0) {
        return false;
      }
      const result = await window.digitalLife.workspace.duplicateFile(
        srcRelativePath,
        dstRelativePath,
        workspacePath,
      );
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        return false;
      }
      await refreshTreeByWorkspacePath(get, workspacePath, [dstRelativePath]);
      return true;
    },

    /**
     * [revealWorkspaceInFileManager - 在系统文件管理器中显示工作区目录]
     * @reads — 无
     * @writes — 无
     * @see shared/ipc.ts → workspace.revealInFileManager
     * @see mock-bridge.ts → workspace.revealInFileManager
     * @see preview-bridge/index.ts → workspace.revealInFileManager
     */
    revealWorkspaceInFileManager: async (workspacePath: string) => {
      clearError(get, SCOPE);
      const result = await window.digitalLife.workspace.revealInFileManager(workspacePath);
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
      }
    },

    /**
     * [refreshWorkspaceTree - 刷新当前工作区的文件树]
     * 只重载根与已加载目录（懒加载语义，不触发全量树扫描）。
     * @reads workspaceSlice.appInfo, workspaceSlice.workspaceTrees
     * @writes workspaceSlice.workspaceTrees
     * @see shared/ipc.ts → workspace.listTreeChildrenForWorkspace
     * @see mock-bridge.ts → workspace.listTreeChildrenForWorkspace
     * @see preview-bridge/index.ts → workspace.listTreeChildrenForWorkspace
     */
    refreshWorkspaceTree: async () => {
      clearError(get, SCOPE);
      const current = get().appInfo?.currentWorkspace;
      if (current?.id) {
        const ws = get().recentWorkspaces.find((entry) => entry.id === current.id);
        await get().refreshOneWorkspaceTree(
          asWorkspaceID(current.id),
          ws?.path ?? current.rootPath ?? current.path,
        );
        return;
      }
      await get().refreshAllWorkspaceTrees();
    },
  };
}
