import { describe, expect, it, beforeEach, afterEach } from 'vitest';
import { createStore } from 'zustand';
import { createTerminalSlice, type TerminalSlice } from '../terminalSlice';
import { flushCrossSliceWrites } from '../../storageHelpers';
import { registry } from '../../persisted/registry';
import { hydrateAll, resetHydrationForTest } from '../../persisted/hydrate';

const TERMINAL_KEY = 'adl:terminal.activeWorkspace';
/** 决定「新终端标签绑到哪个工作区」的另一个字段，不能被选中指示污染。 */
const TERMINAL_BIND_KEY = 'adl:terminal.workspaceId';

function makeStore() {
  return createStore<
    Pick<TerminalSlice, 'setTerminalNavigatorActiveWorkspace' | 'setTerminalWorkspaceId'>
  >((set, get) => {
    const slice = createTerminalSlice(set as never, get as never);
    return {
      setTerminalNavigatorActiveWorkspace: slice.setTerminalNavigatorActiveWorkspace,
      setTerminalWorkspaceId: slice.setTerminalWorkspaceId,
    };
  });
}

/**
 * 终端面板「当前顶层文件夹」的持久化链路。
 *
 * 回归背景：选中指示（`terminalNavigatorActiveWorkspaceId`）与新建落点
 * （`terminalWorkspaceId`）刻意分离；这里锁住「写盘 / 读取三态 / 水合回灌 /
 * 非法值回退」四项，以及「两者互不影响」。
 */
describe('terminal navigator active workspace persistence', () => {
  beforeEach(() => {
    localStorage.clear();
    resetHydrationForTest();
  });

  afterEach(() => {
    localStorage.clear();
    resetHydrationForTest();
  });

  it('writes the selected folder to localStorage', () => {
    const store = makeStore();
    store.getState().setTerminalNavigatorActiveWorkspace('ws-9');
    flushCrossSliceWrites();

    expect(JSON.parse(localStorage.getItem(TERMINAL_KEY) ?? 'null')).toBe('ws-9');
  });

  it('does not touch the new-terminal binding field', () => {
    // 点目录只表达「我在哪个分组」，不得改写新终端绑定的工作区。
    const store = makeStore();
    store.getState().setTerminalNavigatorActiveWorkspace('ws-9');
    flushCrossSliceWrites();

    expect(localStorage.getItem(TERMINAL_BIND_KEY)).toBeNull();
  });

  it('registry entry reads null / string / invalid triple-state', () => {
    const read = registry[TERMINAL_KEY].read!;
    expect(read(null)).toBeNull();
    expect(read('ws-9')).toBe('ws-9');
    expect(read(42)).toBeUndefined();
    expect(read({})).toBeUndefined();
  });

  it('hydrates the persisted selection back into the store field', () => {
    localStorage.setItem(TERMINAL_KEY, JSON.stringify('ws-t'));
    resetHydrationForTest();

    const { patch, dirtyKeys } = hydrateAll();
    expect(patch.terminalNavigatorActiveWorkspaceId).toBe('ws-t');
    expect(dirtyKeys).not.toContain(TERMINAL_KEY);
  });

  it('falls back to null and marks the key dirty on an invalid value', () => {
    localStorage.setItem(TERMINAL_KEY, JSON.stringify(42));
    resetHydrationForTest();

    const { patch, dirtyKeys } = hydrateAll();
    expect(patch.terminalNavigatorActiveWorkspaceId).toBeNull();
    expect(dirtyKeys).toContain(TERMINAL_KEY);
  });
});
