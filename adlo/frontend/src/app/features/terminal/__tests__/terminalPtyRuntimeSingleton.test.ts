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
  terminated?: boolean;
}

interface PtyControlEvent {
  kind: 'pwd';
  sessionId: string;
  cwd: string;
}

const initialActiveRightTool = useAppStore.getState().activeRightTool;

let emitPtyOutput: ((event: PtyEvent) => void) | null;
let emitPtyEvent: ((event: PtyControlEvent) => void) | null;
let subscribeSpy: ReturnType<typeof vi.fn>;
let subscribeEventsSpy: ReturnType<typeof vi.fn>;
let unsubEventsSpy: ReturnType<typeof vi.fn>;
let killSpy: ReturnType<typeof vi.fn>;
let createSpy: ReturnType<typeof vi.fn>;
let resizeSpy: ReturnType<typeof vi.fn>;

beforeEach(() => {
  terminalPtyRuntime.reset();
  emitPtyOutput = null;
  emitPtyEvent = null;
  subscribeSpy = vi.fn((cb: (event: PtyEvent) => void) => {
    emitPtyOutput = cb;
    return () => {};
  });
  unsubEventsSpy = vi.fn();
  subscribeEventsSpy = vi.fn((cb: (event: PtyControlEvent) => void) => {
    emitPtyEvent = cb;
    return unsubEventsSpy;
  });
  createSpy = vi.fn(async () => ({ ok: true, data: { sessionId: 's1' } }));
  (window as unknown as { digitalLife: unknown }).digitalLife = {
    subscribePtyOutput: subscribeSpy,
    pty: {
      create: createSpy,
      input: vi.fn(),
      resize: (resizeSpy = vi.fn()),
      kill: (killSpy = vi.fn(() => Promise.resolve())),
      subscribeEvents: subscribeEventsSpy,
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
  useAppStore.setState({
    activeRightTool: initialActiveRightTool,
    defaultTerminalProfile: 'powershell',
    injectedWslProfiles: [],
    errorToasts: [],
    toasts: [],
    appInfo: undefined,
  });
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

    emitPtyOutput?.({ sessionId: 's1', terminated: true });
    expect(useAppStore.getState().terminalTabsById[tabId].panes[0].status).toBe('terminated');
    expect(useAppStore.getState().terminalTabsById[tabId].panes[0].sessionId).toBe('s1');
  });

  it('未终止事件不改变运行时状态', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.activatePane(
      tabId,
      useAppStore.getState().terminalTabsById[tabId].panes[0].id,
    );
    renderHook(() => useTerminalPtyLifecycle({ activeTab: undefined }));
    emitPtyOutput?.({ sessionId: 's1' });
    expect(terminalPtyRuntime.isCreatedSession('s1')).toBe(true);
    expect(useAppStore.getState().terminalTabsById[tabId].panes[0].status).not.toBe('terminated');
  });

  it('reset 后退订输出，重复 ensureStarted 不会重复订阅', () => {
    terminalPtyRuntime.ensureStarted();
    terminalPtyRuntime.ensureStarted();
    expect(subscribeSpy).toHaveBeenCalledTimes(1);
    terminalPtyRuntime.reset();
    terminalPtyRuntime.ensureStarted();
    expect(subscribeSpy).toHaveBeenCalledTimes(2);
  });

  it('reset 同时退订 pwd 事件；重复 ensureStarted 只订阅一次事件', () => {
    terminalPtyRuntime.ensureStarted();
    terminalPtyRuntime.ensureStarted();
    expect(subscribeEventsSpy).toHaveBeenCalledTimes(1);
    terminalPtyRuntime.reset();
    expect(unsubEventsSpy).toHaveBeenCalledTimes(1);
    terminalPtyRuntime.ensureStarted();
    expect(subscribeEventsSpy).toHaveBeenCalledTimes(2);
  });

  it('pwd 事件写入 tabCwd 并在重建同标签会话时作为 cwd 传入', async () => {
    terminalPtyRuntime.ensureStarted();
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[0];
    await terminalPtyRuntime.activatePane(tabId, pane.id);
    expect(createSpy).toHaveBeenCalledTimes(1);

    emitPtyEvent?.({ kind: 'pwd', sessionId: 's1', cwd: 'C:\\work' });
    terminalPtyRuntime.handleKillPane({ tabId, paneId: pane.id, sessionId: 's1' });
    createSpy.mockResolvedValueOnce({ ok: true, data: { sessionId: 's2' } });
    terminalPtyRuntime.handleSelectPane(tabId, pane.id);
    await waitFor(() => expect(createSpy).toHaveBeenCalledTimes(2));
    expect(createSpy).toHaveBeenLastCalledWith(expect.objectContaining({ cwd: 'C:\\work' }));
  });

  it('bash 的 MSYS pwd 事件转换为 Windows 路径后用于重建 cwd', async () => {
    terminalPtyRuntime.ensureStarted();
    useAppStore.getState().terminalCreateTab('bash');
    const tabId = useAppStore.getState().terminalActiveTabId;
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[0];
    await terminalPtyRuntime.activatePane(tabId, pane.id);
    emitPtyEvent?.({ kind: 'pwd', sessionId: 's1', cwd: '/e/project' });
    terminalPtyRuntime.handleKillPane({ tabId, paneId: pane.id, sessionId: 's1' });
    createSpy.mockResolvedValueOnce({ ok: true, data: { sessionId: 's2' } });
    terminalPtyRuntime.handleSelectPane(tabId, pane.id);
    await waitFor(() => expect(createSpy).toHaveBeenCalledTimes(2));
    expect(createSpy).toHaveBeenLastCalledWith(expect.objectContaining({ cwd: 'E:\\project' }));
  });

  it('handleCreatePane adds a pane and creates its PTY', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.handleCreatePane(tabId, 'bash');
    const tab = useAppStore.getState().terminalTabsById[tabId];
    expect(tab.panes).toHaveLength(2);
    expect(tab.panes[1].sessionId).toBeTruthy();
  });

  it('handleCreatePane uses a preset paneId, inserts after the active pane, returns it and rejects duplicate ids', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    const firstId = useAppStore.getState().terminalTabsById[tabId].panes[0].id;
    const secondId = useAppStore.getState().terminalAddPane(tabId, 'bash');
    useAppStore.getState().terminalSetActivePane(tabId, firstId);

    const created = await terminalPtyRuntime.handleCreatePane(tabId, 'bash', 'preset-pane');
    expect(created).toBe('preset-pane');
    const tab = useAppStore.getState().terminalTabsById[tabId];
    expect(tab.panes.map((pane) => pane.id)).toEqual([firstId, 'preset-pane', secondId]);
    expect(tab.activePaneId).toBe('preset-pane');
    expect(tab.panes[1].profile).toBe('bash');
    expect(tab.panes[1].sessionId).toBeTruthy();
    expect(createSpy).toHaveBeenCalledTimes(1);

    createSpy.mockClear();
    const before = useAppStore.getState().terminalTabsById[tabId].panes;
    const duplicate = await terminalPtyRuntime.handleCreatePane(tabId, 'bash', 'preset-pane');
    expect(duplicate).toBeUndefined();
    expect(useAppStore.getState().terminalTabsById[tabId].panes).toEqual(before);
    expect(createSpy).not.toHaveBeenCalled();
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

  it('handleClosePane kills the session', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    const first = useAppStore.getState().terminalTabsById[tabId].panes[0];
    await terminalPtyRuntime.activatePane(tabId, first.id);
    expect(useAppStore.getState().terminalTabsById[tabId].panes[0].sessionId).toBe('s1');
    terminalPtyRuntime.handleClosePane(tabId, first.id);
    expect(killSpy).toHaveBeenCalledWith('s1');
  });

  it('sends cell metrics on the first same-grid resize and when only metrics change', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[0];
    await terminalPtyRuntime.activatePane(tabId, pane.id);
    const ref = { tabId, paneId: pane.id, sessionId: 's1' };
    // 初始 attach 记下 80x24，但尚无字体度量；本用例覆盖首次同网格 resize 仍携带度量上报。
    terminalPtyRuntime.handleTerminalResize(ref, 80, 24, 7.6, 15);
    expect(resizeSpy).toHaveBeenCalledWith('s1', 80, 24, 7.6, 15);
    // 字体 / DPR 变化导致度量变化但网格未变，也要重新下发。
    terminalPtyRuntime.handleTerminalResize(ref, 80, 24, 8, 16);
    expect(resizeSpy).toHaveBeenCalledTimes(2);
    expect(resizeSpy).toHaveBeenLastCalledWith('s1', 80, 24, 8, 16);
    // 完全相同的度量不重复上报。
    terminalPtyRuntime.handleTerminalResize(ref, 80, 24, 8, 16);
    expect(resizeSpy).toHaveBeenCalledTimes(2);
  });

  it('handleKillPane kills PTY, marks pane terminated and keeps sessionId', async () => {
    useAppStore.getState().terminalCreateTab('powershell');
    const tabId = useAppStore.getState().terminalActiveTabId;
    await terminalPtyRuntime.handleCreatePane(tabId, 'bash');
    const pane = useAppStore.getState().terminalTabsById[tabId].panes[1];
    expect(pane.sessionId).toBe('s1');
    expect(terminalPtyRuntime.isCreatedSession('s1')).toBe(true);

    terminalPtyRuntime.handleKillPane({ tabId, paneId: pane.id, sessionId: pane.sessionId });

    expect(killSpy).toHaveBeenCalledWith('s1');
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

  it('handleCreateTab 命中失效 WSL 默认终端：不建标签、不回退 PowerShell、弹提示卡并移出三处', async () => {
    const detectWsl = vi.fn().mockResolvedValue({
      ok: true,
      data: { supported: true, distros: [] },
    });
    (window as unknown as { digitalLife: { env?: unknown } }).digitalLife.env = { detectWsl };
    useAppStore.setState({
      defaultTerminalProfile: 'wsl:CentOS 7',
      injectedWslProfiles: [{ name: 'CentOS 7', version: 2, status: 'active', inMenus: true }],
      appInfo: { config: { language: 'zh-CN' } } as never,
    });

    await terminalPtyRuntime.handleCreateTab(undefined, '');

    expect(useAppStore.getState().terminalTabs).toHaveLength(0);
    expect(createSpy).not.toHaveBeenCalled();
    expect(useAppStore.getState().injectedWslProfiles[0]).toMatchObject({
      status: 'invalid',
      inMenus: false,
    });
    expect(useAppStore.getState().errorToasts[0]?.title).toContain('CentOS 7');
    expect(useAppStore.getState().errorToasts[0]?.detail).toContain('未回退到 PowerShell');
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
