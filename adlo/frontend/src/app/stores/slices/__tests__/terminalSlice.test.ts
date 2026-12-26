import { describe, it, expect, vi } from 'vitest';
import { createTerminalSlice } from '../terminalSlice';
import type { TerminalSlice } from '../terminalSlice';
import { flushCrossSliceWrites } from '@stores/storageHelpers';

// 本文件跑在 node 环境（无 window）：给一个内存 localStorage，
// 让 setter 直写与惰性水合走真实读写路径（断言确定性），同时消除去抖 flush 的噪音告警
function createMemoryStorage(): Storage {
  let data: Record<string, string> = {};
  return {
    get length() {
      return Object.keys(data).length;
    },
    key: (index: number) => Object.keys(data)[index] ?? null,
    getItem: (key: string) => data[key] ?? null,
    setItem: (key: string, value: string) => {
      data[key] = value;
    },
    removeItem: (key: string) => {
      delete data[key];
    },
    clear: () => {
      data = {};
    },
  };
}

vi.stubGlobal('window', { localStorage: createMemoryStorage() });

function createMockStore(): { get: () => TerminalSlice } {
  let state: TerminalSlice;
  const get = () => state;
  const set = (
    partial: Partial<TerminalSlice> | ((s: TerminalSlice) => Partial<TerminalSlice>),
  ) => {
    const next = typeof partial === 'function' ? partial(state) : partial;
    state = { ...state, ...next };
  };
  state = { ...createTerminalSlice(set as never, get as never) };
  return { get };
}

