import { renderHook, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useAppStore } from '@stores/slicedStore';
import type { TerminalTabState } from '@stores/slices/terminalSliceTypes';
import { useTerminalPtyLifecycle } from '../useTerminalPtyLifecycle';
import { terminalPtyRuntime } from '../terminalPtyRuntime';
import { terminalXtermPool, type PooledXterm } from '../terminalXtermPool';
import { proposeTerminalGrid, readTerminalFontFamilyFromCss } from '../renderer/terminalFont';
import { clampTerminalFontSize } from '@stores/slices/terminalSliceTypes';

vi.mock('@xterm/addon-webgl', () => ({
  WebglAddon: class {
    onContextLoss(): void {}
    dispose(): void {}
  },
}));

interface PtyEvent {
  sessionId: string;
  data: string;
  terminated: boolean;
}

const initialActiveRightTool = useAppStore.getState().activeRightTool;

let emitPtyOutput: ((event: PtyEvent) => void) | null;
let subscribeSpy: ReturnType<typeof vi.fn>;
let writeSpy: ReturnType<typeof vi.fn>;
let killSpy: ReturnType<typeof vi.fn>;

function fakePooledEntry(): PooledXterm {
  return {
    terminal: { write: writeSpy, cols: 80 } as unknown as PooledXterm['terminal'],
    fitAddon: {} as PooledXterm['fitAddon'],
    hostEl: document.createElement('div'),
    sessionId: 's1',
    hostVisible: true,
  };
}

beforeEach(() => {
  terminalPtyRuntime.reset();
  emitPtyOutput = null;
  writeSpy = vi.fn();
  vi.spyOn(terminalXtermPool, 'get').mockImplementation(() => fakePooledEntry());
  subscribeSpy = vi.fn((cb: (event: PtyEvent) => void) => {
    emitPtyOutput = cb;
    return () => {};
  });
  (window as unknown as { digitalLife: unknown }).digitalLife = {
    subscribePtyOutput: subscribeSpy,
    pty: {
      create: vi.fn(async () => ({ ok: true, data: { sessionId: 's1' } })),
      input: vi.fn(),
      resize: vi.fn(),
      kill: (killSpy = vi.fn(() => Promise.resolve())),
    },
    systemMonitor: { snapshot: vi.fn(async () => ({ ok: false })) },
  };
  useAppStore.setState({
    activeRightTool: 'files',
    terminalTabs: [],
    terminalTabsById: {},
    terminalActiveTabId: '',
  });
});

afterEach(() => {
  vi.restoreAllMocks();
  terminalPtyRuntime.reset();
  delete (window as unknown as { digitalLife?: unknown }).digitalLife;
  useAppStore.setState({ activeRightTool: initialActiveRightTool });
});

