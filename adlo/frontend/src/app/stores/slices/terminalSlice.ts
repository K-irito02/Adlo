/**
 * 终端切片
 * 管理终端标签页、会话等状态
 */
import type { StoreState } from '../StoreState';
import type { TerminalProfile } from '../types';
import type { WslDetectionResult } from '@shared/ipc/env';
import type { TerminalPane, TerminalTabState } from './terminalSliceTypes';
import { persistField } from '../persisted/apply';
import { applyTabPrune } from '../persisted/pruneWiring';
import { persist } from '../persisted/persist';
import { persistTerminalTabs } from '../persisted/terminalTabs';
import { isPanelTab } from './tabLocation';
import {
  buildTabsById,
  clampTerminalFontSize,
  createTerminalPane,
  isWslProfile,
  nextPaneColorIndex,
  terminalProfileLabel,
  TERMINAL_FONT_SIZE_DEFAULT,
  TERMINAL_NAVIGATOR_WIDTH_MIN,
  TERMINAL_NAVIGATOR_WIDTH_MAX,
  DEFAULT_TERMINAL_NAVIGATOR_WIDTH,
  wslProfileId,
  type InjectedWslProfile,
} from './terminalSliceTypes';

export type { TerminalPane, TerminalTabState };
export {
  TERMINAL_NAVIGATOR_WIDTH_MIN,
  TERMINAL_NAVIGATOR_WIDTH_MAX,
  DEFAULT_TERMINAL_NAVIGATOR_WIDTH,
};

// Helper functions
import { clamp, createUiId } from '../shared';

function deriveTerminalTitle(profile: TerminalProfile, count: number): string {
  const label = terminalProfileLabel(profile);
  return count > 1 ? `${label} ${count}` : label;
}

function sortTabs(tabs: TerminalTabState[]): TerminalTabState[] {
  return [...tabs].sort((a, b) => a.sortOrder - b.sortOrder);
}

/** 窗格变更路径共用的写盘 helper：落盘 + 重建 `terminalTabsById`。 */
function commitTabs(nextTabs: TerminalTabState[]): Partial<StoreState> {
  persistTerminalTabs(nextTabs);
  return { terminalTabs: nextTabs, terminalTabsById: buildTabsById(nextTabs) };
}

/**
 * 对单个标签做「窗格变更」：updater 返回新标签，或返回 undefined 表示无操作。
 * 成功时经 `commitTabs` 统一写盘（`terminalAddPane` 因需先同步生成 paneId，
 * 直接复用 `commitTabs`，不经过本函数）。
 */
function applyPaneChange(
  state: StoreState,
  tabId: string,
  update: (tab: TerminalTabState) => TerminalTabState | undefined,
): Partial<StoreState> {
  const tab = state.terminalTabsById[tabId];
  if (!tab) {
    return state;
  }
  const nextTab = update(tab);
  if (!nextTab) {
    return state;
  }
  return commitTabs(sortTabs(state.terminalTabs.map((t) => (t.id === tabId ? nextTab : t))));
}

const initialTerminalTabs: TerminalTabState[] = [];

/** 复位匹配的 WSL profile 引用（默认 / 工作区 / 右侧面板选择器 / 中心新建选择器）并落盘。 */
function clearWslProfileReferences(
  state: Pick<
    StoreState,
    | 'defaultTerminalProfile'
    | 'shellSelectorProfile'
    | 'centerTerminalProfile'
    | 'workspaceDefaultProfiles'
  >,
  shouldReset: (profile: TerminalProfile) => boolean,
): Partial<StoreState> {
  const patch: Partial<StoreState> = {};
  if (shouldReset(state.defaultTerminalProfile)) {
    persist('adl:terminal.defaultProfile', 'powershell');
    patch.defaultTerminalProfile = 'powershell';
  }
  if (shouldReset(state.shellSelectorProfile)) {
    persist('adl:terminal.shellSelectorProfile', 'powershell');
    patch.shellSelectorProfile = 'powershell';
  }
  if (shouldReset(state.centerTerminalProfile)) {
    persist('adl:terminal.centerProfile', 'powershell');
    patch.centerTerminalProfile = 'powershell';
  }
  const resettled: Record<string, TerminalProfile> = {};
  let workspaceChanged = false;
  for (const [workspaceId, value] of Object.entries(state.workspaceDefaultProfiles)) {
    if (shouldReset(value)) {
      resettled[workspaceId] = 'powershell';
      workspaceChanged = true;
    } else {
      resettled[workspaceId] = value;
    }
  }
  if (workspaceChanged) {
    persist('adl:terminal.workspaceDefaultProfiles', resettled);
    patch.workspaceDefaultProfiles = resettled;
  }
  return patch;
}

