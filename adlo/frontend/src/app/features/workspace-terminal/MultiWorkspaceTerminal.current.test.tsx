import { describe, expect, it, afterEach, beforeEach } from 'vitest';
import { createRef } from 'react';
import { cleanup, fireEvent, render } from '@testing-library/react';
import { TCopyProvider } from '@i18n/TCopyContext';
import type { CopyDict } from '@i18n/types';
import type { RecentWorkspaceEntry } from '@shared/ipc';
import type { TerminalTabState } from '@stores/slices/terminalSlice';
import { useAppStore } from '@stores/slicedStore';
import { MultiWorkspaceTerminal } from './MultiWorkspaceTerminal';

afterEach(cleanup);

beforeEach(() => {
  useAppStore.setState({ terminalNavigatorActiveWorkspaceId: null });
});

const mockT = new Proxy({} as Record<string, string>, {
  get: (_, key) => (typeof key === 'string' ? key : ''),
}) as unknown as CopyDict;

function makeTab(id: string, workspaceId: string): TerminalTabState {
  const pane = { id: `${id}-pane`, profile: 'powershell', status: 'idle', colorIndex: 0 } as const;
  return {
    id,
    workspaceId,
    title: id,
    profile: 'powershell',
    panes: [pane],
    activePaneId: pane.id,
    isPinned: false,
    sortOrder: 0,
    location: 'panel',
  };
}

function makeWorkspace(id: string, name: string): RecentWorkspaceEntry {
  return {
    id,
    name,
    path: `C:/work/${id}`,
    rootPath: `C:/work/${id}`,
    available: true,
    removedFromSidebar: false,
    lastOpenedAt: 0,
    isPinned: false,
    pinnedOrder: 0,
    unpinnedOrder: 0,
  };
}

function renderTerminal(tabs: TerminalTabState[], workspaces: RecentWorkspaceEntry[]) {
  return render(
    <TCopyProvider t={mockT} locale="en-US">
      <MultiWorkspaceTerminal
        workspaces={workspaces}
        expandedStates={{ __independent__: true, 'ws-a': true, 'ws-b': true }}
        terminalTabs={tabs}
        activeTabId=""
        editingTabId={null}
        editValue=""
        editInputRef={createRef<HTMLInputElement | null>()}
        onToggleExpand={() => {}}
        onCreateTab={() => {}}
        onSelectTab={() => {}}
        onCloseTab={() => {}}
        onTogglePin={() => {}}
        onHideFromRightPanels={() => {}}
        onCloseAllTabs={() => {}}
        onDoubleClick={() => {}}
        onEditChange={() => {}}
        onEditSubmit={() => {}}
        onEditKeyDown={() => {}}
      />
    </TCopyProvider>,
  );
}

/** 顶层文件夹条目（`.adl-multitree-entry`），按名称定位。 */
function entryOf(container: HTMLElement, name: string): HTMLElement {
  const nameEl = Array.from(container.querySelectorAll('.adl-multitree-entry__name')).find(
    (el) => el.textContent === name,
  );
  const entry = nameEl?.closest('.adl-multitree-entry');
  if (!entry) {
    throw new Error(`no terminal entry for ${name}`);
  }
  return entry as HTMLElement;
}

/**
 * 顶层文件夹的「当前」指示（灰底 + 左侧竖线）由**用户点击**决定。
 *
 * 回归背景：用户反馈终端面板顶层文件夹既没有竖线也没有灰底。CSS 规则早已存在，
 * 缺的是「点击即选中」这条状态——此前点击只切换展开。这里锁住 JSX 侧语义。
 */
describe('terminal top-level folder current indicator', () => {
  it('marks nothing before the user selects a folder', () => {
    const { container } = renderTerminal(
      [makeTab('t-a', 'ws-a')],
      [makeWorkspace('ws-a', '项目甲'), makeWorkspace('ws-b', '项目乙')],
    );

    expect(container.querySelectorAll('.adl-multitree-entry.is-current')).toHaveLength(0);
  });

  it('marks the folder the user clicked, regardless of which tab is active', () => {
    // 活动标签属于 ws-a，但用户点了 ws-b 的名称——按点击语义应标记 ws-b。
    const { container } = renderTerminal(
      [makeTab('t-a', 'ws-a')],
      [makeWorkspace('ws-a', '项目甲'), makeWorkspace('ws-b', '项目乙')],
    );

    fireEvent.click(entryOf(container, '项目乙').querySelector('.adl-multitree-entry__namezone')!);

    expect(entryOf(container, '项目乙')).toHaveClass('is-current');
    expect(entryOf(container, '项目甲')).not.toHaveClass('is-current');
    expect(useAppStore.getState().terminalNavigatorActiveWorkspaceId).toBe('ws-b');
    // 点击目录只改「我在哪个分组」，不得改写新建终端的落点。
    expect(useAppStore.getState().terminalWorkspaceId).toBe('');
  });

  it('can select the independent group', () => {
    const { container } = renderTerminal([], []);

    fireEvent.click(
      entryOf(container, 'terminalIndependent').querySelector('.adl-multitree-entry__namezone')!,
    );

    expect(entryOf(container, 'terminalIndependent')).toHaveClass('is-current');
  });

  it('drops the indicator when the selected workspace is no longer selectable', () => {
    // 陈旧 id（工作区已从侧栏移除）派生式回退为空，不写回 store。
    useAppStore.setState({ terminalNavigatorActiveWorkspaceId: 'ws-gone' });

    const { container } = renderTerminal([], [makeWorkspace('ws-a', '项目甲')]);

    expect(container.querySelectorAll('.adl-multitree-entry.is-current')).toHaveLength(0);
    expect(useAppStore.getState().terminalNavigatorActiveWorkspaceId).toBe('ws-gone');
  });
});
