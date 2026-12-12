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

/**
 * 「点击外部取消顶层目录选中」——与浏览器面板同款（document 级）。
 *
 * 回归背景：用户要求终端面板像浏览器面板一样，点击主内容 / 其它空白处也能取消
 * 顶层目录的灰底 + 竖线；同时点文件夹头、标签行这类交互元素不得把刚选中的目录清掉。
 */
describe('terminal top-level folder click-outside dismissal', () => {
  it('clears the folder selection when clicking outside the navigator (e.g. main content)', () => {
    useAppStore.setState({ terminalNavigatorActiveWorkspaceId: 'ws-b' });
    const { container } = renderTerminal(
      [makeTab('t-a', 'ws-a')],
      [makeWorkspace('ws-a', '项目甲'), makeWorkspace('ws-b', '项目乙')],
    );
    expect(entryOf(container, '项目乙')).toHaveClass('is-current');

    fireEvent.click(document.body);

    expect(useAppStore.getState().terminalNavigatorActiveWorkspaceId).toBeNull();
    expect(container.querySelectorAll('.adl-multitree-entry.is-current')).toHaveLength(0);
  });

  it('keeps the selection when clicking a folder header, entry blank area, or the navigator resize handle', () => {
    useAppStore.setState({ terminalNavigatorActiveWorkspaceId: 'ws-a' });
    const { container } = renderTerminal(
      [makeTab('t-a', 'ws-a')],
      [makeWorkspace('ws-a', '项目甲')],
    );

    fireEvent.click(entryOf(container, '项目甲').querySelector('.adl-multitree-entry__namezone')!);
    expect(useAppStore.getState().terminalNavigatorActiveWorkspaceId).toBe('ws-a');

    fireEvent.click(container.querySelector('.adl-tool-list__item--terminal-tab')!);
    expect(useAppStore.getState().terminalNavigatorActiveWorkspaceId).toBe('ws-a');

    // 整条目录条目内空白（含 ul padding/gap）与导航列拖拽手柄都不算「外部点击」。
    const entry = entryOf(container, '项目甲');
    fireEvent.click(entry);
    expect(useAppStore.getState().terminalNavigatorActiveWorkspaceId).toBe('ws-a');

    const handle = document.createElement('div');
    handle.className = 'adl-tool-navigator__resize-handle';
    // 挂在目录条目之外：否则 closest('.adl-multitree-entry') 会先命中，
    // 删掉手柄选择器本用例仍然绿（空断言）。
    container.appendChild(handle);
    fireEvent.click(handle);
    expect(useAppStore.getState().terminalNavigatorActiveWorkspaceId).toBe('ws-a');
  });
});