describe('terminalPtyRuntime 应用级单例', () => {
  it('右面板未停在终端工具时也订阅输出，并把输出写入 pooled xterm（门控已移除）', () => {
    renderHook(() => useTerminalPtyLifecycle({ activeTab: undefined }));

    expect(subscribeSpy).toHaveBeenCalledTimes(1);
    emitPtyOutput?.({ sessionId: 's1', data: 'hello', terminated: false });

    expect(writeSpy).toHaveBeenCalledTimes(1);
    // rAF 预算落地带解析回调（记录落地耗时）；测试用假终端只关心写入内容。
    expect(writeSpy).toHaveBeenCalledWith('hello', expect.any(Function));
  });

  it('池条目不存在时把输出交给 pool 缓冲（首屏提示符不丢）', () => {
    renderHook(() => useTerminalPtyLifecycle({ activeTab: undefined }));
    vi.mocked(terminalXtermPool.get).mockReturnValueOnce(undefined);
    const bufferSpy = vi.spyOn(terminalXtermPool, 'write');

    emitPtyOutput?.({ sessionId: 's-buffer', data: 'hello', terminated: false });

    expect(bufferSpy).toHaveBeenCalledWith('s-buffer', 'hello');
  });

  it('terminated 事件后同一会话的尾随输出被忽略（retired 墓碑）', () => {
    renderHook(() => useTerminalPtyLifecycle({ activeTab: undefined }));
    const dropSpy = vi.spyOn(terminalXtermPool, 'dropPending');
    emitPtyOutput?.({ sessionId: 's1', data: '', terminated: true });
    writeSpy.mockClear();

    emitPtyOutput?.({ sessionId: 's1', data: 'tail', terminated: false });

    expect(dropSpy).toHaveBeenCalledWith('s1');
    expect(writeSpy).not.toHaveBeenCalled();
  });

  it('面板 + 中心双挂载时全局只订阅一次，单事件只写一次', () => {
    renderHook(() => useTerminalPtyLifecycle({ activeTab: undefined }));
    renderHook(() => useTerminalPtyLifecycle({ activeTab: undefined }));

    expect(subscribeSpy).toHaveBeenCalledTimes(1);
    emitPtyOutput?.({ sessionId: 's1', data: 'x', terminated: false });
    emitPtyOutput?.({ sessionId: 's1', data: 'y', terminated: false });

    expect(writeSpy).toHaveBeenCalledTimes(2);
  });

  it('handleCreatePane adds a pane and creates its PTY', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.handleCreatePane(tabId, 'bash');
    const tab = useAppStore.getState().terminalTabsById[tabId];
    expect(tab.panes).toHaveLength(2);
    expect(tab.panes[1].sessionId).toBeTruthy();
  });

  it('handleClosePane kills only that pane; last pane closes the tab', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    const paneId = useAppStore.getState().terminalAddPane(tabId, 'bash');
    terminalPtyRuntime.handleClosePane(tabId, paneId);
    expect(useAppStore.getState().terminalTabsById[tabId].panes).toHaveLength(1);
    const only = useAppStore.getState().terminalTabsById[tabId].panes[0].id;
    terminalPtyRuntime.handleClosePane(tabId, only);
    expect(useAppStore.getState().terminalTabsById[tabId]).toBeUndefined();
  });

  it('handleClosePane 释放会话时清 pending 缓冲', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    const first = useAppStore.getState().terminalTabsById[tabId].panes[0];
    await terminalPtyRuntime.activatePane(tabId, first.id);
    expect(useAppStore.getState().terminalTabsById[tabId].panes[0].sessionId).toBe('s1');
    useAppStore.getState().terminalAddPane(tabId, 'bash');

    const dropSpy = vi.spyOn(terminalXtermPool, 'dropPending');
    terminalPtyRuntime.handleClosePane(tabId, first.id);

    expect(dropSpy).toHaveBeenCalledWith('s1');
  });

  it('handleKillPane 杀死 PTY、标记窗格 terminated，但不释放 xterm 池（保留缓冲，Ruling C-7）', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.handleCreatePane(tabId, 'bash');
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[1];
    expect(pane.sessionId).toBe('s1');
    expect(terminalPtyRuntime.hasLiveSession('s1')).toBe(true);
    const releaseSpy = vi.spyOn(terminalXtermPool, 'release');
    const dropSpy = vi.spyOn(terminalXtermPool, 'dropPending');

    terminalPtyRuntime.handleKillPane({ tabId, paneId: pane.id, sessionId: pane.sessionId });

    expect(killSpy).toHaveBeenCalledWith('s1');
    expect(dropSpy).toHaveBeenCalledWith('s1');
    // Ruling C-7：杀死进程 ≠ 关闭窗格，池条目（最后一段输出）必须保留。
    expect(releaseSpy).not.toHaveBeenCalled();
    expect(terminalPtyRuntime.hasLiveSession('s1')).toBe(false);
    const after = useAppStore
      .getState()
      .terminalTabsById[tabId].panes.find((p) => p.id === pane.id);
    expect(after?.status).toBe('terminated');
    expect(after?.sessionId).toBe('s1');
  });

  it('handleSelectPane 重新激活已 kill 的窗格时复用旧 xterm（rekey）而不是释放重建', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.handleCreatePane(tabId, 'bash');
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[1];
    expect(pane.sessionId).toBe('s1');

    // kill 后窗格仍在、sessionId 仍在，但会话已不存活（Ruling C-7 保留缓冲）。
    terminalPtyRuntime.handleKillPane({ tabId, paneId: pane.id, sessionId: 's1' });
    expect(terminalPtyRuntime.hasLiveSession('s1')).toBe(false);

    const releaseSpy = vi.spyOn(terminalXtermPool, 'release');
    const rekeySpy = vi.spyOn(terminalXtermPool, 'rekey');
    const dropSpy = vi.spyOn(terminalXtermPool, 'dropPending');

    // 重新激活：复用旧池实例（rekey 改名 + 清屏），不再 release 后重建。
    terminalPtyRuntime.handleSelectPane(tabId, pane.id);

    await waitFor(
      () => {
        const after = useAppStore
          .getState()
          .terminalTabsById[tabId].panes.find((p) => p.id === pane.id);
        expect(rekeySpy).toHaveBeenCalledWith('s1', expect.any(String));
        expect(after?.sessionId).toBeTruthy();
      },
      { timeout: 5000 },
    );
    expect(dropSpy).toHaveBeenCalledWith('s1');
    expect(releaseSpy).not.toHaveBeenCalled();
  });

  it('会话替换时创建失败：旧 sessionId 已先清空，窗格回落错误态（H2 边界）', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.handleCreatePane(tabId, 'bash');
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[1];
    expect(pane.sessionId).toBe('s1');

    // kill 后窗格仍在、sessionId 仍在，但会话已不存活（Ruling C-7 保留缓冲）。
    terminalPtyRuntime.handleKillPane({ tabId, paneId: pane.id, sessionId: 's1' });
    expect(terminalPtyRuntime.hasLiveSession('s1')).toBe(false);

    const releaseSpy = vi.spyOn(terminalXtermPool, 'release');
    const createSpy = (
      window as unknown as { digitalLife: { pty: { create: ReturnType<typeof vi.fn> } } }
    ).digitalLife.pty.create;
    // 替换创建失败：旧会话 id 必须已清空，失败分支置 terminated 后 hasError 成立。
    createSpy.mockResolvedValueOnce({ ok: false, error: { message: 'shell not found' } });
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {});

    terminalPtyRuntime.handleSelectPane(tabId, pane.id);

    await waitFor(
      () => {
        const after = useAppStore
          .getState()
          .terminalTabsById[tabId].panes.find((p) => p.id === pane.id);
        expect(after?.status).toBe('terminated');
        expect(after?.sessionId).toBeUndefined();
      },
      { timeout: 5000 },
    );
    // 池条目仍在替换开始时释放：创建失败不改变「先释放旧池」的行为。
    expect(releaseSpy).toHaveBeenCalledWith('s1');
    expect(errorSpy).toHaveBeenCalled();
  });

  it('handleKillPane swallows a rejected kill (no floating promise), still marks terminated', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.handleCreatePane(tabId, 'bash');
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[1];
    killSpy.mockRejectedValueOnce(new Error('boom'));
    const warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => {});

    terminalPtyRuntime.handleKillPane({ tabId, paneId: pane.id, sessionId: pane.sessionId });
    await Promise.resolve();

    expect(warnSpy).toHaveBeenCalledWith('[pty] kill pane failed:', expect.any(Error));
    const after = useAppStore
      .getState()
      .terminalTabsById[tabId].panes.find((p) => p.id === pane.id);
    expect(after?.status).toBe('terminated');
  });

  it('非初始标签变为活动时，其全部无会话窗格都重建 shell（spec §10）', async () => {
    // 恢复场景：应用重启后会话被 kill，持久化的窗格没有存活会话。
    useAppStore.getState().terminalCreateTab('powershell');
    const tabBId = useAppStore.getState().terminalActiveTabId;
    useAppStore.getState().terminalAddPane(tabBId, 'bash');
    const tabB = useAppStore.getState().terminalTabsById[tabBId];
    expect(tabB.panes).toHaveLength(2);
    expect(tabB.panes.every((pane) => !pane.sessionId)).toBe(true);

    const { rerender } = renderHook(
      ({ activeTab }: { activeTab: TerminalTabState | undefined }) =>
        useTerminalPtyLifecycle({ activeTab }),
      { initialProps: { activeTab: undefined as TerminalTabState | undefined } },
    );

    // 该标签成为活动标签：其每个无会话窗格都应被激活并拿到 sessionId。
    rerender({ activeTab: tabB });

    await waitFor(
      () => {
        const panes = useAppStore.getState().terminalTabsById[tabBId].panes;
        expect(panes.every((pane) => pane.sessionId)).toBe(true);
      },
      { timeout: 5000 },
    );
  });

  it('terminalSetActivePane 点按已活动窗格时不发通知，切换窗格时才通知', () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    const first = useAppStore.getState().terminalTabsById[tabId].panes[0].id;
    const second = useAppStore.getState().terminalAddPane(tabId, 'bash');

    let notifications = 0;
    const unsub = useAppStore.subscribe(() => {
      notifications += 1;
    });

    // addPane 刚把 second 置为活动窗格：再次点按它是彻底的无操作。
    useAppStore.getState().terminalSetActivePane(tabId, second);
    expect(notifications).toBe(0);

    // 切到另一个窗格是真实变化：恰好通知一次。
    useAppStore.getState().terminalSetActivePane(tabId, first);
    expect(notifications).toBe(1);

    unsub();
  });

  it('激活时使用渲染度量网格尺寸创建 PTY', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[0];
    const host = document.createElement('div');
    host.dataset.paneId = pane.id;
    const canvas = document.createElement('div');
    canvas.className = 'adl-terminal-canvas';
    Object.defineProperty(canvas, 'clientWidth', { value: 640, configurable: true });
    Object.defineProperty(canvas, 'clientHeight', { value: 480, configurable: true });
    host.appendChild(canvas);
    document.body.appendChild(host);

    const createSpy = (
      window as unknown as { digitalLife: { pty: { create: ReturnType<typeof vi.fn> } } }
    ).digitalLife.pty.create;

    await terminalPtyRuntime.activatePane(tabId, pane.id);

    const expected = proposeTerminalGrid(
      632,
      464,
      {
        fontFamily: readTerminalFontFamilyFromCss(),
        fontSize: clampTerminalFontSize(useAppStore.getState().terminalFontSize),
        ligatures: true,
      },
      window.devicePixelRatio || 1,
    );
    expect(createSpy).toHaveBeenCalledWith(expect.objectContaining(expected));
    host.remove();
  });

  it('创建期间窗格被关闭：释放旧池条目并 kill 新会话', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.handleCreatePane(tabId, 'bash');
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[1];
    expect(pane.sessionId).toBe('s1');
    terminalPtyRuntime.handleKillPane({ tabId, paneId: pane.id, sessionId: 's1' });

    const createSpy = (
      window as unknown as { digitalLife: { pty: { create: ReturnType<typeof vi.fn> } } }
    ).digitalLife.pty.create;
    let resolveCreate!: (value: unknown) => void;
    createSpy.mockReturnValueOnce(new Promise((resolve) => (resolveCreate = resolve)));
    const releaseSpy = vi.spyOn(terminalXtermPool, 'release');

    terminalPtyRuntime.handleSelectPane(tabId, pane.id);
    await waitFor(() => expect(createSpy).toHaveBeenCalled(), { timeout: 5000 });
    useAppStore.getState().terminalRemovePane(tabId, pane.id);
    resolveCreate({ ok: true, data: { sessionId: 's-new' } });

    await waitFor(() => expect(releaseSpy).toHaveBeenCalledWith('s1'), { timeout: 5000 });
    expect(killSpy).toHaveBeenCalledWith('s-new');
  });

  it('创建抛异常：释放旧池条目并回落 terminated', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.handleCreatePane(tabId, 'bash');
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[1];
    terminalPtyRuntime.handleKillPane({ tabId, paneId: pane.id, sessionId: 's1' });

    const createSpy = (
      window as unknown as { digitalLife: { pty: { create: ReturnType<typeof vi.fn> } } }
    ).digitalLife.pty.create;
    createSpy.mockRejectedValueOnce(new Error('boom'));
    const releaseSpy = vi.spyOn(terminalXtermPool, 'release');
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {});

    terminalPtyRuntime.handleSelectPane(tabId, pane.id);

    await waitFor(
      () => {
        const after = useAppStore
          .getState()
          .terminalTabsById[tabId].panes.find((p) => p.id === pane.id);
        expect(after?.status).toBe('terminated');
      },
      { timeout: 5000 },
    );
    expect(releaseSpy).toHaveBeenCalledWith('s1');
    expect(errorSpy).toHaveBeenCalled();
  });

  it('handleSelectPane 激活无会话的窗格（点击空白窗格重建 shell）', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    const paneId = useAppStore.getState().terminalAddPane(tabId, 'bash');
    expect(useAppStore.getState().terminalTabsById[tabId].panes[1].sessionId).toBeUndefined();

    terminalPtyRuntime.handleSelectPane(tabId, paneId);

    await waitFor(
      () => {
        const pane = useAppStore
          .getState()
          .terminalTabsById[tabId].panes.find((p) => p.id === paneId);
        expect(pane?.sessionId).toBeTruthy();
      },
      { timeout: 5000 },
    );
  });
});
