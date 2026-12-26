import type { StoreApi } from 'zustand';
import type { StoreState } from '../StoreState';
import type { WorkspaceTreeNode } from '@adlo/kernel';
import type { WorkspaceID } from '../../../shared/branded';
import { asWorkspaceID } from '../../../shared/branded';
import { batchExpandAll, expandSingle } from '../shared';
import { applyLoadedDirPrune } from '../persisted/pruneWiring';
import {
  findTreeNode,
  normalizeTreeDirPath,
  pruneLoadedDirMap,
  treeDirDepth,
  updateDirectoryChildren,
} from '../treeLazy';

type ChildrenResult =
  | { ok: true; data: WorkspaceTreeNode[] }
  | { ok: false; error: { code: string; message: string } };

async function requestTreeChildren(
  workspacePath: string,
  relativePath: string,
): Promise<ChildrenResult> {
  try {
    const result = await window.digitalLife.workspace.listTreeChildrenForWorkspace(
      workspacePath,
      relativePath,
    );
    if (result.ok && Array.isArray(result.data?.children)) {
      return { ok: true, data: result.data.children };
    }
    if (result.ok) {
      return {
        ok: false,
        error: { code: 'INVALID_PAYLOAD', message: 'malformed tree children payload' },
      };
    }
    return result;
  } catch (error) {
    return {
      ok: false,
      error: {
        code: 'INTERNAL_ERROR',
        message: error instanceof Error ? error.message : String(error),
      },
    };
  }
}

function workspaceStillExists(state: StoreState, workspaceId: string): boolean {
  return (
    state.recentWorkspaces.some((entry) => entry.id === workspaceId && !entry.removedFromSidebar) ||
    state.externalFileRoots[workspaceId] !== undefined ||
    state.appInfo?.currentWorkspace?.id === workspaceId
  );
}

function childDirPaths(children: readonly WorkspaceTreeNode[]): Set<string> {
  return new Set(children.filter((node) => node.kind === 'directory').map((node) => node.path));
}

/**
 * Workspace tree-loading and navigation-expansion actions.
 * 文件树按目录懒加载：根/目录子项按需读取（无节点预算），展开、刷新与展开全部只触达所需目录。
 */