function removeWslProfile(state: StoreState, name: string): Partial<StoreState> {
  const next = state.injectedWslProfiles.filter((entry) => entry.name !== name);
  return {
    ...persistField('adl:terminal.injectedWslProfiles', next),
    ...clearWslProfileReferences(state, (profile) => profile === wslProfileId(name)),
  };
}

// Type and slice definition
export interface TerminalSlice {
  terminalTabs: TerminalTabState[];
  terminalTabsById: Record<string, TerminalTabState>;
  terminalActiveTabId: string;
  defaultTerminalProfile: TerminalProfile;
  workspaceDefaultProfiles: Record<string, TerminalProfile>;
  terminalNavigatorWidth: number;
  terminalWorkspaceExpanded: Record<string, boolean>;
  terminalWorkspaceId: string;
  /**
   * 终端面板「当前所在的顶层文件夹」（灰底 + 左侧竖线）。
   *
   * 与 `terminalWorkspaceId` 是两件事：后者决定**新终端标签绑到哪个工作区**，
   * 前者只表达「我现在在目录树的哪个分组里」。混用会让点击目录改写新建落点。
   * 语义与文件面板 `fileNavigatorActiveWorkspaceId` 同构：用户点击写入、可持久化、
   * 陈旧 id（工作区已移除）由消费端派生式回退而不是写回。
   */
  terminalNavigatorActiveWorkspaceId: string | null;
  /** 窗格边界线总开关（更多操作 → 边界线，默认开：均分见分割线、自由见窗格边框） */
  terminalShowPaneBorders: boolean;
  /** 活动窗格高亮总开关（更多操作 → 活动窗口高亮，默认关，中性描边） */
  terminalShowActiveHighlight: boolean;
  /** 终端字号（更多操作 → 增大/减小字号，10–24，默认 13） */
  terminalFontSize: number;