describe('terminalSlice', () => {
  it('initializes with empty tabs', () => {
    const { get } = createMockStore();
    expect((get() as unknown as TerminalSlice).terminalTabs).toEqual([]);
  });

  it('initializes with empty tabsById', () => {
    const { get } = createMockStore();
    expect((get() as unknown as TerminalSlice).terminalTabsById).toEqual({});
  });

  it('initializes with empty active tab id', () => {
    const { get } = createMockStore();
    expect((get() as unknown as TerminalSlice).terminalActiveTabId).toBe('');
  });

  it('initializes default profile as powershell', () => {
    const { get } = createMockStore();
    expect((get() as unknown as TerminalSlice).defaultTerminalProfile).toBe('powershell');
  });

  it('terminalCreateTab creates a powershell tab by default', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab();
    const state = get() as unknown as TerminalSlice;
    expect(state.terminalTabs).toHaveLength(1);
    expect(state.terminalTabs[0].profile).toBe('powershell');
    expect(state.terminalTabs[0].title).toBe('PowerShell');
    expect(state.terminalTabs[0]).not.toHaveProperty('isPinned');
    expect(state.terminalTabs[0]).not.toHaveProperty('pinnedAt');
    expect(state.terminalTabs[0].panes).toHaveLength(1);
    expect(state.terminalTabs[0].panes[0].status).toBe('idle');
  });

  it('terminalCreateTab creates tab with specified profile', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab('bash');
    const state = get() as unknown as TerminalSlice;
    expect(state.terminalTabs).toHaveLength(1);
    expect(state.terminalTabs[0].profile).toBe('bash');
    expect(state.terminalTabs[0].title).toBe('Bash');
  });

  it('terminalCreateTab creates tab with cmd profile', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab('cmd');
    const state = get() as unknown as TerminalSlice;
    expect(state.terminalTabs[0].profile).toBe('cmd');
    expect(state.terminalTabs[0].title).toBe('CMD');
  });

  it('terminalCreateTab increments title for duplicate profiles', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab('powershell');
    (get() as unknown as TerminalSlice).terminalCreateTab('powershell');
    const state = get() as unknown as TerminalSlice;
    expect(state.terminalTabs).toHaveLength(2);
    expect(state.terminalTabs[0].title).toBe('PowerShell');
    expect(state.terminalTabs[1].title).toBe('PowerShell 2');
  });

  it('terminalCreateTab sets the new tab as active', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab('powershell');
    const state = get() as unknown as TerminalSlice;
    expect(state.terminalActiveTabId).toBe(state.terminalTabs[0].id);
  });

  it('terminalCreateTab sets tabsById', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab('powershell');
    const state = get() as unknown as TerminalSlice;
    const tabId = state.terminalTabs[0].id;
    expect(state.terminalTabsById[tabId]).toBeDefined();
    expect(state.terminalTabsById[tabId].id).toBe(tabId);
  });

  it('terminalSelectTab selects a tab by id', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab('powershell');
    const tabId = (get() as unknown as TerminalSlice).terminalTabs[0].id;
    (get() as unknown as TerminalSlice).terminalCreateTab('bash');
    const bashId = (get() as unknown as TerminalSlice).terminalTabs[1].id;
    (get() as unknown as TerminalSlice).terminalSelectTab(tabId);
    expect((get() as unknown as TerminalSlice).terminalActiveTabId).toBe(tabId);
    (get() as unknown as TerminalSlice).terminalSelectTab(bashId);
    expect((get() as unknown as TerminalSlice).terminalActiveTabId).toBe(bashId);
  });

  it('terminalCloseTab removes a tab', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab('powershell');
    (get() as unknown as TerminalSlice).terminalCreateTab('bash');
    expect((get() as unknown as TerminalSlice).terminalTabs).toHaveLength(2);
    const firstId = (get() as unknown as TerminalSlice).terminalTabs[0].id;
    (get() as unknown as TerminalSlice).terminalCloseTab(firstId);
    expect((get() as unknown as TerminalSlice).terminalTabs).toHaveLength(1);
  });

  it('terminalCloseTab switches active tab when closing active', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab('powershell');
    (get() as unknown as TerminalSlice).terminalCreateTab('bash');
    const bashId = (get() as unknown as TerminalSlice).terminalTabs[1].id;
    (get() as unknown as TerminalSlice).terminalSelectTab(bashId);
    (get() as unknown as TerminalSlice).terminalCloseTab(bashId);
    const state = get() as unknown as TerminalSlice;
    expect(state.terminalTabs).toHaveLength(1);
    expect(state.terminalActiveTabId).toBe(state.terminalTabs[0].id);
  });

  it('terminalCloseTab sets empty active when closing the last tab', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab('powershell');
    const id = (get() as unknown as TerminalSlice).terminalTabs[0].id;
    (get() as unknown as TerminalSlice).terminalCloseTab(id);
    const state = get() as unknown as TerminalSlice;
    expect(state.terminalTabs).toHaveLength(0);
    expect(state.terminalActiveTabId).toBe('');
  });

  it('terminalUpdateActiveTab updates the active tab', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab('powershell');
    const tabId = (get() as unknown as TerminalSlice).terminalTabs[0].id;
    (get() as unknown as TerminalSlice).terminalUpdateActiveTab({ title: 'Updated' });
    const state = get() as unknown as TerminalSlice;
    expect(state.terminalTabs[0].title).toBe('Updated');
    expect(state.terminalTabs[0].id).toBe(tabId);
  });

  it('不再暴露 terminalTogglePin 动作', () => {
    const { get } = createMockStore();
    expect('terminalTogglePin' in get()).toBe(false);
  });

  it('terminalReorderTabs follows the provided order and renumbers sortOrder', () => {
    const { get } = createMockStore();
    get().terminalCreateTab('powershell');
    get().terminalCreateTab('bash');
    get().terminalCreateTab('cmd');
    const tabs = get().terminalTabs;
    get().terminalReorderTabs([tabs[2], tabs[0], tabs[1]]);
    const next = get().terminalTabs;
    expect(next.map((tab) => tab.id)).toEqual([tabs[2].id, tabs[0].id, tabs[1].id]);
    expect(next.map((tab) => tab.sortOrder)).toEqual([0, 1, 2]);
  });

  it('terminalCloseAllTabs clears all tabs', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab('powershell');
    (get() as unknown as TerminalSlice).terminalCreateTab('bash');
    (get() as unknown as TerminalSlice).terminalCloseAllTabs();
    const state = get() as unknown as TerminalSlice;
    expect(state.terminalTabs).toHaveLength(0);
    expect(state.terminalTabsById).toEqual({});
    expect(state.terminalActiveTabId).toBe('');
  });

  it('setDefaultTerminalProfile sets the profile', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).setDefaultTerminalProfile('bash');
    expect((get() as unknown as TerminalSlice).defaultTerminalProfile).toBe('bash');
  });

  it('setTerminalNavigatorWidth clamps to min 180', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).setTerminalNavigatorWidth(0);
    expect((get() as unknown as TerminalSlice).terminalNavigatorWidth).toBe(180);
  });

  it('setTerminalNavigatorWidth clamps to max 300', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).setTerminalNavigatorWidth(500);
    expect((get() as unknown as TerminalSlice).terminalNavigatorWidth).toBe(300);
  });

  it('setTerminalNavigatorWidth sets within range', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).setTerminalNavigatorWidth(200);
    expect((get() as unknown as TerminalSlice).terminalNavigatorWidth).toBe(200);
  });

  it('setTerminalWorkspaceId sets the workspace id', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).setTerminalWorkspaceId('ws-1');
    expect((get() as unknown as TerminalSlice).terminalWorkspaceId).toBe('ws-1');
  });

  it('setTerminalWorkspaceId writes through to the registry key', () => {
    window.localStorage.clear();
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).setTerminalWorkspaceId('ws-9');
    flushCrossSliceWrites();
    expect(window.localStorage.getItem('adl:terminal.workspaceId')).toBe(JSON.stringify('ws-9'));
  });

  it('setTerminalShowPaneBorders toggles the flag and persists to the registry key', () => {
    window.localStorage.clear();
    const { get } = createMockStore();
    expect((get() as unknown as TerminalSlice).terminalShowPaneBorders).toBe(true);
    (get() as unknown as TerminalSlice).setTerminalShowPaneBorders(false);
    expect((get() as unknown as TerminalSlice).terminalShowPaneBorders).toBe(false);
    flushCrossSliceWrites();
    expect(window.localStorage.getItem('adl:terminal.showPaneBorders')).toBe(JSON.stringify(false));
  });

  it('setTerminalShowActiveHighlight defaults off, toggles the flag, and persists to the registry key', () => {
    window.localStorage.clear();
    const { get } = createMockStore();
    const state = get();
    expect(state.terminalShowActiveHighlight).toBe(false);
    state.setTerminalShowActiveHighlight(true);
    expect(get().terminalShowActiveHighlight).toBe(true);
    flushCrossSliceWrites();
    expect(window.localStorage.getItem('adl:terminal.showActiveHighlight')).toBe(
      JSON.stringify(true),
    );
    state.setTerminalShowActiveHighlight(false);
    expect(get().terminalShowActiveHighlight).toBe(false);
    flushCrossSliceWrites();
    expect(window.localStorage.getItem('adl:terminal.showActiveHighlight')).toBe(
      JSON.stringify(false),
    );
  });

  it('setTerminalFontSize clamps to [10, 24] and persists', () => {
    window.localStorage.clear();
    const { get } = createMockStore();
    expect((get() as unknown as TerminalSlice).terminalFontSize).toBe(13);
    (get() as unknown as TerminalSlice).setTerminalFontSize(99);
    expect((get() as unknown as TerminalSlice).terminalFontSize).toBe(24);
    (get() as unknown as TerminalSlice).setTerminalFontSize(-5);
    expect((get() as unknown as TerminalSlice).terminalFontSize).toBe(10);
    (get() as unknown as TerminalSlice).setTerminalFontSize(16);
    expect((get() as unknown as TerminalSlice).terminalFontSize).toBe(16);
    flushCrossSliceWrites();
    expect(window.localStorage.getItem('adl:terminal.fontSize')).toBe(JSON.stringify(16));
  });

  it('setShellSelectorProfile writes through to the registry key', () => {
    window.localStorage.clear();
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).setShellSelectorProfile('cmd');
    flushCrossSliceWrites();
    expect(window.localStorage.getItem('adl:terminal.shellSelectorProfile')).toBe(
      JSON.stringify('cmd'),
    );
  });

  it('center chooser setters write through to independent registry keys', () => {
    window.localStorage.clear();
    const { get } = createMockStore();
    get().setShellSelectorProfile('bash');
    get().setCenterTerminalProfile('cmd');
    get().setCenterTerminalWorkspaceId('ws-9');
    flushCrossSliceWrites();
    expect(get().centerTerminalProfile).toBe('cmd');
    expect(get().centerTerminalWorkspaceId).toBe('ws-9');
    expect(get().shellSelectorProfile).toBe('bash');
    expect(window.localStorage.getItem('adl:terminal.centerProfile')).toBe(JSON.stringify('cmd'));
    expect(window.localStorage.getItem('adl:terminal.centerWorkspaceId')).toBe(
      JSON.stringify('ws-9'),
    );
  });

  it('setDefaultTerminalProfile writes through to the registry key', () => {
    window.localStorage.clear();
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).setDefaultTerminalProfile('cmd');
    flushCrossSliceWrites();
    expect(window.localStorage.getItem('adl:terminal.defaultProfile')).toBe(JSON.stringify('cmd'));
  });

  it('setWorkspaceDefaultTerminalProfile persists the map and updates the store field', () => {
    window.localStorage.clear();
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).setWorkspaceDefaultTerminalProfile('ws-1', 'bash');
    flushCrossSliceWrites();
    // persistField 返回的补丁必须以登记表的 field 名（workspaceDefaultProfiles）为键
    expect((get() as unknown as TerminalSlice).workspaceDefaultProfiles).toEqual({
      'ws-1': 'bash',
    });
    expect(window.localStorage.getItem('adl:terminal.workspaceDefaultProfiles')).toBe(
      JSON.stringify({ 'ws-1': 'bash' }),
    );
  });

  it('setShellSelectorProfile sets the selector profile without touching default profile', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).setShellSelectorProfile('bash');
    const state = get() as unknown as TerminalSlice;
    expect(state.shellSelectorProfile).toBe('bash');
    expect(state.defaultTerminalProfile).toBe('powershell');
  });

  it('terminalCreateTab creates a tab with exactly one pane', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab('powershell');
    const tab = (get() as unknown as TerminalSlice).terminalTabs[0];
    expect(tab.panes).toHaveLength(1);
    expect(tab.panes[0].profile).toBe('powershell');
    expect(tab.panes[0].status).toBe('idle');
    expect(tab.activePaneId).toBe(tab.panes[0].id);
  });

  it('terminalAddPane creates an independent pane, inserts it after the active pane and activates it', () => {
    const { get } = createMockStore();
    get().terminalCreateTab('powershell');
    const tabId = get().terminalTabs[0].id;
    const first = get().terminalTabsById[tabId].panes[0].id;
    const second = get().terminalAddPane(tabId, 'bash');
    // 再切回第一个窗格后新增：新窗格应插在活动窗格（first）之后，而不是简单追加到末尾
    get().terminalSetActivePane(tabId, first);
    const third = get().terminalAddPane(tabId, 'cmd', 'preset-pane');
    expect(third).toBe('preset-pane');
    const tab = get().terminalTabsById[tabId];
    expect(tab.panes.map((pane) => pane.id)).toEqual([first, 'preset-pane', second]);
    expect(tab.panes[1].profile).toBe('cmd');
    expect(tab.activePaneId).toBe('preset-pane');
    // 预分配 id 冲突：拒绝创建，不改动已有窗格
    expect(get().terminalAddPane(tabId, 'bash', 'preset-pane')).toBe('');
    expect(get().terminalTabsById[tabId].panes).toHaveLength(3);
  });

  it('terminalRemovePane removes a pane but keeps the last one', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab('powershell');
    const tabId = (get() as unknown as TerminalSlice).terminalTabs[0].id;
    const only = (get() as unknown as TerminalSlice).terminalTabsById[tabId].panes[0].id;
    (get() as unknown as TerminalSlice).terminalRemovePane(tabId, only);
    expect((get() as unknown as TerminalSlice).terminalTabsById[tabId].panes).toHaveLength(1);
    const second = (get() as unknown as TerminalSlice).terminalAddPane(tabId);
    (get() as unknown as TerminalSlice).terminalRemovePane(tabId, second);
    expect((get() as unknown as TerminalSlice).terminalTabsById[tabId].panes).toHaveLength(1);
  });

  it('terminalSwapPanes exchanges the two panes by id (and ignores unknown/same ids)', () => {
    const { get } = createMockStore();
    get().terminalCreateTab('powershell');
    const tabId = get().terminalTabs[0].id;
    const a = get().terminalTabsById[tabId].panes[0].id;
    const b = get().terminalAddPane(tabId);
    get().terminalSetActivePane(tabId, a);
    const c = get().terminalAddPane(tabId, 'bash');
    // 初始 [a, c, b]；交换 a 与 b → [b, c, a]
    get().terminalSwapPanes(tabId, a, b);
    expect(get().terminalTabsById[tabId].panes.map((p) => p.id)).toEqual([b, c, a]);
    // 未知 id / 同 id 为无操作
    get().terminalSwapPanes(tabId, a, a);
    get().terminalSwapPanes(tabId, a, 'missing');
    expect(get().terminalTabsById[tabId].panes.map((p) => p.id)).toEqual([b, c, a]);
  });

  it('terminalUpdatePane patches only the target pane', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab('powershell');
    const tabId = (get() as unknown as TerminalSlice).terminalTabs[0].id;
    const first = (get() as unknown as TerminalSlice).terminalTabsById[tabId].panes[0].id;
    const second = (get() as unknown as TerminalSlice).terminalAddPane(tabId);
    (get() as unknown as TerminalSlice).terminalUpdatePane(tabId, second, {
      sessionId: 's2',
      status: 'running',
    });
    const panes = (get() as unknown as TerminalSlice).terminalTabsById[tabId].panes;
    const patched = panes.find((p) => p.id === second);
    const untouched = panes.find((p) => p.id === first);
    expect(patched?.sessionId).toBe('s2');
    expect(patched?.status).toBe('running');
    expect(untouched?.sessionId).toBeUndefined();
    expect(untouched?.status).toBe('idle');
  });

  it('terminalSetActivePane switches the active pane', () => {
    const { get } = createMockStore();
    (get() as unknown as TerminalSlice).terminalCreateTab('powershell');
    const tabId = (get() as unknown as TerminalSlice).terminalTabs[0].id;
    const first = (get() as unknown as TerminalSlice).terminalTabsById[tabId].panes[0].id;
    const second = (get() as unknown as TerminalSlice).terminalAddPane(tabId);
    (get() as unknown as TerminalSlice).terminalSetActivePane(tabId, first);
    expect((get() as unknown as TerminalSlice).terminalTabsById[tabId].activePaneId).toBe(first);
    (get() as unknown as TerminalSlice).terminalSetActivePane(tabId, second);
    expect((get() as unknown as TerminalSlice).terminalTabsById[tabId].activePaneId).toBe(second);
  });
});