export function createWorkspaceTreeActions(
  set: StoreApi<StoreState>['setState'],
  get: () => StoreState,
) {
  const loadWorkspaceRoot = async (
    workspaceId: WorkspaceID,
    workspacePath: string,
  ): Promise<boolean> => {
    const before = get();
    if (
      before.workspaceTrees[workspaceId] !== undefined ||
      before.workspaceTreeLoading[workspaceId] === true
    ) {
      return false;
    }
    set({
      workspaceTreeLoading: { ...get().workspaceTreeLoading, [workspaceId]: true },
      workspaceTreeErrors: { ...get().workspaceTreeErrors, [workspaceId]: undefined },
    });
    const result = await requestTreeChildren(workspacePath, '');
    if (!workspaceStillExists(get(), workspaceId)) {
      return false;
    }
    if (!result.ok) {
      set({
        workspaceTreeLoading: { ...get().workspaceTreeLoading, [workspaceId]: false },
        workspaceTreeErrors: {
          ...get().workspaceTreeErrors,
          [workspaceId]: result.error.message,
        },
      });
      return false;
    }
    set({
      workspaceTrees: { ...get().workspaceTrees, [workspaceId]: result.data },
      workspaceTreeLoadedDirs: { ...get().workspaceTreeLoadedDirs, [workspaceId]: { '': true } },
      workspaceTreeDirLoading: {
        ...get().workspaceTreeDirLoading,
        [workspaceId]: { '': false },
      },
      workspaceTreeDirErrors: {
        ...get().workspaceTreeDirErrors,
        [workspaceId]: { '': undefined },
      },
      workspaceTreeLoading: { ...get().workspaceTreeLoading, [workspaceId]: false },
      workspaceTreeErrors: { ...get().workspaceTreeErrors, [workspaceId]: undefined },
    });
    applyLoadedDirPrune(workspaceId, '', childDirPaths(result.data));
    return true;
  };

  return {
    /**
     * [loadWorkspaceTree - 懒加载指定工作区的根目录直接子项]
     * @reads workspaceSlice.workspaceTrees, workspaceSlice.workspaceTreeLoading
     * @writes workspaceSlice.workspaceTrees, workspaceSlice.workspaceTreeLoadedDirs,
     *         workspaceSlice.workspaceTreeDirLoading, workspaceSlice.workspaceTreeDirErrors,
     *         workspaceSlice.workspaceTreeLoading, workspaceSlice.workspaceTreeErrors
     * @see shared/ipc.ts → workspace.listTreeChildrenForWorkspace
     */
    loadWorkspaceTree: async (workspaceId: WorkspaceID, workspacePath: string) => {
      await loadWorkspaceRoot(workspaceId, workspacePath);
    },

    /**
     * [loadWorkspaceDir - 按需加载单个目录的全部直接子项]
     * 已加载/加载中直接跳过；未找到节点（父目录未加载或目录已删）不发起请求。
     * @reads workspaceSlice.workspaceTrees, workspaceSlice.workspaceTreeLoadedDirs,
     *        workspaceSlice.workspaceTreeDirLoading
     * @writes workspaceSlice.workspaceTrees, workspaceSlice.workspaceTreeLoadedDirs,
     *         workspaceSlice.workspaceTreeDirLoading, workspaceSlice.workspaceTreeDirErrors
     */
    loadWorkspaceDir: async (
      workspaceId: WorkspaceID,
      workspacePath: string,
      relativePath: string,
    ) => {
      const dirPath = normalizeTreeDirPath(relativePath);
      if (!dirPath) {
        await get().loadWorkspaceTree(workspaceId, workspacePath);
        return;
      }
      const state = get();
      if (state.workspaceTrees[workspaceId] === undefined) {
        return;
      }
      if (state.workspaceTreeLoadedDirs[workspaceId]?.[dirPath]) {
        return;
      }
      if (state.workspaceTreeDirLoading[workspaceId]?.[dirPath]) {
        return;
      }
      const node = findTreeNode(state.workspaceTrees[workspaceId], dirPath);
      if (!node || node.kind !== 'directory') {
        return;
      }
      set({
        workspaceTreeDirLoading: {
          ...get().workspaceTreeDirLoading,
          [workspaceId]: { ...(get().workspaceTreeDirLoading[workspaceId] ?? {}), [dirPath]: true },
        },
        workspaceTreeDirErrors: {
          ...get().workspaceTreeDirErrors,
          [workspaceId]: {
            ...(get().workspaceTreeDirErrors[workspaceId] ?? {}),
            [dirPath]: undefined,
          },
        },
      });
      const result = await requestTreeChildren(workspacePath, dirPath);
      if (!workspaceStillExists(get(), workspaceId)) {
        return;
      }
      if (!result.ok) {
        set({
          workspaceTreeDirLoading: {
            ...get().workspaceTreeDirLoading,
            [workspaceId]: {
              ...(get().workspaceTreeDirLoading[workspaceId] ?? {}),
              [dirPath]: false,
            },
          },
          workspaceTreeDirErrors: {
            ...get().workspaceTreeDirErrors,
            [workspaceId]: {
              ...(get().workspaceTreeDirErrors[workspaceId] ?? {}),
              [dirPath]: result.error.message,
            },
          },
        });
        return;
      }
      const latestTree = get().workspaceTrees[workspaceId];
      if (!latestTree) {
        return;
      }
      const nextTree = updateDirectoryChildren(latestTree, dirPath, result.data);
      if (nextTree === latestTree) {
        set({
          workspaceTreeDirLoading: {
            ...get().workspaceTreeDirLoading,
            [workspaceId]: {
              ...(get().workspaceTreeDirLoading[workspaceId] ?? {}),
              [dirPath]: false,
            },
          },
        });
        return;
      }
      const nextLoadedDirs = pruneLoadedDirMap(
        { ...(get().workspaceTreeLoadedDirs[workspaceId] ?? {}), [dirPath]: true },
        dirPath,
        result.data,
      );
      set({
        workspaceTrees: { ...get().workspaceTrees, [workspaceId]: nextTree },
        workspaceTreeLoadedDirs: {
          ...get().workspaceTreeLoadedDirs,
          [workspaceId]: nextLoadedDirs,
        },
        workspaceTreeDirLoading: {
          ...get().workspaceTreeDirLoading,
          [workspaceId]: {
            ...(get().workspaceTreeDirLoading[workspaceId] ?? {}),
            [dirPath]: false,
          },
        },
        workspaceTreeDirErrors: {
          ...get().workspaceTreeDirErrors,
          [workspaceId]: {
            ...(get().workspaceTreeDirErrors[workspaceId] ?? {}),
            [dirPath]: undefined,
          },
        },
      });
      applyLoadedDirPrune(workspaceId, dirPath, childDirPaths(result.data));
    },

    /**
     * [ensureWorkspacePathLoaded - 按目标路径链逐级加载所需目录]
     * 确保根与目标路径各祖先目录的直接子项已加载（大小写不敏感逐段匹配）；
     * 返回按树上规范大小写拼出的相对路径，找不到或加载失败返回 null。
     * 只走按目录懒加载接口，不触发全量树扫描。
     */
    ensureWorkspacePathLoaded: async (
      workspaceId: WorkspaceID,
      workspacePath: string,
      relPath: string,
      targetKind: 'directory' | 'file' | 'any' = 'any',
    ) => {
      const normalized = normalizeTreeDirPath(relPath);
      if (!normalized) {
        return null;
      }
      const segments = normalized.split('/').filter(Boolean);
      if (segments.length === 0) {
        return null;
      }
      if (get().workspaceTrees[workspaceId] === undefined) {
        await get().loadWorkspaceTree(workspaceId, workspacePath);
      }
      const canonical: string[] = [];
      const lastIndex = segments.length - 1;
      for (let index = 0; index < segments.length; index += 1) {
        const state = get();
        const roots = state.workspaceTrees[workspaceId];
        if (!roots) {
          return null;
        }
        let children: readonly WorkspaceTreeNode[];
        if (index === 0) {
          children = roots;
        } else {
          const parentPath = canonical.join('/');
          if (state.workspaceTreeLoadedDirs[workspaceId]?.[parentPath] !== true) {
            await get().loadWorkspaceDir(workspaceId, workspacePath, parentPath);
            const after = get();
            if (after.workspaceTreeLoadedDirs[workspaceId]?.[parentPath] !== true) {
              return null;
            }
            children =
              findTreeNode(after.workspaceTrees[workspaceId] ?? [], parentPath)?.children ?? [];
          } else {
            children = findTreeNode(roots, parentPath)?.children ?? [];
          }
        }
        const segment = segments[index];
        const child = children.find((node) => node.name.toLowerCase() === segment.toLowerCase());
        if (!child) {
          return null;
        }
        if (index < lastIndex && child.kind !== 'directory') {
          return null;
        }
        if (index === lastIndex) {
          if (targetKind === 'directory' && child.kind !== 'directory') {
            return null;
          }
          if (targetKind === 'file' && child.kind !== 'file') {
            return null;
          }
        }
        canonical.push(child.name);
      }
      return canonical.join('/');
    },

    /**
     * [refreshWorkspaceTreeDirs - 只刷新指定目录集合（根为空串；未加载目录跳过）]
     * watcher 批次按受影响父目录调用；保留其它已加载目录与展开态，不触达未加载目录。
     * 根刷新失败记 workspaceTreeErrors；子目录失败记 workspaceTreeDirErrors 并清除已加载标记
     * （折叠后重新展开即可重试）。
     */
    refreshWorkspaceTreeDirs: async (
      workspaceId: WorkspaceID,
      workspacePath: string,
      dirPaths: string[],
    ) => {
      const uniquePaths = Array.from(new Set(dirPaths.map(normalizeTreeDirPath))).sort(
        (left, right) => treeDirDepth(left) - treeDirDepth(right),
      );
      if (uniquePaths.length === 0) {
        return;
      }
      const previouslyLoaded = new Set(
        Object.keys(get().workspaceTreeLoadedDirs[workspaceId] ?? {}),
      );
      if (uniquePaths.includes('')) {
        const rootResult = await requestTreeChildren(workspacePath, '');
        if (!workspaceStillExists(get(), workspaceId)) {
          return;
        }
        if (!rootResult.ok) {
          set({
            workspaceTreeErrors: {
              ...get().workspaceTreeErrors,
              [workspaceId]: rootResult.error.message,
            },
            workspaceTreeLoading: { ...get().workspaceTreeLoading, [workspaceId]: false },
          });
          return;
        }
        const previousTree = get().workspaceTrees[workspaceId];
        const nextRootTree = previousTree
          ? updateDirectoryChildren(previousTree, '', rootResult.data)
          : rootResult.data;
        set({
          workspaceTrees: { ...get().workspaceTrees, [workspaceId]: nextRootTree },
          workspaceTreeLoadedDirs: {
            ...get().workspaceTreeLoadedDirs,
            [workspaceId]: pruneLoadedDirMap(
              { ...(get().workspaceTreeLoadedDirs[workspaceId] ?? {}), '': true },
              '',
              rootResult.data,
            ),
          },
          workspaceTreeDirLoading: {
            ...get().workspaceTreeDirLoading,
            [workspaceId]: {
              ...(get().workspaceTreeDirLoading[workspaceId] ?? {}),
              '': false,
            },
          },
          workspaceTreeDirErrors: {
            ...get().workspaceTreeDirErrors,
            [workspaceId]: {
              ...(get().workspaceTreeDirErrors[workspaceId] ?? {}),
              '': undefined,
            },
          },
          workspaceTreeLoading: { ...get().workspaceTreeLoading, [workspaceId]: false },
          workspaceTreeErrors: { ...get().workspaceTreeErrors, [workspaceId]: undefined },
        });
        applyLoadedDirPrune(workspaceId, '', childDirPaths(rootResult.data));
      }
      for (const dirPath of uniquePaths) {
        if (dirPath === '') {
          continue;
        }
        if (!previouslyLoaded.has(dirPath)) {
          continue;
        }
        if (!workspaceStillExists(get(), workspaceId)) {
          return;
        }
        if (get().workspaceTrees[workspaceId] === undefined) {
          continue;
        }
        const result = await requestTreeChildren(workspacePath, dirPath);
        if (!workspaceStillExists(get(), workspaceId)) {
          return;
        }
        if (!result.ok) {
          const currentLoaded = { ...(get().workspaceTreeLoadedDirs[workspaceId] ?? {}) };
          delete currentLoaded[dirPath];
          set({
            workspaceTreeLoadedDirs: {
              ...get().workspaceTreeLoadedDirs,
              [workspaceId]: currentLoaded,
            },
            workspaceTreeDirLoading: {
              ...get().workspaceTreeDirLoading,
              [workspaceId]: {
                ...(get().workspaceTreeDirLoading[workspaceId] ?? {}),
                [dirPath]: false,
              },
            },
            workspaceTreeDirErrors: {
              ...get().workspaceTreeDirErrors,
              [workspaceId]: {
                ...(get().workspaceTreeDirErrors[workspaceId] ?? {}),
                [dirPath]: result.error.message,
              },
            },
          });
          continue;
        }
        const latestTree = get().workspaceTrees[workspaceId];
        if (!latestTree) {
          continue;
        }
        const nextTree = updateDirectoryChildren(latestTree, dirPath, result.data);
        if (nextTree === latestTree) {
          const currentLoaded = { ...(get().workspaceTreeLoadedDirs[workspaceId] ?? {}) };
          delete currentLoaded[dirPath];
          set({
            workspaceTreeLoadedDirs: {
              ...get().workspaceTreeLoadedDirs,
              [workspaceId]: currentLoaded,
            },
          });
          continue;
        }
        const nextLoadedDirs = pruneLoadedDirMap(
          { ...(get().workspaceTreeLoadedDirs[workspaceId] ?? {}), [dirPath]: true },
          dirPath,
          result.data,
        );
        set({
          workspaceTrees: { ...get().workspaceTrees, [workspaceId]: nextTree },
          workspaceTreeLoadedDirs: {
            ...get().workspaceTreeLoadedDirs,
            [workspaceId]: nextLoadedDirs,
          },
          workspaceTreeDirLoading: {
            ...get().workspaceTreeDirLoading,
            [workspaceId]: {
              ...(get().workspaceTreeDirLoading[workspaceId] ?? {}),
              [dirPath]: false,
            },
          },
          workspaceTreeDirErrors: {
            ...get().workspaceTreeDirErrors,
            [workspaceId]: {
              ...(get().workspaceTreeDirErrors[workspaceId] ?? {}),
              [dirPath]: undefined,
            },
          },
        });
        applyLoadedDirPrune(workspaceId, dirPath, childDirPaths(result.data));
      }
    },

    /**
     * [restoreExpandedWorkspaceDirs - 按持久化展开态逐级加载目录链]
     * 仅加载已展开路径及其祖先目录的子项；未持久化展开的目录保持未加载。
     */
    restoreExpandedWorkspaceDirs: async (workspaceId: WorkspaceID, workspacePath: string) => {
      const expanded = get().expandedFileTreePaths[workspaceId]?.expanded ?? {};
      const paths = Array.from(
        new Set(
          Object.keys(expanded)
            .filter((path) => expanded[path])
            .map((path) => normalizeTreeDirPath(path))
            .filter(Boolean),
        ),
      ).sort((left, right) => treeDirDepth(left) - treeDirDepth(right));
      for (const path of paths) {
        if (!workspaceStillExists(get(), workspaceId)) {
          return;
        }
        const segments = path.split('/');
        let prefix = '';
        for (const segment of segments) {
          prefix = prefix ? `${prefix}/${segment}` : segment;
          await get().loadWorkspaceDir(workspaceId, workspacePath, prefix);
        }
      }
    },

    /**
     * [toggleWorkspaceTreeInFileNav - 切换工作区在文件导航中的展开状态]
     * @reads workspaceSlice.workspaceTreeExpandedInFileNav
     * @writes workspaceSlice.workspaceTreeExpandedInFileNav
     * @see — 无桥接调用
     */
    toggleWorkspaceTreeInFileNav: (workspaceId: WorkspaceID) => {
      const current = get().workspaceTreeExpandedInFileNav;
      get().setWorkspaceTreeExpandedInFileNav({
        ...current,
        [workspaceId]: !current[workspaceId],
      });
    },

    /**
     * [expandWorkspaceTreeInFileNav - 展开指定工作区的文件树]
     * 展开时仅加载根目录直接子项；随后恢复该工作区已持久化展开的目录链。
     * @reads workspaceSlice.workspaceTreeExpandedInFileNav, workspaceSlice.workspaceTrees,
     *        uiSlice.expandedFileTreePaths
     * @writes workspaceSlice.workspaceTreeExpandedInFileNav, workspaceSlice.workspaceTrees (通过 loadWorkspaceTree/loadWorkspaceDir)
     */
    expandWorkspaceTreeInFileNav: async (workspaceId: WorkspaceID, workspacePath: string) => {
      const state = get();
      await expandSingle(
        state.workspaceTreeExpandedInFileNav,
        workspaceId,
        (next) => get().setWorkspaceTreeExpandedInFileNav(next),
        state.workspaceTrees[workspaceId] !== undefined,
        () => get().loadWorkspaceTree(workspaceId, workspacePath),
      );
      if (
        get().workspaceTreeExpandedInFileNav[workspaceId] &&
        get().workspaceTrees[workspaceId] !== undefined
      ) {
        await get().restoreExpandedWorkspaceDirs(workspaceId, workspacePath);
      }
    },

    /**
     * [refreshOneWorkspaceTree - 刷新单个工作区的文件树]
     * 只重载根与当前已加载目录（保留展开态），不扫描未加载目录、不调用全量树接口。
     * @param silent 为 true 时视为静默刷新（仅更新数据），不触发该工作区刷新图标旋转
     * @reads workspaceSlice.workspaceTreeLoadedDirs, workspaceSlice.workspaceTrees
     * @writes workspaceSlice.workspaceTrees, workspaceSlice.workspaceTreeLoadedDirs,
     *         workspaceSlice.workspaceTreeDirLoading, workspaceSlice.workspaceTreeDirErrors,
     *         workspaceSlice.workspaceTreeRefreshing, workspaceSlice.workspaceTreeErrors
     * @see shared/ipc.ts → workspace.listTreeChildrenForWorkspace
     */
    refreshOneWorkspaceTree: async (
      workspaceId: WorkspaceID,
      workspacePath: string,
      options?: { silent?: boolean },
    ) => {
      const silent = options?.silent ?? false;
      if (!silent) {
        set({
          workspaceTreeRefreshing: { ...get().workspaceTreeRefreshing, [workspaceId]: true },
          workspaceTreeErrors: { ...get().workspaceTreeErrors, [workspaceId]: undefined },
        });
      }
      try {
        const loadedDirs = Object.keys(get().workspaceTreeLoadedDirs[workspaceId] ?? {})
          .filter(Boolean)
          .sort((left, right) => treeDirDepth(left) - treeDirDepth(right));
        await get().refreshWorkspaceTreeDirs(workspaceId, workspacePath, ['', ...loadedDirs]);
      } catch (error) {
        if (workspaceStillExists(get(), workspaceId)) {
          set({
            workspaceTreeErrors: {
              ...get().workspaceTreeErrors,
              [workspaceId]: error instanceof Error ? error.message : String(error),
            },
          });
        }
      } finally {
        if (!silent) {
          set({
            workspaceTreeRefreshing: { ...get().workspaceTreeRefreshing, [workspaceId]: false },
          });
        }
      }
    },

    /**
     * [refreshAllWorkspaceTrees - 刷新所有已展开工作区的文件树]
     * 仅刷新已展开工作区的根与已加载目录（懒加载语义，无全量扫描）。
     * @reads workspaceSlice.workspaceTreeExpandedInFileNav, workspaceSlice.recentWorkspaces
     * @writes workspaceSlice.refreshingAllWorkspaces, workspaceSlice.workspaceTrees (通过 refreshOneWorkspaceTree)
     */
    refreshAllWorkspaceTrees: async () => {
      const state = get();
      const expandedIds = Object.entries(state.workspaceTreeExpandedInFileNav)
        .filter(([, expanded]) => expanded)
        .map(([id]) => id);
      if (expandedIds.length === 0) {
        return;
      }
      set({ refreshingAllWorkspaces: true });
      try {
        await Promise.allSettled(
          expandedIds.map((id) => {
            const ws = state.recentWorkspaces.find((r) => r.id === id);
            if (!ws) {
              return Promise.resolve();
            }
            return get().refreshOneWorkspaceTree(asWorkspaceID(id), ws.path, { silent: true });
          }),
        );
      } finally {
        set({ refreshingAllWorkspaces: false });
      }
    },

    /**
     * [expandAllWorkspaceTreesInFileNav - 展开全部工作区（仅第一层）]
     * 只展开每个已添加工作区并加载其根目录直接子项，不递归加载/展开子目录。
     * @reads workspaceSlice.recentWorkspaces, workspaceSlice.workspaceTreeExpandedInFileNav,
     *        workspaceSlice.workspaceTrees
     * @writes workspaceSlice.workspaceTreeExpandedInFileNav, workspaceSlice.workspaceTrees (通过 loadWorkspaceTree)
     */
    expandAllWorkspaceTreesInFileNav: async () => {
      const state = get();
      await batchExpandAll(
        state.recentWorkspaces,
        state.workspaceTreeExpandedInFileNav,
        (next) => get().setWorkspaceTreeExpandedInFileNav(next),
        (entry) => get().loadWorkspaceTree(asWorkspaceID(entry.id), entry.path),
        (id) => get().workspaceTrees[id] !== undefined,
      );
    },

    /**
     * [collapseAllWorkspaceTreesInFileNav - 折叠文件导航中所有工作区的树]
     * @reads — 无
     * @writes workspaceSlice.workspaceTreeExpandedInFileNav
     * @see — 无桥接调用
     */
    collapseAllWorkspaceTreesInFileNav: () => {
      get().setWorkspaceTreeExpandedInFileNav({});
    },
  };
}
