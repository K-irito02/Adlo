import type { StoreState } from '../StoreState';
import type { RecentWorkspaceEntry, WorkspaceTreeNode } from '@adlo/kernel';
import type { AppPreferencePatch } from '../../../shared/ipc-types.generated';
import { workspaceRequestSeq, queueLowPriorityRefresh, clearError, captureError } from '../shared';
import { clearedChangePreviewState } from '../cacheHelpers';
import { buildGitSnapshotSyncPatch } from '../gitSnapshotSync';
import { resolveCurrentTheme } from '@shared/resolveTheme';
import { isTauriShell } from '../../../tauri-bridge';
import { asWorkspaceID } from '../../../shared/branded';
import { runWithConcurrency } from '../../shared/asyncUtils';
import { computeLoadPhases } from './workspaceLoadOrder';
import { syncNewWorkspacesToNaturalOrder } from './workspaceNaturalOrderSync';
import { mergePrefPatches } from './preferencePatchMerge';
import { applyLoadedDirPrune, applyWorkspacePrune } from '../persisted/pruneWiring';
import type { StoreApi } from 'zustand';
// 只导入 settings 命名空间而非全量语言包索引（Closing L-1：减小 action chunk 体积）。
import { settingsZh } from '../../i18n/zh-CN/settings';
import { settingsEn } from '../../i18n/en-US/settings';
import { resolveAppLanguage } from '../../i18n/resolveLanguage';
import { allowlistOrigins } from '@shared/originWhitelist';
const SCOPE = 'general';

/**
 * 会话覆盖提示文案（Phase 4 F3）：设置面板经 fire-and-forget 调用
 * `updatePreferences`（见 `useSettingsPanelProps`），UI 层无法 await 结果，
 * 故提示必须在此统一弹。文案取静态语言包（与当前语言一致），不走 hook。
 */
function sessionOverrideNotice(get: () => StoreState, patch?: AppPreferencePatch): string {
  // 本次补丁若改了语言，按用户刚选的语言出提示（Closing M-5），否则跟随旧 appInfo。
  const locale = resolveAppLanguage(patch?.language ?? get().appInfo?.config.language);
  const dict = locale === 'en-US' ? settingsEn : settingsZh;
  return dict.settingsSessionOverrideTakesEffectOnRestart;
}

/**
 * 批量累加辅助函数 — 在 Partial<StoreState> 中累积 Record 字段的变更。
 *
 * 首次调用时从当前 store 状态浅拷贝初始化 batch 字段，
 * 后续调用直接在已初始化的 batch 字段上追加，避免每次都展开整个 Record。
 */
export function accumulateBatch<K extends keyof StoreState>(
  batch: Partial<StoreState>,
  get: () => StoreState,
  key: K,
  id: string,
  value: StoreState[K] extends Record<string, infer V> ? V : never,
): void {
  if (!batch[key]) {
    batch[key] = { ...(get()[key] as Record<string, unknown>) } as StoreState[K];
  }
  (batch[key] as Record<string, unknown>)[id] = value;
}

/**
 * `updatePreferences` 的合并式排队（P1）。
 *
 * 原实现用 `isFetching` 守卫直接 `return false` 静默丢弃并发补丁 —— 而一次
 * `updatePreferences` 含 `spawn_blocking` 写盘 + 3s 超时的 workspace fetch，
 * 用户在设置面板快速连改三项（日志级别/终端模式/调试模式）时会真实丢设置。
 * 现改为：in-flight 期间的补丁入队，本次完成后把整批合并为**单次** IPC 发出，
 * 因此既不丢操作，也不产生并发写 config.json 的竞态。
 */
interface PendingPrefCall {
  patch: AppPreferencePatch;
  resolve: (ok: boolean) => void;
}

/**
 * 合并队列的 per-store 状态（Phase 4 R4）：队列收进 `createGeneralActions`
 * 闭包、随 store 生命周期，不再是模块级单例（多 store 实例/测试/HMR 下后续
 * 调用的状态更新不再写到第一个 store）。
 */