  terminalCreateTab: (profile?: TerminalProfile, workspaceId?: string) => void;
  terminalSelectTab: (tabId: string) => void;
  terminalCloseTab: (tabId: string) => void;
  // patch 不含 location（与浏览器侧 BrowserTabStateUpdate 对齐）：宿主迁移必须走
  // terminalSetLocation，全仓无经 update 路径改 location 的合法使用。
  // 亦不含 panes：窗格集合只能经 terminalAddPane/Remove/Swap 变更。
  terminalUpdateActiveTab: (
    patch: Partial<Omit<TerminalTabState, 'id' | 'location' | 'panes'>>,
  ) => void;
  terminalUpdateTab: (
    tabId: string,
    patch: Partial<Omit<TerminalTabState, 'id' | 'location' | 'panes'>>,
  ) => void;
  terminalReorderTabs: (newOrder: TerminalTabState[]) => void;
  terminalCloseAllTabs: (workspaceId?: string) => void;
  terminalSetLocation: (tabId: string, location: 'panel' | 'center') => void;
  // 窗格动作。terminalAddPane 返回新窗格 id（调用方需立即建会话）；可选 paneId 供四向分屏预分配。
  terminalAddPane: (tabId: string, profile?: TerminalProfile, paneId?: string) => string;
  terminalRemovePane: (tabId: string, paneId: string) => void;
  terminalUpdatePane: (
    tabId: string,
    paneId: string,
    patch: Partial<Omit<TerminalPane, 'id'>>,
  ) => void;
  terminalSetActivePane: (tabId: string, paneId: string) => void;
  terminalSwapPanes: (tabId: string, a: string, b: string) => void;
  setDefaultTerminalProfile: (profile: TerminalProfile) => void;
  setWorkspaceDefaultTerminalProfile: (workspaceId: string, profile: TerminalProfile) => void;
  setTerminalNavigatorWidth: (width: number) => void;
  setTerminalWorkspaceExpanded: (expanded: Record<string, boolean>) => void;
  setTerminalWorkspaceId: (workspaceId: string) => void;
  /** 选中目录树里的顶层文件夹（只影响「当前分组」指示，不影响新建落点）。 */
  setTerminalNavigatorActiveWorkspace: (workspaceId: string | null) => void;
  setTerminalShowPaneBorders: (enabled: boolean) => void;
  setTerminalShowActiveHighlight: (enabled: boolean) => void;
  setTerminalFontSize: (size: number) => void;
  shellSelectorProfile: TerminalProfile;
  setShellSelectorProfile: (profile: TerminalProfile) => void;
  /** 中心新建终端选择器的终端类型（独立于右侧面板 shellSelectorProfile，持久化）。 */
  centerTerminalProfile: TerminalProfile;
  setCenterTerminalProfile: (profile: TerminalProfile) => void;
  /** 中心新建终端选择器的绑定工作区（'' = 默认终端目录；独立持久化）。 */
  centerTerminalWorkspaceId: string;
  setCenterTerminalWorkspaceId: (workspaceId: string) => void;
  /** 已注入的 WSL 发行版（含失效后仅保留在设置中的条目；三处入口只消费 inMenus=true）。 */
  injectedWslProfiles: InjectedWslProfile[];
  /** 最近一次手动检测成功后的结果快照（持久化）；从未检测或重置后为 null。 */
  wslDetectionResult: WslDetectionResult | null;
  /** 记录手动检测结果快照（写盘）；仅用户点击「检测」成功时写入，不自动检测。 */
  setWslDetectionResult: (result: WslDetectionResult | null) => void;
  /** 设置组注入/移出：injected=true 时 upsert 为 active+inMenus；false 时从设置列表移除并复位相关 profile 引用。 */
  setWslProfileInjected: (name: string, version: number | null, injected: boolean) => void;
  /** 手动检测完成后对账：仍存在 → active 并更新版本；缺失 → active 降为 deleted（inMenus 保留，等首次点选）。 */
  reconcileWslProfilesAfterDetection: (
    detected: readonly { name: string; version: number }[],
  ) => void;
  /** 点选/打开终端命中失效项：标为 deleted/invalid 且 inMenus=false（同步从三处移出，设置组保留）。 */
  markWslProfileUnavailable: (name: string, status: 'deleted' | 'invalid') => void;
  /** 用户在终端设置组手动移出失效项：删条目并复位指向它的默认/profile 引用。 */
  removeInjectedWslProfile: (name: string) => void;
  /** 终端设置组「恢复全部默认」/「恢复 WSL 发行版 全部默认」：清空已注入 WSL、检测结果快照与相关 profile 引用。 */
  resetTerminalGroup: () => void;
  /** 单调递增的组级重置信号（不持久化）：TerminalSettings 监听后复位本地检测状态并取消在途请求；持久化快照由 resetTerminalGroup 直接清空。 */
  terminalWslResetToken: number;
}

