import { describe, expect, it } from 'vitest';
import type { TerminalTabState } from '@stores/slices/terminalSlice';
import { applyTerminalTabMove } from '../terminalTabDnd';

function makeTab(
  id: string,
  workspaceId: string,
  sortOrder: number,
  location?: 'panel' | 'center',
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

const ids = (tabs: TerminalTabState[]) => tabs.map((tab) => tab.id);
const workspaceOf = (tabs: TerminalTabState[], id: string) =>
  tabs.find((tab) => tab.id === id)?.workspaceId;

describe('applyTerminalTabMove', () => {
  it('插入到同工作区目标标签之前并重排 sortOrder', () => {
    const tabs = [makeTab('a', 'ws-1', 0), makeTab('b', 'ws-1', 1), makeTab('c', 'ws-1', 2)];
    const next = applyTerminalTabMove(tabs, {
      kind: 'insert',
      tabId: 'c',
      targetTabId: 'a',
      position: 'before',
    });

    expect(next && ids(next)).toEqual(['c', 'a', 'b']);
    expect(next?.map((tab) => tab.sortOrder)).toEqual([0, 1, 2]);
    expect(next?.every((tab) => tab.workspaceId === 'ws-1')).toBe(true);
  });

  it('跨工作区插入到目标标签之后，同时更新所属工作区', () => {
    const tabs = [makeTab('a', 'ws-1', 0), makeTab('b', 'ws-2', 1), makeTab('c', 'ws-1', 2)];
    const next = applyTerminalTabMove(tabs, {
      kind: 'insert',
      tabId: 'a',
      targetTabId: 'b',
      position: 'after',
    });

    expect(next && ids(next)).toEqual(['b', 'a', 'c']);
    expect(next && workspaceOf(next, 'a')).toBe('ws-2');
    expect(next?.map((tab) => tab.sortOrder)).toEqual([0, 1, 2]);
  });

  it('放入工作区文件夹时追加到该工作区已有标签末尾', () => {
    const tabs = [
      makeTab('a', 'ws-1', 0),
      makeTab('b', 'ws-2', 1),
      makeTab('c', 'ws-2', 2),
      makeTab('d', 'ws-1', 3),
    ];
    const next = applyTerminalTabMove(tabs, {
      kind: 'into',
      tabId: 'a',
      targetWorkspaceId: 'ws-2',
    });

    expect(next && ids(next)).toEqual(['b', 'c', 'a', 'd']);
    expect(next && workspaceOf(next, 'a')).toBe('ws-2');
  });

  it('放入目标工作区时写回传入的空 workspaceId', () => {
    const tabs = [makeTab('a', 'ws-1', 0), makeTab('b', 'ws-2', 1)];
    const next = applyTerminalTabMove(tabs, {
      kind: 'into',
      tabId: 'a',
      targetWorkspaceId: '',
    });

    expect(next && ids(next)).toEqual(['b', 'a']);
    expect(next && workspaceOf(next, 'a')).toBe('');
  });

  it('结果顺序与归属都未变化时返回 null（避免无意义写盘）', () => {
    const tabs = [makeTab('a', 'ws-1', 0), makeTab('b', 'ws-1', 1)];
    expect(
      applyTerminalTabMove(tabs, {
        kind: 'insert',
        tabId: 'b',
        targetTabId: 'a',
        position: 'after',
      }),
    ).toBeNull();
    expect(
      applyTerminalTabMove(tabs, {
        kind: 'into',
        tabId: 'b',
        targetWorkspaceId: 'ws-1',
      }),
    ).toBeNull();
  });

  it('重排面板标签时保留中心标签并保持其工作区', () => {
    const tabs = [
      makeTab('a', 'ws-1', 0, 'panel'),
      makeTab('center', 'ws-2', 1, 'center'),
      makeTab('b', 'ws-1', 2, 'panel'),
    ];
    const next = applyTerminalTabMove(tabs, {
      kind: 'insert',
      tabId: 'b',
      targetTabId: 'a',
      position: 'before',
    });

    expect(next && ids(next)).toEqual(['b', 'a', 'center']);
    expect(next?.find((tab) => tab.id === 'center')).toMatchObject({
      workspaceId: 'ws-2',
      location: 'center',
    });
  });

  it('目标标签或拖动标签不存在时返回 null', () => {
    const tabs = [makeTab('a', 'ws-1', 0)];
    expect(
      applyTerminalTabMove(tabs, {
        kind: 'insert',
        tabId: 'ghost',
        targetTabId: 'a',
        position: 'before',
      }),
    ).toBeNull();
    expect(
      applyTerminalTabMove(tabs, {
        kind: 'insert',
        tabId: 'a',
        targetTabId: 'ghost',
        position: 'before',
      }),
    ).toBeNull();
  });
});