interface PrefQueueState {
  queue: PendingPrefCall[];
  draining: boolean;
}

async function drainPrefQueue(
  set: StoreApi<StoreState>['setState'],
  get: () => StoreState,
  prefState: PrefQueueState,
): Promise<void> {
  if (prefState.draining) {
    return;
  }
  prefState.draining = true;
  // 凡入队必决议（Closing M-1/N-1）：drain 体内任何同步抛错（今日 merge/set
  // 均不抛，仅防未来改动）都把已取批次 + 排队中未取批次全部 resolve(false)，
  // 不许悬挂；入口 set 也纳入保护（抛错同样决议已入队）。
  const pending: PendingPrefCall[] = [];
  try {
    // 对外可观察的 loading 信号（Phase 4 D1）：生产尚无读取方（防重入由闭包内
    // prefState.draining 承担），保留供未来保存中 spinner 使用；测试锁定该行为。
    // 函数式更新防并发写互相覆盖（Closing L-2）。
    set((s) => ({ isFetching: { ...s.isFetching, updatePreferences: true } }));
    while (prefState.queue.length > 0) {
      const batch = prefState.queue;
      prefState.queue = [];
      pending.push(...batch);
      const merged = batch.reduce<AppPreferencePatch>(
        (acc, call) => mergePrefPatches(acc, call.patch),
        {},
      );
      const ok = await sendPreferencePatch(set, get, merged);
      // 同一批次共享一个 ok（all-or-nothing 语义：合并 IPC 失败时批次内
      // 所有调用者都得 false，无归因；注释锁定该语义）。
      for (const call of batch) {
        call.resolve(ok);
      }
      pending.length = 0;
    }
  } catch (error) {
    for (const call of [...pending, ...prefState.queue]) {
      try {
        call.resolve(false);
      } catch {
        // resolve 本身不应抛；防御性吞掉，保证 finally 复位。
      }
    }
    prefState.queue = [];
    throw error;
  } finally {
    prefState.draining = false;
    set((s) => ({ isFetching: { ...s.isFetching, updatePreferences: false } }));
  }
}

async function sendPreferencePatch(
  set: StoreApi<StoreState>['setState'],
  get: () => StoreState,
  patch: AppPreferencePatch,
): Promise<boolean> {
  try {
    const result = await window.digitalLife.app.updatePreferences(patch);
    if (!result.ok) {
      captureError(get, result.error, SCOPE);
      return false;
    }
    // result.data from Rust backend has stale resolvedTheme for system mode
    // (build_app_info hardcodes Theme::Light for ThemeMode::System).
    // Fix it here for store consistency; useThemeSync 会通过 appInfo 变化触发 setTheme。
    result.data.info.config.resolvedTheme = resolveCurrentTheme(result.data.info.config.themeMode);
    // 提示文案必须在 set 之前解析：set 会用响应覆盖 appInfo，而语言取自旧 appInfo
    // 或本次补丁（语言切换场景跟新语言，Closing M-5）。
    // 旧信封/异常信封无数组即视为空集（Closing M-8），不抛 TypeError。
    const lockedFields = result.data.sessionLockedFields ?? [];
    const lockedNotice = lockedFields.length > 0 ? sessionOverrideNotice(get, patch) : null;
    set({ appInfo: result.data.info });
    // Agent-site link interception is baked into live WebViews via an injected
    // prefix; refresh it whenever the whitelist/enable flag changed so already
    // loaded agent pages pick up the new click rules immediately. The
    // `window.open` rewrite and SPA nav-guard are installed at document load,
    // so those two paths only change after the tab is reloaded (Tauri only;
    // no-op elsewhere).
    if (
      patch.agentLinkIntercept !== undefined ||
      patch.agentSiteWhitelist !== undefined ||
      patch.agentSiteRules !== undefined ||
      patch.agentSiteOverrides !== undefined ||
      patch.resetAgentSiteRules !== undefined ||
      patch.resetAgentSiteOverrides !== undefined ||
      patch.resetAgentSiteOverride !== undefined
    ) {
      const config = result.data.info.config;
      void window.digitalLife?.browser?.setAgentIntercept?.(
        allowlistOrigins(config.agentSiteWhitelist ?? []),
        config.agentLinkIntercept ?? false,
        config.agentSiteRules,
        config.agentSiteOverrides,
      );
    }
    // 会话级 CLI/env 覆盖锁定的字段：已落盘但运行期保持 CLI 值 → 顶部提示
    // "下次启动生效"，消除静默分歧（Phase 4 F3，用户决策）。
    if (lockedNotice) {
      get().showToast(lockedNotice, 'warning');
    }
    return true;
  } catch (error) {
    captureError(get, error, SCOPE);
    return false;
  }
}