export const createTerminalSlice = (
  set: (partial: Partial<StoreState> | ((state: StoreState) => Partial<StoreState>)) => void,
  get: () => StoreState,
): TerminalSlice => {
  return {
    terminalTabs: initialTerminalTabs,
    terminalTabsById: {},
    terminalActiveTabId: '',
    defaultTerminalProfile: 'powershell',
    workspaceDefaultProfiles: {},
    terminalNavigatorWidth: DEFAULT_TERMINAL_NAVIGATOR_WIDTH,
    terminalWorkspaceExpanded: {},
    terminalWorkspaceId: '',
    terminalNavigatorActiveWorkspaceId: null,
    terminalShowPaneBorders: true,
    terminalShowActiveHighlight: false,
    terminalFontSize: TERMINAL_FONT_SIZE_DEFAULT,
    shellSelectorProfile: 'powershell',
    centerTerminalProfile: 'powershell',
    centerTerminalWorkspaceId: '',
    injectedWslProfiles: [],
    wslDetectionResult: null,
    terminalWslResetToken: 0,

    terminalCreateTab: (profile: TerminalProfile | undefined, workspaceId = '') =>
      set((state) => {
        // 使用工作区专属默认终端类型，如果没有则使用全局默认
        let finalProfile: TerminalProfile;
        if (profile) {
          finalProfile = profile;
        } else if (workspaceId && state.workspaceDefaultProfiles[workspaceId]) {
          finalProfile = state.workspaceDefaultProfiles[workspaceId];
        } else {
          finalProfile = state.defaultTerminalProfile;
        }
        const existingCount =
          state.terminalTabs.filter((tab) => tab.profile === finalProfile).length + 1;
        const maxSortOrder =
          state.terminalTabs.length > 0
            ? Math.max(...state.terminalTabs.map((t) => t.sortOrder))
            : 0;
        const pane = createTerminalPane(finalProfile, 0);
        const tab: TerminalTabState = {
          id: createUiId('terminal'),
          workspaceId,
          title: deriveTerminalTitle(finalProfile, existingCount),
          profile: finalProfile,
          panes: [pane],
          activePaneId: pane.id,
          sortOrder: maxSortOrder + 1,
        };
        const nextTabs = sortTabs([...state.terminalTabs, tab]);
        persistTerminalTabs(nextTabs);
        persist('adl:terminal.activeTabId', tab.id);
        return {
          terminalTabs: nextTabs,
          terminalTabsById: buildTabsById(nextTabs),
          terminalActiveTabId: tab.id,
        };
      }),

    terminalSelectTab: (tabId) => {
      persist('adl:terminal.activeTabId', tabId);
      set({ terminalActiveTabId: tabId });
    },

    terminalCloseTab: (tabId) => {
      set((state) => {
        const filtered = state.terminalTabs.filter((tab) => tab.id !== tabId);
        const nextTabs = sortTabs(filtered);
        const nextActive =
          state.terminalActiveTabId === tabId
            ? (nextTabs[nextTabs.length - 1]?.id ?? '')
            : state.terminalActiveTabId;
        persistTerminalTabs(nextTabs);
        persist('adl:terminal.activeTabId', nextActive);
        return {
          terminalTabs: nextTabs,
          terminalTabsById: buildTabsById(nextTabs),
          terminalActiveTabId: nextActive,
        };
      });
      // 标签集合变化：剪掉已不存在标签的孤儿条目（甲类 browserTabTreeExpanded
      // 的 tab 部分 + 乙类三个外部微型存储，规格 §3.5.1）。
      applyTabPrune();
    },

    terminalUpdateActiveTab: (patch) =>
      set((state) => {
        const nextTabs = sortTabs(
          state.terminalTabs.map((tab) =>
            tab.id === state.terminalActiveTabId ? { ...tab, ...patch } : tab,
          ),
        );
        persistTerminalTabs(nextTabs);
        return { terminalTabs: nextTabs, terminalTabsById: buildTabsById(nextTabs) };
      }),

    terminalUpdateTab: (tabId, patch) =>
      set((state) => {
        const nextTabs = sortTabs(
          state.terminalTabs.map((tab) => (tab.id === tabId ? { ...tab, ...patch } : tab)),
        );
        persistTerminalTabs(nextTabs);
        return { terminalTabs: nextTabs, terminalTabsById: buildTabsById(nextTabs) };
      }),

    terminalAddPane: (tabId, profile, paneId) => {
      const state = get();
      const tab = state.terminalTabsById[tabId];
      if (!tab) {
        return '';
      }
      if (paneId && tab.panes.some((candidate) => candidate.id === paneId)) {
        return '';
      }
      const finalProfile = profile ?? tab.profile;
      const pane = createTerminalPane(finalProfile, nextPaneColorIndex(tab.panes), paneId);
      // 四向分屏：新窗格紧跟活动窗格插入；布局树中的位置由 splitPane 写入对应叶。
      const activeIndex = tab.panes.findIndex((candidate) => candidate.id === tab.activePaneId);
      const insertAt = activeIndex >= 0 ? activeIndex + 1 : tab.panes.length;
      const panes = [...tab.panes];
      panes.splice(insertAt, 0, pane);
      const nextTab: TerminalTabState = {
        ...tab,
        panes,
        activePaneId: pane.id,
      };
      const nextTabs = sortTabs(state.terminalTabs.map((t) => (t.id === tabId ? nextTab : t)));
      set(commitTabs(nextTabs));
      return pane.id;
    },

    terminalRemovePane: (tabId, paneId) =>
      set((state) =>
        applyPaneChange(state, tabId, (tab) => {
          // 最后一个窗格不在此删除：UI 改走「关闭标签」。
          if (tab.panes.length <= 1) {
            return undefined;
          }
          const index = tab.panes.findIndex((pane) => pane.id === paneId);
          if (index === -1) {
            return undefined;
          }
          const panes = tab.panes.filter((pane) => pane.id !== paneId);
          const activePaneId =
            tab.activePaneId === paneId
              ? panes[Math.min(index, panes.length - 1)]?.id
              : tab.activePaneId;
          return { ...tab, panes, activePaneId };
        }),
      ),

    terminalUpdatePane: (tabId, paneId, patch) =>
      set((state) =>
        applyPaneChange(state, tabId, (tab) => {
          if (!tab.panes.some((pane) => pane.id === paneId)) {
            return undefined;
          }
          return {
            ...tab,
            panes: tab.panes.map((pane) => (pane.id === paneId ? { ...pane, ...patch } : pane)),
          };
        }),
      ),

    terminalSetActivePane: (tabId, paneId) => {
      // 点按已活动的窗格是彻底的无操作：提前返回，连 set 更新器都不进入。
      // （applyPaneChange 的 no-op 分支返回同一个 state 引用，Zustand 会经
      // Object.is 短路而不发通知；这里再把「不触碰 set」这一层也显式化。）
      const current = get().terminalTabsById[tabId];
      if (
        !current ||
        current.activePaneId === paneId ||
        !current.panes.some((pane) => pane.id === paneId)
      ) {
        return;
      }
      set((state) => applyPaneChange(state, tabId, (tab) => ({ ...tab, activePaneId: paneId })));
    },

    terminalSwapPanes: (tabId, a, b) =>
      set((state) =>
        applyPaneChange(state, tabId, (tab) => {
          const indexA = tab.panes.findIndex((pane) => pane.id === a);
          const indexB = tab.panes.findIndex((pane) => pane.id === b);
          if (a === b || indexA === -1 || indexB === -1) {
            return undefined;
          }
          const panes = [...tab.panes];
          const swap = panes[indexA];
          panes[indexA] = panes[indexB];
          panes[indexB] = swap;
          return { ...tab, panes };
        }),
      ),

    terminalSetLocation: (tabId, location) =>
      set((state) => {
        const nextTabs = sortTabs(
          state.terminalTabs.map((tab) => (tab.id === tabId ? { ...tab, location } : tab)),
        );
        persistTerminalTabs(nextTabs);
        return { terminalTabs: nextTabs, terminalTabsById: buildTabsById(nextTabs) };
      }),

    terminalReorderTabs: (newOrder) =>
      set((state) => {
        if (state.terminalTabs === newOrder) {
          return state;
        }

        const reorderedWithSort = newOrder.map((tab, index) => ({
          ...tab,
          sortOrder: index,
        }));

        persistTerminalTabs(reorderedWithSort);
        return {
          terminalTabs: reorderedWithSort,
          terminalTabsById: buildTabsById(reorderedWithSort),
        };
      }),

    terminalCloseAllTabs: (workspaceId?: string) => {
      set((state) => {
        const filtered = state.terminalTabs.filter((tab) => {
          if (!isPanelTab(tab)) {
            return true; // 中心标签不受面板清空影响
          }
          if (workspaceId !== undefined) {
            return tab.workspaceId !== workspaceId;
          }
          return false; // 全局清空：移除所有面板标签
        });
        const nextTabs = sortTabs(filtered);
        // 与 browserCloseAllTabs 同语义：回退取最后一个**面板**标签；仅剩中心标签
        // 时清空为 ''，不得指向中心标签。
        const panelKept = nextTabs.filter(isPanelTab);
        const nextActive =
          panelKept.find((tab) => tab.id === state.terminalActiveTabId) !== undefined
            ? state.terminalActiveTabId
            : (panelKept[panelKept.length - 1]?.id ?? '');
        persistTerminalTabs(nextTabs);
        persist('adl:terminal.activeTabId', nextActive);
        return {
          terminalTabs: nextTabs,
          terminalTabsById: buildTabsById(nextTabs),
          terminalActiveTabId: nextActive,
        };
      });
      // 同 terminalCloseTab：批量关闭同样产生孤儿标签条目。
      applyTabPrune();
    },

    setDefaultTerminalProfile: (profile) => {
      persist('adl:terminal.defaultProfile', profile);
      set({ defaultTerminalProfile: profile });
    },

    setWorkspaceDefaultTerminalProfile: (workspaceId, profile) =>
      set((state) => {
        const nextWorkspaceProfiles = { ...state.workspaceDefaultProfiles, [workspaceId]: profile };
        return persistField('adl:terminal.workspaceDefaultProfiles', nextWorkspaceProfiles);
      }),

    setTerminalNavigatorWidth: (width) => {
      const next = clamp(width, TERMINAL_NAVIGATOR_WIDTH_MIN, TERMINAL_NAVIGATOR_WIDTH_MAX);
      persist('adl:terminal.navigatorWidth', next);
      set({ terminalNavigatorWidth: next });
    },

    setTerminalWorkspaceExpanded: (expanded) => {
      persist('adl:terminal.workspaceExpanded', expanded);
      set({ terminalWorkspaceExpanded: expanded });
    },

    setTerminalWorkspaceId: (workspaceId) => {
      persist('adl:terminal.workspaceId', workspaceId);
      set({ terminalWorkspaceId: workspaceId });
    },

    setTerminalNavigatorActiveWorkspace: (workspaceId) => {
      set({ terminalNavigatorActiveWorkspaceId: workspaceId });
      persist('adl:terminal.activeWorkspace', workspaceId);
    },

    setTerminalShowPaneBorders: (enabled) => {
      set(persistField('adl:terminal.showPaneBorders', enabled));
    },

    setTerminalShowActiveHighlight: (enabled) => {
      set(persistField('adl:terminal.showActiveHighlight', enabled));
    },

    setTerminalFontSize: (size) => {
      set(persistField('adl:terminal.fontSize', clampTerminalFontSize(size)));
    },

    setShellSelectorProfile: (profile) => {
      persist('adl:terminal.shellSelectorProfile', profile);
      set({ shellSelectorProfile: profile });
    },

    setCenterTerminalProfile: (profile) => {
      persist('adl:terminal.centerProfile', profile);
      set({ centerTerminalProfile: profile });
    },

    setCenterTerminalWorkspaceId: (workspaceId) => {
      persist('adl:terminal.centerWorkspaceId', workspaceId);
      set({ centerTerminalWorkspaceId: workspaceId });
    },

    setWslDetectionResult: (result) => {
      set(persistField('adl:terminal.wslDetectionResult', result));
    },

    setWslProfileInjected: (name, version, injected) =>
      set((state) => {
        const existing = state.injectedWslProfiles.find((entry) => entry.name === name);
        if (injected) {
          const next = existing
            ? state.injectedWslProfiles.map((entry) =>
                entry.name === name
                  ? {
                      ...entry,
                      version: version ?? entry.version,
                      status: 'active' as const,
                      inMenus: true,
                    }
                  : entry,
              )
            : [
                ...state.injectedWslProfiles,
                { name, version, status: 'active' as const, inMenus: true },
              ];
          return persistField('adl:terminal.injectedWslProfiles', next);
        }
        return removeWslProfile(state, name);
      }),

    reconcileWslProfilesAfterDetection: (detected) =>
      set((state) => {
        const detectedByName = new Map(detected.map((item) => [item.name, item]));
        const next = state.injectedWslProfiles.map((entry) => {
          const hit = detectedByName.get(entry.name);
          if (hit) {
            return { ...entry, version: hit.version, status: 'active' as const };
          }
          return entry.status === 'active' ? { ...entry, status: 'deleted' as const } : entry;
        });
        return persistField('adl:terminal.injectedWslProfiles', next);
      }),

    markWslProfileUnavailable: (name, status) =>
      set((state) => {
        const exists = state.injectedWslProfiles.some((entry) => entry.name === name);
        const next = exists
          ? state.injectedWslProfiles.map((entry) =>
              entry.name === name ? { ...entry, status, inMenus: false } : entry,
            )
          : [...state.injectedWslProfiles, { name, version: null, status, inMenus: false }];
        return persistField('adl:terminal.injectedWslProfiles', next);
      }),

    removeInjectedWslProfile: (name) => set((state) => removeWslProfile(state, name)),

    resetTerminalGroup: () =>
      set((state) => ({
        ...persistField('adl:terminal.injectedWslProfiles', []),
        ...persistField('adl:terminal.wslDetectionResult', null),
        ...clearWslProfileReferences(state, isWslProfile),
        terminalWslResetToken: state.terminalWslResetToken + 1,
      })),
  };
};