describe('terminalSlice WSL profiles', () => {
  it('setWslProfileInjected upserts active inMenus entries and removes on un-inject with reference reset', () => {
    window.localStorage.clear();
    const { get } = createMockStore();
    const next = () => get();
    next().setWslProfileInjected('Ubuntu 24.04', 2, true);
    expect(next().injectedWslProfiles).toEqual([
      { name: 'Ubuntu 24.04', version: 2, status: 'active', inMenus: true },
    ]);
    flushCrossSliceWrites();
    expect(window.localStorage.getItem('adl:terminal.injectedWslProfiles')).toBe(
      JSON.stringify([{ name: 'Ubuntu 24.04', version: 2, status: 'active', inMenus: true }]),
    );
    next().setDefaultTerminalProfile('wsl:Ubuntu 24.04');
    next().setWorkspaceDefaultTerminalProfile('ws-1', 'wsl:Ubuntu 24.04');
    next().setWorkspaceDefaultTerminalProfile('ws-2', 'bash');
    next().setShellSelectorProfile('wsl:Ubuntu 24.04');
    next().setCenterTerminalProfile('wsl:Ubuntu 24.04');
    next().setWslProfileInjected('Ubuntu 24.04', 2, false);
    expect(next().injectedWslProfiles).toEqual([]);
    expect(next().defaultTerminalProfile).toBe('powershell');
    expect(next().shellSelectorProfile).toBe('powershell');
    expect(next().centerTerminalProfile).toBe('powershell');
    expect(next().workspaceDefaultProfiles).toEqual({ 'ws-1': 'powershell', 'ws-2': 'bash' });
    flushCrossSliceWrites();
    expect(window.localStorage.getItem('adl:terminal.injectedWslProfiles')).toBe('[]');
    expect(window.localStorage.getItem('adl:terminal.defaultProfile')).toBe(
      JSON.stringify('powershell'),
    );
    expect(window.localStorage.getItem('adl:terminal.shellSelectorProfile')).toBe(
      JSON.stringify('powershell'),
    );
    expect(window.localStorage.getItem('adl:terminal.centerProfile')).toBe(
      JSON.stringify('powershell'),
    );
    expect(window.localStorage.getItem('adl:terminal.workspaceDefaultProfiles')).toBe(
      JSON.stringify({ 'ws-1': 'powershell', 'ws-2': 'bash' }),
    );
  });

  it('setWslDetectionResult persists the last manual detection snapshot and reset clears it', () => {
    window.localStorage.clear();
    const { get } = createMockStore();
    const next = () => get();
    const snapshot = {
      supported: true,
      distros: [
        { name: 'Ubuntu 24.04', version: 2, isDefault: true, duplicateCount: 1 },
        { name: 'Debian 12', version: 1, isDefault: false, duplicateCount: 2 },
      ],
    };
    next().setWslDetectionResult(snapshot);
    expect(next().wslDetectionResult).toEqual(snapshot);
    flushCrossSliceWrites();
    expect(window.localStorage.getItem('adl:terminal.wslDetectionResult')).toBe(
      JSON.stringify(snapshot),
    );
    next().resetTerminalGroup();
    expect(next().wslDetectionResult).toBeNull();
    flushCrossSliceWrites();
    expect(window.localStorage.getItem('adl:terminal.wslDetectionResult')).toBe('null');
  });

  it('reconcileWslProfilesAfterDetection marks missing active entries deleted without hiding them from menus yet', () => {
    const { get } = createMockStore();
    const next = () => get();
    next().setWslProfileInjected('Ubuntu 24.04', 2, true);
    next().setWslProfileInjected('CentOS 7', 1, true);
    next().reconcileWslProfilesAfterDetection([{ name: 'Ubuntu 24.04', version: 2 }]);
    expect(next().injectedWslProfiles).toEqual([
      { name: 'Ubuntu 24.04', version: 2, status: 'active', inMenus: true },
      { name: 'CentOS 7', version: 1, status: 'deleted', inMenus: true },
    ]);
    // 重新出现后回到 active（保留原 inMenus 状态）
    next().reconcileWslProfilesAfterDetection([
      { name: 'Ubuntu 24.04', version: 2 },
      { name: 'CentOS 7', version: 2 },
    ]);
    expect(next().injectedWslProfiles[1]).toEqual({
      name: 'CentOS 7',
      version: 2,
      status: 'active',
      inMenus: true,
    });
  });

  it('markWslProfileUnavailable keeps the entry in settings but removes it from the three menus', () => {
    const { get } = createMockStore();
    const next = () => get();
    next().setWslProfileInjected('Ubuntu 20.04', 2, true);
    next().markWslProfileUnavailable('Ubuntu 20.04', 'invalid');
    expect(next().injectedWslProfiles).toEqual([
      { name: 'Ubuntu 20.04', version: 2, status: 'invalid', inMenus: false },
    ]);
    // 默认/旧引用指向的 WSL 即使不在注入列表，也会落成保留在设置中的失效条目。
    next().markWslProfileUnavailable('Missing WSL', 'deleted');
    expect(next().injectedWslProfiles[1]).toEqual({
      name: 'Missing WSL',
      version: null,
      status: 'deleted',
      inMenus: false,
    });
  });

  it('resetTerminalGroup clears injected WSL entries, WSL profile references and bumps reset token', () => {
    window.localStorage.clear();
    const { get } = createMockStore();
    const next = () => get();
    next().setWslProfileInjected('Ubuntu 20.04', 2, true);
    next().setWslDetectionResult({
      supported: true,
      distros: [{ name: 'Ubuntu 20.04', version: 2, isDefault: true, duplicateCount: 1 }],
    });
    next().setDefaultTerminalProfile('wsl:Ubuntu 20.04');
    next().setWorkspaceDefaultTerminalProfile('ws-1', 'wsl:Ubuntu 20.04');
    next().setWorkspaceDefaultTerminalProfile('ws-2', 'bash');
    next().setShellSelectorProfile('wsl:Ubuntu 20.04');
    next().setCenterTerminalProfile('wsl:Ubuntu 20.04');

    next().resetTerminalGroup();
    expect(next().injectedWslProfiles).toEqual([]);
    expect(next().wslDetectionResult).toBeNull();
    expect(next().defaultTerminalProfile).toBe('powershell');
    expect(next().shellSelectorProfile).toBe('powershell');
    expect(next().centerTerminalProfile).toBe('powershell');
    expect(next().workspaceDefaultProfiles).toEqual({ 'ws-1': 'powershell', 'ws-2': 'bash' });
    expect(next().terminalWslResetToken).toBe(1);
    flushCrossSliceWrites();
    expect(window.localStorage.getItem('adl:terminal.injectedWslProfiles')).toBe('[]');
    expect(window.localStorage.getItem('adl:terminal.wslDetectionResult')).toBe('null');
  });

  it('removeInjectedWslProfile deletes the row and resets global/workspace/shell references', () => {
    window.localStorage.clear();
    const { get } = createMockStore();
    const next = () => get();
    next().setWslProfileInjected('Ubuntu 20.04', 2, true);
    next().setDefaultTerminalProfile('wsl:Ubuntu 20.04');
    next().setWorkspaceDefaultTerminalProfile('ws-1', 'wsl:Ubuntu 20.04');
    next().setWorkspaceDefaultTerminalProfile('ws-2', 'bash');
    next().setShellSelectorProfile('wsl:Ubuntu 20.04');
    next().setCenterTerminalProfile('wsl:Ubuntu 20.04');

    next().removeInjectedWslProfile('Ubuntu 20.04');
    expect(next().injectedWslProfiles).toEqual([]);
    expect(next().defaultTerminalProfile).toBe('powershell');
    expect(next().shellSelectorProfile).toBe('powershell');
    expect(next().centerTerminalProfile).toBe('powershell');
    expect(next().workspaceDefaultProfiles).toEqual({ 'ws-1': 'powershell', 'ws-2': 'bash' });
    flushCrossSliceWrites();
    expect(window.localStorage.getItem('adl:terminal.defaultProfile')).toBe(
      JSON.stringify('powershell'),
    );
    expect(window.localStorage.getItem('adl:terminal.workspaceDefaultProfiles')).toBe(
      JSON.stringify({ 'ws-1': 'powershell', 'ws-2': 'bash' }),
    );
  });
});