export function createGeneralActions(set: StoreApi<StoreState>['setState'], get: () => StoreState) {
  const prefState: PrefQueueState = { queue: [], draining: false };
  return {
    /**
     * [bootstrap - 启动应用，获取工作区、Git 状态和补丁]
     * @writes workspaceSlice.appInfo, workspaceSlice.recentWorkspaces, gitSlice.gitSnapshot, gitSlice.gitSnapshots, patchSlice.activePatchSet, editorSlice.selectedFilePath, editorSlice.openTabs, editorSlice.dirtyEditorPaths, diagnosticSlice.indexingStatus, diagnosticSlice.repoMap, searchSlice.searchQuery, searchSlice.searchEntries, searchSlice.searching
     */
    bootstrap: async () => {
      const requestSeq = workspaceRequestSeq;
      const completeStartup = () => {
        setTimeout(() => {
          set({ appReady: true });
        }, 0);
      };

      const [appInfoResult, recentResult] = await Promise.all([
        window.digitalLife.app.getInfo(),
        window.digitalLife.workspace.listRecent(),
      ]);
      if (requestSeq !== workspaceRequestSeq) {
        return;
      }

      if (!appInfoResult.ok) {
        set({ loading: false, adServerReachable: false });
        captureError(get, appInfoResult.error, SCOPE);
        return;
      }

      // Fix stale resolvedTheme from Rust backend (hardcodes Theme::Light for system mode)
      appInfoResult.data.config.resolvedTheme = resolveCurrentTheme(
        appInfoResult.data.config.themeMode,
      );

      const recentWorkspaces = recentResult.ok ? recentResult.data : [];
      // 可见工作区仅用于下面的加载瀑布（computeLoadPhases），不设置任何展开态。
      const visibleWorkspaces = recentWorkspaces.filter(
        (w) => !w.removedFromSidebar && w.available,
      );

      const nextState: Partial<StoreState> = {
        isTauri: isTauriShell(),
        appInfo: appInfoResult.data,
        adServerReachable: true,
        recentWorkspaces,
        loading: false,
        dirtyEditorPaths: [],
      };

      void window.digitalLife.workspace.setEditorDirtyPaths([]);

      // 尽早渲染 UI，不等 getGitStatus
      set(nextState);

      // 工作区参照清单就绪（setRecentWorkspaces 的直接-set 等价路径 —— bootstrap
      // 不经过该 action）：剪掉已不存在工作区 / 标签的孤儿条目（规格 §3.5.1）。
      applyWorkspacePrune();

      // Sync any newly-discovered workspaces into the natural-order list
      syncNewWorkspacesToNaturalOrder();

      /**
       * 在后台按 priority → deferred → natural 阶段加载所有可见工作区的
       * 根目录直接子项（第一层）+ git 快照，并在完成后标记首屏就绪。
       *
       * 方案 B：无论是否存在 currentWorkspace 都会执行（只要 visibleWorkspaces
       * 非空），避免重启/无当前工作区时点击某个工作区才触发根目录读取。
       * 若 visibleWorkspaces 为空则直接 completeStartup。
       */
      const runWorkspaceLoadCascade = async () => {
        if (requestSeq !== workspaceRequestSeq) {
          return;
        }
        if (visibleWorkspaces.length === 0) {
          completeStartup();
          return;
        }
        const appInfo_ = get().appInfo;
        const config = appInfo_?.config;
        const priorityIds: string[] = config?.workspacePriorityIds ?? [];
        const deferredIds: string[] = config?.workspaceDeferredIds ?? [];
        const naturalOrder: string[] = config?.workspaceNaturalOrder ?? [];
        const maxConcurrent = config?.maxConcurrentWorkspaces ?? 6;

        const phases = computeLoadPhases(priorityIds, deferredIds, naturalOrder, visibleWorkspaces);

        /**
         * Logs any rejected Promise.allSettled results for a phase.
         * Required by error-handling.md — never silently swallow rejections.
         */
        function logRejected<T>(
          results: PromiseSettledResult<T>[],
          phase: 'priority' | 'deferred' | 'natural',
        ): void {
          for (const r of results) {
            if (r.status === 'rejected') {
              console.warn(`[workspace load] ${phase} phase rejected:`, r.reason);
            }
          }
        }

        async function loadBatch(
          items: RecentWorkspaceEntry[],
          concurrency: number,
        ): Promise<PromiseSettledResult<unknown>[]> {
          const tasks = items.map((w) => ({
            treeLoader: (): Promise<{ tree?: WorkspaceTreeNode[]; error?: string }> => {
              // 已加载根目录（含用户懒加载展开的子项）不因 bootstrap 覆盖重建。
              if (get().workspaceTrees[w.id] !== undefined) {
                return Promise.resolve({ tree: get().workspaceTrees[w.id] });
              }
              return window.digitalLife.workspace
                .listTreeChildrenForWorkspace(w.path, '')
                .then((r) => {
                  if (!r.ok) {
                    console.warn('[workspace load] root children failed', {
                      id: w.id,
                      message: r.error.message,
                    });
                    return { error: r.error.message };
                  }
                  if (!Array.isArray(r.data?.children)) {
                    console.warn('[workspace load] malformed tree children payload', {
                      id: w.id,
                    });
                    return {};
                  }
                  return { tree: r.data.children };
                })
                .catch((error: unknown) => {
                  const message = error instanceof Error ? error.message : String(error);
                  console.warn('[workspace load] root children rejected', {
                    id: w.id,
                    message,
                  });
                  return { error: message };
                });
            },
            snapshotLoader: () => {
              return window.digitalLife.workspace.listGitStatusForWorkspace(w.path).then((r) => {
                return r.ok ? r.data : undefined;
              });
            },
          }));
          // 快照无 stale 语义：仅无快照时提前置 changes-loading（防 loadBatch 进行中触发重复加载）。
          {
            const loadingBatch: Partial<StoreState> = {};
            for (const w of items) {
              if (get().gitSnapshots[w.id] === undefined) {
                accumulateBatch(loadingBatch, get, 'workspaceChangesTreeLoading', w.id, true);
              }
            }
            if (Object.keys(loadingBatch).length > 0) {
              set(loadingBatch);
            }
          }
          // 仅从未加载过根目录的工作区点亮阻塞 loading 占位。
          {
            const treeLoadingBatch: Partial<StoreState> = {};
            for (const w of items) {
              if (get().workspaceTrees[w.id] === undefined) {
                accumulateBatch(treeLoadingBatch, get, 'workspaceTreeLoading', w.id, true);
              }
            }
            if (Object.keys(treeLoadingBatch).length > 0) {
              set(treeLoadingBatch);
            }
          }
          const treeResults = await runWithConcurrency(tasks, concurrency, (task) =>
            task.treeLoader(),
          );
          const snapshotResults = await runWithConcurrency(tasks, concurrency, (task) =>
            task.snapshotLoader(),
          );
          const batch_: Partial<StoreState> = {};
          const prunedRoots: { id: string; children: WorkspaceTreeNode[] }[] = [];
          for (let i = 0; i < items.length; i += 1) {
            const item = items[i];
            const id = item.id;
            const tr = treeResults[i];
            const sr = snapshotResults[i];
            if (tr.status === 'fulfilled') {
              const treeValue = tr.value.tree;
              if (treeValue !== undefined && get().workspaceTrees[id] === undefined) {
                accumulateBatch(batch_, get, 'workspaceTrees', id, treeValue);
                accumulateBatch(batch_, get, 'workspaceTreeLoadedDirs', id, { '': true });
                accumulateBatch(batch_, get, 'workspaceTreeDirLoading', id, { '': false });
                accumulateBatch(batch_, get, 'workspaceTreeDirErrors', id, { '': undefined });
                prunedRoots.push({ id, children: treeValue });
              }
              if (tr.value.error !== undefined) {
                accumulateBatch(batch_, get, 'workspaceTreeErrors', id, tr.value.error);
              } else if (treeValue !== undefined) {
                accumulateBatch(batch_, get, 'workspaceTreeErrors', id, undefined);
              }
              accumulateBatch(batch_, get, 'workspaceTreeLoading', id, false);
            } else {
              accumulateBatch(batch_, get, 'workspaceTreeLoading', id, false);
            }
            if (sr.status === 'fulfilled' && sr.value !== undefined) {
              accumulateBatch(batch_, get, 'gitSnapshots', id, sr.value);
            }
            accumulateBatch(batch_, get, 'workspaceChangesTreeLoading', id, false);
          }
          if (Object.keys(batch_).length > 0) {
            set(batch_);
          }
          for (const { id, children } of prunedRoots) {
            applyLoadedDirPrune(
              id,
              '',
              new Set(
                children.filter((node) => node.kind === 'directory').map((node) => node.path),
              ),
            );
          }
          // 持久化展开的工作区：根目录加载后逐级恢复其已展开目录链（仅加载这些目录，不递归整棵树）。
          for (const item of items) {
            if (
              get().workspaceTrees[item.id] === undefined ||
              get().workspaceTreeExpandedInFileNav[item.id] !== true
            ) {
              continue;
            }
            void get()
              .restoreExpandedWorkspaceDirs(asWorkspaceID(item.id), item.path)
              .catch((err) => {
                console.warn('[workspace load] restore expanded dirs failed', {
                  id: item.id,
                  err,
                });
              });
          }
          return items.map((_item, i) => {
            const tr = treeResults[i];
            const sr = snapshotResults[i];
            if (tr.status === 'rejected') {
              return { status: 'rejected' as const, reason: tr.reason };
            }
            if (sr.status === 'rejected') {
              return { status: 'rejected' as const, reason: sr.reason };
            }
            return { status: 'fulfilled' as const, value: undefined };
          });
          // rejected items are logged by logRejected() at the call site
        }

        // === Stage 1: priority blocks first screen ===
        if (phases.priority.length > 0) {
          const results = await loadBatch(phases.priority, maxConcurrent);
          logRejected(results, 'priority');
        }

        // === First screen ready ===
        completeStartup();

        // === Stage 2: deferred → natural cascade (non-blocking) ===
        void (async () => {
          try {
            if (phases.deferred.length > 0) {
              const deferredConcurrency = Math.min(2, maxConcurrent);
              const results = await loadBatch(phases.deferred, deferredConcurrency);
              logRejected(results, 'deferred');
            }

            if (phases.natural.length > 0) {
              const naturalConcurrency = Math.min(2, maxConcurrent);
              const results = await loadBatch(phases.natural, naturalConcurrency);
              logRejected(results, 'natural');
            }
          } catch (err) {
            console.warn('[workspace load] background cascade failed', err);
          }
        })();
      };

      if (appInfoResult.data.currentWorkspace) {
        // 保留已加载的 workspaceTrees：添加/创建工作区走 openWorkspace → bootstrap，
        // 清空会让文件面板已展开的目录树短暂消失再重新加载（用户实测闪烁）。
        // 已移除工作区的树缓存由 cleanupRemovedWorkspaceTree 清理；已加载根目录不因
        // bootstrap 覆盖重建，未加载工作区由后续 loadBatch 读取根目录直接子项。
        set({
          ...nextState,
          dirtyEditorPaths: [],
        });

        // Defer git status to low priority (it can take ~400ms)
        queueLowPriorityRefresh(async () => {
          if (requestSeq !== workspaceRequestSeq) {
            return;
          }
          const gitResult = await window.digitalLife.workspace.getGitStatus();
          if (requestSeq !== workspaceRequestSeq) {
            return;
          }
          if (gitResult.ok && appInfoResult.data.currentWorkspace) {
            const currentWsId = appInfoResult.data.currentWorkspace.id;
            // Merge the current workspace snapshot into B instead of replacing
            // the whole map: bootstrap also fires a low-priority cascade that
            // writes OTHER workspaces' slots, and a replace here would wipe those
            // slots. The sync helper also keeps A/C in lockstep.
            set((state: StoreState) =>
              buildGitSnapshotSyncPatch(state, {
                workspaceId: currentWsId,
                snapshot: gitResult.data,
              }),
            );
          }
        });

        queueLowPriorityRefresh(async () => {
          if (requestSeq !== workspaceRequestSeq) {
            return;
          }
          await Promise.allSettled([get().fetchGitBranches({ silent: true })]);
          await runWorkspaceLoadCascade();
        });
        return;
      }

      // 无当前工作区：仍清除编辑器相关状态（与原有 else 分支一致）。
      set({
        dirtyEditorPaths: [],
        openTabs: [],
        selectedFilePath: undefined,
        ...clearedChangePreviewState(),
        fileContent: undefined,
        fileLastModifiedAt: undefined,
        fileMedia: null,
        fileMediaLoading: false,
        outline: [],
        indexingStatus: undefined,
        repoMap: [],
        gitSnapshot: undefined,
        gitSnapshots: {},
        gitBranches: [],
        searchQuery: '',
        searchEntries: [],
        searchSessionId: 0,
        searchHasMore: false,
        searchLimit: get().searchPageSize,
        searchWorkspaceId: undefined,
        searching: false,
        externalFileChange: undefined,
      });

      // 方案 B：即使没有当前工作区，也在后台加载所有可见工作区根目录直接子项，
      // 使重启后点击任一工作区即可直接显示第一层。
      queueLowPriorityRefresh(() => runWorkspaceLoadCascade());
    },

    /**
     * [updatePreferences - 更新应用偏好设置（主题、语言等）]
     *
     * 合并式排队（P1）：in-flight 期间到达的补丁入队并在本次完成后合并发出，
     * 不再静默丢弃并发操作。
     * @writes workspaceSlice.appInfo
     */
    updatePreferences: (patch: AppPreferencePatch): Promise<boolean> => {
      // 只在开启新一轮 drain 时 clear（Closing M-2）：并入在途批次的调用不再擦掉
      // 刚上报的错误卡 —— 错误保留到下一次新操作（失败仍可见，不一闪而没）。
      if (prefState.queue.length === 0 && !prefState.draining) {
        clearError(get, SCOPE);
      }
      const settled = new Promise<boolean>((resolve) => {
        prefState.queue.push({ patch, resolve });
      });
      // drain 今日不 reject（sendPreferencePatch 全捕获、合并纯函数），catch 仅防
      // 未来改动引入未处理 rejection 导致调用方 promise 悬挂（Phase 4 R4）。
      void drainPrefQueue(set, get, prefState).catch((error) => captureError(get, error, SCOPE));
      return settled;
    },
  };
}
