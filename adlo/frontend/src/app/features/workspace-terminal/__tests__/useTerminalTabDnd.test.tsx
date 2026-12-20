import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { act, cleanup, fireEvent, render } from '@testing-library/react';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import type { RecentWorkspaceEntry } from '@shared/ipc';
import type { TerminalTabState } from '@stores/slices/terminalSlice';
import { isPanelTab } from '@stores/slices/tabLocation';
import { useAppStore } from '@stores/slicedStore';
import { MultiWorkspaceTerminal } from '../MultiWorkspaceTerminal';

const originalRect = HTMLElement.prototype.getBoundingClientRect;

function makeTab(
  id: string,
  workspaceId: string,
  sortOrder: number,
  location: 'panel' | 'center' = 'panel',
): TerminalTabState {
  const pane = { id: `${id}-pane`, profile: 'powershell', status: 'idle', colorIndex: 0 } as const;
  return {
    id,
    workspaceId,
    title: id,
    profile: 'powershell',
    panes: [pane],
    activePaneId: pane.id,
    sortOrder,
    location,
  };
}

function makeWorkspace(id: string): RecentWorkspaceEntry {
  return {
    id,
    name: id,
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

function Harness({ workspaces }: { workspaces: RecentWorkspaceEntry[] }) {
  const allTabs = useAppStore((state) => state.terminalTabs);
  return (
    <TCopyProvider t={zhCN} locale="zh-CN">
      <MultiWorkspaceTerminal
        workspaces={workspaces}
        expandedStates={{ __independent__: true, 'ws-a': true, 'ws-b': true }}
        terminalTabs={allTabs.filter(isPanelTab)}
        activeTabId=""
        editingTabId={null}
        editValue=""
        editInputRef={{ current: null }}
        onToggleExpand={() => {}}
        onCreateTab={() => {}}
        onSelectTab={() => {}}
        onCloseTab={() => {}}
        onHideFromRightPanels={() => {}}
        onCloseAllTabs={() => {}}
        onDoubleClick={() => {}}
        onEditChange={() => {}}
        onEditSubmit={() => {}}
        onEditKeyDown={() => {}}
      />
    </TCopyProvider>
  );
}

function rect(top: number, left = 0, width = 200, height = 28): DOMRect {
  return {
    top,
    left,
    right: left + width,
    bottom: top + height,
    width,
    height,
    x: left,
    y: top,
    toJSON: () => ({}),
  } as DOMRect;
}

function setRect(element: HTMLElement, top: number, height = 28): void {
  element.getBoundingClientRect = () => rect(top, 0, 200, height);
}

function withElementFromPoint<T>(target: HTMLElement, run: () => T): T {
  const doc = document as Document & {
    elementFromPoint?: (x: number, y: number) => Element | null;
  };
  const original = doc.elementFromPoint;
  doc.elementFromPoint = () => target;
  try {
    return run();
  } finally {
    doc.elementFromPoint = original;
  }
}

function tabRow(container: HTMLElement, id: string): HTMLElement {
  const row = container.querySelector<HTMLElement>(`[data-terminal-tab-id="${id}"]`);
  if (!row) {
    throw new Error(`terminal tab row not found: ${id}`);
  }
  return row;
}

function entry(container: HTMLElement, workspaceId: string): HTMLElement {
  const element = container.querySelector<HTMLElement>(
    `.adl-multitree-entry[data-workspace-id="${workspaceId}"]`,
  );
  if (!element) {
    throw new Error(`workspace entry not found: ${workspaceId}`);
  }
  return element;
}

function workspaceHeader(container: HTMLElement, workspaceId: string): HTMLElement {
  return entry(container, workspaceId).querySelector<HTMLElement>('.adl-multitree-entry__header')!;
}

function rowsOf(container: HTMLElement, workspaceId: string): string[] {
  return Array.from(
    entry(container, workspaceId).querySelectorAll<HTMLElement>('[data-terminal-tab-id]'),
  ).map((row) => row.dataset.terminalTabId!);
}

function startDrag(source: HTMLElement, clientY = 60): void {
  setRect(source, 60);
  fireEvent.pointerDown(source, {
    button: 0,
    clientX: 10,
    clientY,
    pointerId: 1,
    buttons: 1,
  });
}

function moveOver(target: HTMLElement, clientY: number): void {
  withElementFromPoint(target, () => {
    fireEvent.pointerMove(window, {
      clientX: 10,
      clientY,
      pointerId: 1,
      buttons: 1,
    });
  });
}

function dropOver(target: HTMLElement, clientY: number): void {
  withElementFromPoint(target, () => {
    fireEvent.pointerUp(window, { clientX: 10, clientY, pointerId: 1 });
  });
}

beforeEach(() => {
  localStorage.clear();
  useAppStore.setState({
    terminalTabs: [],
    terminalTabsById: {},
    terminalActiveTabId: '',
    centerTabs: [],
    centerActiveTabId: '',
    terminalNavigatorActiveWorkspaceId: null,
    terminalWorkspaceExpanded: {},
  });
});

afterEach(() => {
  cleanup();
  HTMLElement.prototype.getBoundingClientRect = originalRect;
  document.body.classList.remove('adl-tree-dnd-dragging');
  document.body.classList.remove('adl-tree-dnd-not-allowed');
});

describe('MultiWorkspaceTerminal 终端标签拖拽', () => {
  const workspaces = [makeWorkspace('ws-a'), makeWorkspace('ws-b')];

  it('抬起副本保留图标与名称并省略悬停操作按钮', () => {
    const tabs = [makeTab('a', 'ws-a', 0), makeTab('c', 'ws-b', 1)];
    useAppStore.setState({
      terminalTabs: tabs,
      terminalTabsById: Object.fromEntries(tabs.map((tab) => [tab.id, tab])),
    });
    const { container } = render(<Harness workspaces={workspaces} />);
    const source = tabRow(container, 'a');
    const target = tabRow(container, 'c');
    setRect(target, 100);

    startDrag(source);
    moveOver(target, 105);

    const ghost = document.querySelector<HTMLElement>('.adl-browser-dnd-lift');
    expect(ghost).not.toBeNull();
    expect(ghost!.classList.contains('adl-browser-dnd-lift--terminal-tab')).toBe(true);
    expect(ghost!.querySelector('.adl-tool-list__item-actions')).toBeNull();
    expect(ghost!.querySelectorAll('button')).toHaveLength(1);
    expect(ghost!.querySelector('svg')).not.toBeNull();
    expect(ghost!.querySelector('.adl-clip-tab__label')?.textContent).toBe('a');

    dropOver(target, 105);
  });

  it('跨工作区插入到目标标签之前：更新工作区、顺序并显示抬起副本/插入线', () => {
    const tabs = [makeTab('a', 'ws-a', 0), makeTab('b', 'ws-a', 1), makeTab('c', 'ws-b', 2)];
    useAppStore.setState({
      terminalTabs: tabs,
      terminalTabsById: Object.fromEntries(tabs.map((tab) => [tab.id, tab])),
    });
    const { container } = render(<Harness workspaces={workspaces} />);

    const source = tabRow(container, 'a');
    const target = tabRow(container, 'c');
    setRect(target, 100);

    startDrag(source);
    moveOver(target, 105);

    expect(document.querySelector('.adl-browser-dnd-lift')).not.toBeNull();
    expect(document.querySelector('.adl-dnd-overlay .adl-dnd-insert-line')).not.toBeNull();
    expect(document.body.classList.contains('adl-tree-dnd-dragging')).toBe(true);

    dropOver(target, 105);

    const state = useAppStore.getState();
    expect(state.terminalTabs.map((tab) => tab.id)).toEqual(['b', 'a', 'c']);
    expect(state.terminalTabsById['a'].workspaceId).toBe('ws-b');
    expect(state.terminalTabs.map((tab) => tab.sortOrder)).toEqual([0, 1, 2]);
    expect(rowsOf(container, 'ws-a')).toEqual(['b']);
    expect(rowsOf(container, 'ws-b')).toEqual(['a', 'c']);
    expect(document.querySelector('.adl-browser-dnd-lift')).toBeNull();
    expect(document.querySelector('.adl-dnd-overlay')).toBeNull();
    expect(document.body.classList.contains('adl-tree-dnd-dragging')).toBe(false);
  });

  it('放入工作区文件夹后，经中心显示再返回右侧面板仍留在该工作区', () => {
    const tabs = [makeTab('a', 'ws-a', 0), makeTab('b', 'ws-a', 1), makeTab('c', 'ws-b', 2)];
    useAppStore.setState({
      terminalTabs: tabs,
      terminalTabsById: Object.fromEntries(tabs.map((tab) => [tab.id, tab])),
    });
    const { container } = render(<Harness workspaces={workspaces} />);

    const source = tabRow(container, 'a');
    const header = workspaceHeader(container, 'ws-b');
    setRect(header, 200, 24);

    startDrag(source);
    moveOver(header, 212);

    expect(document.querySelector('.adl-dnd-overlay .adl-dnd-into')).not.toBeNull();

    dropOver(header, 212);

    expect(useAppStore.getState().terminalTabsById['a'].workspaceId).toBe('ws-b');
    expect(rowsOf(container, 'ws-b')).toEqual(['c', 'a']);

    act(() => {
      useAppStore.getState().centerShowTerminalTab('a');
    });
    expect(rowsOf(container, 'ws-b')).toEqual(['c']);

    const centerTab = useAppStore.getState().centerTabs.find((tab) => tab.refId === 'a');
    expect(centerTab).toBeDefined();
    act(() => {
      useAppStore.getState().centerReturnToPanel(centerTab!.id);
    });

    expect(useAppStore.getState().terminalTabsById['a']).toMatchObject({
      workspaceId: 'ws-b',
      location: 'panel',
    });
    expect(rowsOf(container, 'ws-a')).toEqual(['b']);
    expect(rowsOf(container, 'ws-b')).toEqual(['c', 'a']);
    expect(tabRow(container, 'a').closest('[data-workspace-id]')).toBe(entry(container, 'ws-b'));
  });

  it('拖入独立终端目录：DOM 映射为空 workspaceId 并归入独立目录', () => {
    const tabs = [makeTab('a', 'ws-a', 0)];
    useAppStore.setState({
      terminalTabs: tabs,
      terminalTabsById: Object.fromEntries(tabs.map((tab) => [tab.id, tab])),
    });
    const { container } = render(<Harness workspaces={workspaces} />);

    const source = tabRow(container, 'a');
    const header = workspaceHeader(container, '__independent__');
    setRect(header, 200, 24);

    startDrag(source);
    moveOver(header, 212);

    expect(document.querySelector('.adl-dnd-overlay .adl-dnd-into')).not.toBeNull();

    dropOver(header, 212);

    expect(useAppStore.getState().terminalTabsById['a'].workspaceId).toBe('');
    expect(rowsOf(container, '__independent__')).toEqual(['a']);
    expect(tabRow(container, 'a').closest('[data-workspace-id]')).toBe(
      entry(container, '__independent__'),
    );
  });

  it('顶层工作区文件夹不可拖拽', () => {
    const tabs = [makeTab('a', 'ws-a', 0), makeTab('c', 'ws-b', 1)];
    useAppStore.setState({
      terminalTabs: tabs,
      terminalTabsById: Object.fromEntries(tabs.map((tab) => [tab.id, tab])),
    });
    const { container } = render(<Harness workspaces={workspaces} />);

    const headerA = workspaceHeader(container, 'ws-a');
    const headerB = workspaceHeader(container, 'ws-b');
    setRect(headerA, 100, 24);
    setRect(headerB, 200, 24);

    fireEvent.pointerDown(headerA, {
      button: 0,
      clientX: 10,
      clientY: 110,
      pointerId: 1,
      buttons: 1,
    });
    withElementFromPoint(headerB, () => {
      fireEvent.pointerMove(window, {
        clientX: 10,
        clientY: 210,
        pointerId: 1,
        buttons: 1,
      });
      expect(document.querySelector('.adl-browser-dnd-lift')).toBeNull();
      expect(document.querySelector('.adl-dnd-overlay')).toBeNull();
      fireEvent.pointerUp(window, { clientX: 10, clientY: 210, pointerId: 1 });
    });

    expect(useAppStore.getState().terminalTabs.map((tab) => tab.id)).toEqual(['a', 'c']);
    expect(useAppStore.getState().terminalTabs.map((tab) => tab.workspaceId)).toEqual([
      'ws-a',
      'ws-b',
    ]);
  });

  it('拖到自身显示禁用光标且放下无变化', () => {
    const tabs = [makeTab('a', 'ws-a', 0)];
    useAppStore.setState({
      terminalTabs: tabs,
      terminalTabsById: Object.fromEntries(tabs.map((tab) => [tab.id, tab])),
    });
    const { container } = render(<Harness workspaces={workspaces} />);
    const source = tabRow(container, 'a');
    setRect(source, 100);

    startDrag(source);
    moveOver(source, 114);

    expect(document.body.classList.contains('adl-tree-dnd-not-allowed')).toBe(true);
    expect(document.querySelector('.adl-dnd-overlay')).toBeNull();

    dropOver(source, 114);

    expect(useAppStore.getState().terminalTabs.map((tab) => tab.id)).toEqual(['a']);
    expect(document.body.classList.contains('adl-tree-dnd-not-allowed')).toBe(false);
  });
});
