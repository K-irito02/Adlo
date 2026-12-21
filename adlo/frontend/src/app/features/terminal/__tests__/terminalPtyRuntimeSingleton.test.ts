import { renderHook, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useAppStore } from '@stores/slicedStore';
import type { TerminalTabState } from '@stores/slices/terminalSliceTypes';
import { useTerminalPtyLifecycle } from '../useTerminalPtyLifecycle';
import { terminalPtyRuntime } from '../terminalPtyRuntime';
import { proposeTerminalGrid, readTerminalFontFamilyFromCss } from '../renderer/terminalFont';
import { clampTerminalFontSize } from '@stores/slices/terminalSliceTypes';

interface PtyEvent {
  sessionId: string;
  data: string;
  terminated: boolean;
}

const initialActiveRightTool = useAppStore.getState().activeRightTool;

let emitPtyOutput: ((event: PtyEvent) => void) | null;
let subscribeSpy: ReturnType<typeof vi.fn>;
let killSpy: ReturnType<typeof vi.fn>;
let createSpy: ReturnType<typeof vi.fn>;

beforeEach(() => {
  terminalPtyRuntime.reset();
  emitPtyOutput = null;
  subscribeSpy = vi.fn((cb: (event: PtyEvent) => void) => {
    emitPtyOutput = cb;
    return () => {};
  });
  createSpy = vi.fn(async () => ({ ok: true, data: { sessionId: 's1' } }));
  (window as unknown as { digitalLife: unknown }).digitalLife = {
    subscribePtyOutput: subscribeSpy,
    pty: {
      create: createSpy,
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
  it('面板 + 中心双挂载时全局只订阅一次，terminated 事件标记对应窗格', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.activatePane(
      tabId,
      useAppStore.getState().terminalTabsById[tabId].panes[0].id,
    );

    renderHook(() => useTerminalPtyLifecycle({ activeTab: undefined }));
    renderHook(() => useTerminalPtyLifecycle({ activeTab: undefined }));
    expect(subscribeSpy).toHaveBeenCalledTimes(1);

    emitPtyOutput?.({ sessionId: 's1', data: '', terminated: true });
    expect(terminalPtyRuntime.hasLiveSession('s1')).toBe(false);
    expect(useAppStore.getState().terminalTabsById[tabId].panes[0].status).toBe('terminated');
    expect(useAppStore.getState().terminalTabsById[tabId].panes[0].sessionId).toBe('s1');
  });

  it('普通输出事件不改变运行时状态', () => {
    renderHook(() => useTerminalPtyLifecycle({ activeTab: undefined }));
    emitPtyOutput?.({ sessionId: 's1', data: 'hello', terminated: false });
    expect(terminalPtyRuntime.hasLiveSession('s1')).toBe(false);
  });

  it('reset 后退订输出，重复 ensureStarted 不会重复订阅', () => {
    terminalPtyRuntime.ensureStarted();
    terminalPtyRuntime.ensureStarted();
    expect(subscribeSpy).toHaveBeenCalledTimes(1);
    terminalPtyRuntime.reset();
    terminalPtyRuntime.ensureStarted();
    expect(subscribeSpy).toHaveBeenCalledTimes(2);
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

  it('handleClosePane kills the session and clears pending input', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    const first = useAppStore.getState().terminalTabsById[tabId].panes[0];
    await terminalPtyRuntime.activatePane(tabId, first.id);
    expect(useAppStore.getState().terminalTabsById[tabId].panes[0].sessionId).toBe('s1');
    terminalPtyRuntime.handleClosePane(tabId, first.id);
    expect(killSpy).toHaveBeenCalledWith('s1');
  });

  it('handleKillPane kills PTY, marks pane terminated and keeps sessionId', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.handleCreatePane(tabId, 'bash');
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[1];
    expect(pane.sessionId).toBe('s1');
    expect(terminalPtyRuntime.hasLiveSession('s1')).toBe(true);

    terminalPtyRuntime.handleKillPane({ tabId, paneId: pane.id, sessionId: pane.sessionId });

    expect(killSpy).toHaveBeenCalledWith('s1');
    expect(terminalPtyRuntime.hasLiveSession('s1')).toBe(false);
    const after = useAppStore
      .getState()
      .terminalTabsById[tabId].panes.find((p) => p.id === pane.id);
    expect(after?.status).toBe('terminated');
    expect(after?.sessionId).toBe('s1');
  });

  it('handleSelectPane 重新激活已 kill 的窗格时创建新会话', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.handleCreatePane(tabId, 'bash');
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[1];
    expect(pane.sessionId).toBe('s1');

    terminalPtyRuntime.handleKillPane({ tabId, paneId: pane.id, sessionId: 's1' });
    expect(terminalPtyRuntime.hasLiveSession('s1')).toBe(false);

    createSpy.mockResolvedValueOnce({ ok: true, data: { sessionId: 's2' } });
    terminalPtyRuntime.handleSelectPane(tabId, pane.id);

    await waitFor(
      () => {
        const after = useAppStore
          .getState()
          .terminalTabsById[tabId].panes.find((p) => p.id === pane.id);
        expect(after?.sessionId).toBe('s2');
        expect(after?.status).toBe('running');
      },
      { timeout: 5000 },
    );
    expect(createSpy).toHaveBeenCalledTimes(2);
  });

  it('会话替换时创建失败：旧 sessionId 已先清空，窗格回落错误态（H2 边界）', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.handleCreatePane(tabId, 'bash');
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[1];
    expect(pane.sessionId).toBe('s1');

    terminalPtyRuntime.handleKillPane({ tabId, paneId: pane.id, sessionId: 's1' });
    expect(terminalPtyRuntime.hasLiveSession('s1')).toBe(false);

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

    useAppStore.getState().terminalSetActivePane(tabId, second);
    expect(notifications).toBe(0);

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

  it('创建期间窗格被关闭：kill 新会话且不写入已移除窗格', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.handleCreatePane(tabId, 'bash');
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[1];
    expect(pane.sessionId).toBe('s1');
    terminalPtyRuntime.handleKillPane({ tabId, paneId: pane.id, sessionId: 's1' });

    let resolveCreate!: (value: unknown) => void;
    createSpy.mockReturnValueOnce(
      new Promise((resolve) => {
        resolveCreate = resolve;
      }),
    );

    terminalPtyRuntime.handleSelectPane(tabId, pane.id);
    await waitFor(() => expect(createSpy).toHaveBeenCalledTimes(2), { timeout: 5000 });
    useAppStore.getState().terminalRemovePane(tabId, pane.id);
    resolveCreate({ ok: true, data: { sessionId: 's-new' } });

    await waitFor(() => expect(killSpy).toHaveBeenCalledWith('s-new'), { timeout: 5000 });
  });

  it('创建抛异常：回落 terminated', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.handleCreatePane(tabId, 'bash');
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[1];
    terminalPtyRuntime.handleKillPane({ tabId, paneId: pane.id, sessionId: 's1' });

    createSpy.mockRejectedValueOnce(new Error('boom'));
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
