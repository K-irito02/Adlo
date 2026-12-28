import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { act, fireEvent, render, screen } from '@testing-library/react';
import { CenterTerminalView } from '../CenterTerminalView';
import { TCopyProvider } from '@i18n/TCopyContext';
import { useAppStore } from '@stores/slicedStore';
import type { CopyDict } from '@i18n/types';
import type { TerminalTabState } from '@stores/slices/terminalSlice';
import { createAppInfo } from '../../../../test-fixtures/appInfo';
import { flushCrossSliceWrites } from '@stores/storageHelpers';

// 中心终端视图的渲染组合测试：隔离 PTY 生命周期（本文件不验证真实 PTY，
// 只验证「选择器 → 绑定 → 会话工具栏/内容区」的视图接线）。真实 PTY 行为由
// terminal 回归套件覆盖。
const ptyMock = vi.hoisted(() => ({
  handleCreatePane: vi.fn(),
}));

vi.mock('@features/terminal/useTerminalPtyLifecycle', () => ({
  useTerminalPtyLifecycle: () => ({
    handleTerminalResize: vi.fn(),
    handleCreatePane: ptyMock.handleCreatePane,
    handleClosePane: vi.fn(),
    handleCreateTab: vi.fn(),
    handleSelectTab: vi.fn(),
    handleCloseTab: vi.fn(),
    handleCloseAllTabs: vi.fn(),
  }),
}));

// 布局 Hook 的 spy：断言工具栏控件确实调用 setMode / resetAuto / splitPane / swapPaneRects。
const paneLayoutMock = vi.hoisted(() => ({
  setMode: vi.fn((_mode: string) => {}),
  resetAuto: vi.fn(() => {}),
  splitPane: vi.fn((_activeId: string, _direction: string, _newPaneId: string) => true),
  swapPaneRects: vi.fn((_a: string, _b: string) => {}),
  handleDividerPointerDown: vi.fn(),
  handleFreeDragPointerDown: vi.fn(),
}));

vi.mock('@features/terminal/useTerminalPaneLayout', () => ({
  useTerminalPaneLayout: (params: { paneIds: string[] }) => ({
    layout: {
      mode: 'equal' as const,
      tree: null,
      freeRects: {},
      // 保留 params 引用，避免 mock 工厂参数未使用告警
      paneIds: params.paneIds,
    },
    setMode: paneLayoutMock.setMode,
    resetAuto: paneLayoutMock.resetAuto,
    handleDividerPointerDown: paneLayoutMock.handleDividerPointerDown,
    handleFreeDragPointerDown: paneLayoutMock.handleFreeDragPointerDown,
    splitPane: paneLayoutMock.splitPane,
    swapPaneRects: paneLayoutMock.swapPaneRects,
  }),
}));

const t = {
  menuNewTerminal: '新建终端',
  terminalBindWorkspace: '绑定工作区',
  terminalIndependent: '默认终端目录',
  terminalTypeLabel: '终端类型',
  toolTerminal: '终端',
  terminalMoreActions: '更多操作',
  terminalKillProcess: '杀死进程',
  terminalAddPane: '增加终端',
  terminalSplitUp: '向上新建终端',
  terminalSplitDown: '向下新建终端',
  terminalSplitLeft: '向左新建终端',
  terminalSplitRight: '向右新建终端',
  terminalSplitTooSmall: '当前窗格空间不足，无法继续分屏',
  terminalSplitMenuLabel: '选择新建终端的方向',
  terminalPaneClose: '关闭窗口',
  terminalPaneBorders: '边界线',
  terminalActiveHighlight: '活动窗口高亮',
  terminalFontIncrease: '增大字号',
  terminalFontDecrease: '减小字号',
  terminalFontReset: '重置字号',
  terminalKillProcessHintTitle: '结束鼠标最近一次所点击的终端窗口',
  terminalKillProcessHintBody: '· 只影响这一格',
  terminalPaneMaximize: '最大化',
  terminalPaneRestore: '还原',
  terminalShellNotFound: '终端不可用：无法启动终端会话。',
  terminalLayoutEqual: '均分',
  terminalLayoutFree: '自由',
  terminalLayoutModeLabel: '终端布局模式',
  terminalAutoLayout: '恢复自动布局',
  terminalCustomLayout: '自定义布局',
  close: '关闭',
  terminalPaneResizeDivider: '调整窗格大小',
  terminalLayoutCardSwap: '交换位置',
  terminalLayoutCardSwapConfirm: '交换',
  terminalLayoutCardSwapRevert: '撤回',
  terminalLayoutCardSwapCancel: '取消',
  terminalLayoutCardSwapMode: '进入交换位置模式',
  terminalLayoutCardAnnotateHint: '双击方块标注（限 1 字符）',
  terminalLayoutCardSwapHint: '点击两个需要交换位置的方块',
  centerReturnEntryLabel: '入口页',
  centerReturnEntryTitle: '返回入口页',
} as unknown as CopyDict;

function makeTerminalTab(id: string, location: 'panel' | 'center'): TerminalTabState {
  const pane = {
    id: `${id}-pane0`,
    profile: 'powershell',
    status: 'idle',
    colorIndex: 0,
  } as const;
  return {
    id,
    workspaceId: '',
    title: 'PowerShell',
    profile: 'powershell',
    panes: [pane],
    activePaneId: pane.id,
    sortOrder: 1,
    location,
  };
}

/** 可用工作区条目（字段与 RecentWorkspaceEntry 结构一致，按需扩展） */
function makeWorkspace(id: string, name: string) {
  return {
    id,
    path: `E:\\${id}`,
    rootPath: `E:\\${id}`,
    name,
    lastOpenedAt: 1,
    isPinned: false,
    pinnedOrder: 0,
    unpinnedOrder: 0,
    removedFromSidebar: false,
    available: true,
  };
}

function makeMultiPaneTab(id: string, count: number): TerminalTabState {
  const panes = Array.from({ length: count }, (_, index) => ({
    id: `${id}-pane${index}`,
    profile: 'powershell' as const,
    status: 'idle' as const,
    colorIndex: index,
  }));
  return {
    id,
    workspaceId: '',
    title: 'PowerShell',
    profile: 'powershell',
    panes,
    activePaneId: panes[0].id,
    sortOrder: 1,
    location: 'center',
  };
}

function renderView(centerTabId: string, terminalTabId: string | null) {
  return render(
    <TCopyProvider t={t} locale="zh-CN">
      <CenterTerminalView centerTabId={centerTabId} terminalTabId={terminalTabId} />
    </TCopyProvider>,
  );
}

/** jsdom PointerEvent 构造丢弃坐标，改用带坐标的 MouseEvent 派发（与卡片测试同因）。 */
function dispatchPointer(
  target: Element | Document,
  type: 'pointerdown' | 'pointermove' | 'pointerup' | 'pointercancel',
  init: MouseEventInit = {},
): void {
  act(() => {
    target.dispatchEvent(
      new MouseEvent(type, { bubbles: true, cancelable: true, composed: true, ...init }),
    );
  });
}

beforeEach(() => {
  vi.clearAllMocks();
  paneLayoutMock.splitPane.mockReturnValue(true);
  useAppStore.setState({
    centerTabs: [{ id: 'c1', kind: 'terminal', refId: null, createdAt: 1 }],
    centerActiveTabId: 'c1',
    terminalTabs: [],
    terminalTabsById: {},
    terminalActiveTabId: '',
    recentWorkspaces: [],
    injectedWslProfiles: [],
    shellSelectorProfile: 'powershell',
    centerTerminalProfile: 'powershell',
    centerTerminalWorkspaceId: '',
    errorToasts: [],
    toasts: [],
  });
});

afterEach(() => {
  vi.clearAllMocks();
  delete (window as unknown as { digitalLife?: unknown }).digitalLife;
  useAppStore.setState({ appInfo: undefined });
});

describe('CenterTerminalView', () => {
  it('refId=null 时渲染终端选择器且不显示「新建终端」卡片标题', () => {
    const { container } = renderView('c1', null);
    expect(screen.getByRole('button', { name: '新建终端' })).toBeTruthy();
    expect(screen.getByRole('button', { name: '终端类型' })).toBeTruthy();
    expect(container.querySelector('.adl-center-terminal__chooser-title')).toBeNull();
  });

  it('refId=null 时显示「返回入口页」按钮，点击后就地变回入口页', () => {
    renderView('c1', null);
    const back = screen.getByRole('button', { name: '返回入口页' });
    expect(back.getAttribute('title')).toBe('返回入口页');
    expect(back.textContent).toContain('入口页');
    expect(back.querySelector('svg')).toBeTruthy();

    fireEvent.click(back);

    const s = useAppStore.getState();
    expect(s.centerTabs).toHaveLength(1);
    expect(s.centerTabs[0]).toMatchObject({ id: 'c1', kind: 'launcher', refId: null });
  });

  it('选择器创建终端：移动到中心并回填 refId', () => {
    const panelTab = makeTerminalTab('tp', 'panel');
    useAppStore.setState({
      terminalTabs: [panelTab],
      terminalTabsById: { tp: panelTab },
      terminalActiveTabId: 'tp',
    });

    renderView('c1', null);
    fireEvent.click(screen.getByRole('button', { name: '新建终端' }));

    const s = useAppStore.getState();
    const created = s.terminalTabs.find((x) => x.location === 'center');
    expect(created).toBeTruthy();
    expect(s.centerTabs.find((c) => c.id === 'c1')?.refId).toBe(created?.id);
    // 面板活动标签被重夹：不再指向已移入中心的标签
    expect(s.terminalActiveTabId).not.toBe(created?.id);
  });

  it('绑定工作区下拉可选并作用于新建终端：新标签带所选 workspaceId', () => {
    useAppStore.setState({
      recentWorkspaces: [makeWorkspace('ws-1', '工作区一'), makeWorkspace('ws-2', '工作区二')],
    });

    renderView('c1', null);

    // SettingsSelect 为自定义 listbox：触发器 button + 经 Portal 挂 body 的菜单
    fireEvent.click(screen.getByRole('button', { name: '绑定工作区' }));
    fireEvent.click(screen.getByRole('option', { name: '工作区二' }));
    expect(screen.getByRole('button', { name: '绑定工作区' }).textContent).toContain('工作区二');

    fireEvent.click(screen.getByRole('button', { name: '新建终端' }));

    const created = useAppStore.getState().terminalTabs.find((x) => x.location === 'center');
    expect(created?.workspaceId).toBe('ws-2');
  });

  it('terminal type is a SettingsSelect dropdown including injected WSL profiles', async () => {
    const detectWsl = vi.fn().mockResolvedValue({
      ok: true,
      data: {
        supported: true,
        distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: true, duplicateCount: 1 }],
      },
    });
    (window as unknown as { digitalLife?: unknown }).digitalLife = {
      env: { detectWsl },
      appInfo: { config: { language: 'zh-CN' } },
    };
    useAppStore.setState({
      injectedWslProfiles: [{ name: 'Ubuntu 24.04', version: 2, status: 'active', inMenus: true }],
    });
    renderView('c1', null);

    fireEvent.click(screen.getByRole('button', { name: '终端类型' }));
    fireEvent.click(screen.getByRole('option', { name: 'Ubuntu 24.04' }));
    await vi.waitFor(() =>
      expect(screen.getByRole('button', { name: '终端类型' }).textContent).toContain(
        'Ubuntu 24.04',
      ),
    );
    expect(detectWsl).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole('button', { name: '新建终端' }));
    await vi.waitFor(() =>
      expect(
        useAppStore.getState().terminalTabs.find((tab) => tab.location === 'center')?.profile,
      ).toBe('wsl:Ubuntu 24.04'),
    );
    expect(detectWsl).toHaveBeenCalledTimes(2);
  });

  it('does not create a terminal or fall back to PowerShell when the selected WSL is missing', async () => {
    const detectWsl = vi.fn().mockResolvedValue({
      ok: true,
      data: { supported: true, distros: [] },
    });
    (window as unknown as { digitalLife?: unknown }).digitalLife = {
      env: { detectWsl },
      appInfo: { config: { language: 'zh-CN' } },
    };
    useAppStore.setState({
      centerTerminalProfile: 'wsl:CentOS 7',
      injectedWslProfiles: [{ name: 'CentOS 7', version: 2, status: 'active', inMenus: true }],
    });
    useAppStore.setState({
      centerTabs: [{ id: 'c1', kind: 'terminal', refId: null, createdAt: 1 }],
      centerActiveTabId: 'c1',
      terminalTabs: [],
      terminalTabsById: {},
      terminalActiveTabId: '',
    });
    renderView('c1', null);

    fireEvent.click(screen.getByRole('button', { name: '新建终端' }));
    await vi.waitFor(() =>
      expect(useAppStore.getState().errorToasts[0]?.title).toContain('CentOS 7'),
    );
    expect(useAppStore.getState().terminalTabs).toHaveLength(0);
    expect(useAppStore.getState().injectedWslProfiles[0]).toMatchObject({
      status: 'invalid',
      inMenus: false,
    });
    expect(detectWsl).toHaveBeenCalledTimes(1);
  });

  it('ignores a late WSL selection guard result after switching to a built-in profile', async () => {
    let resolveDetect!: (value: unknown) => void;
    const detectWsl = vi.fn().mockReturnValue(
      new Promise((resolve) => {
        resolveDetect = resolve;
      }),
    );
    (window as unknown as { digitalLife?: unknown }).digitalLife = {
      env: { detectWsl },
      appInfo: { config: { language: 'zh-CN' } },
    };
    useAppStore.setState({
      injectedWslProfiles: [{ name: 'Ubuntu 24.04', version: 2, status: 'active', inMenus: true }],
    });
    renderView('c1', null);

    fireEvent.click(screen.getByRole('button', { name: '终端类型' }));
    fireEvent.click(screen.getByRole('option', { name: 'Ubuntu 24.04' }));
    fireEvent.click(screen.getByRole('button', { name: '终端类型' }));
    fireEvent.click(screen.getByRole('option', { name: 'Bash' }));
    expect(screen.getByRole('button', { name: '终端类型' }).textContent).toContain('Bash');

    await act(async () => {
      resolveDetect({
        ok: true,
        data: {
          supported: true,
          distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: false, duplicateCount: 1 }],
        },
      });
    });
    expect(screen.getByRole('button', { name: '终端类型' }).textContent).toContain('Bash');
    expect(screen.getByRole('button', { name: '终端类型' }).textContent).not.toContain(
      'Ubuntu 24.04',
    );
  });

  it('disables chooser controls and creates only once while the WSL guard is pending', async () => {
    let resolveCreate!: (value: unknown) => void;
    const detectWsl = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        data: {
          supported: true,
          distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: false, duplicateCount: 1 }],
        },
      })
      .mockReturnValueOnce(
        new Promise((resolve) => {
          resolveCreate = resolve;
        }),
      );
    (window as unknown as { digitalLife?: unknown }).digitalLife = {
      env: { detectWsl },
      appInfo: { config: { language: 'zh-CN' } },
    };
    useAppStore.setState({
      injectedWslProfiles: [{ name: 'Ubuntu 24.04', version: 2, status: 'active', inMenus: true }],
    });
    renderView('c1', null);
    fireEvent.click(screen.getByRole('button', { name: '终端类型' }));
    fireEvent.click(screen.getByRole('option', { name: 'Ubuntu 24.04' }));
    await vi.waitFor(() =>
      expect(screen.getByRole('button', { name: '终端类型' }).textContent).toContain(
        'Ubuntu 24.04',
      ),
    );

    fireEvent.click(screen.getByRole('button', { name: '新建终端' }));
    const createButton = screen.getByRole('button', { name: '新建终端' }) as HTMLButtonElement;
    expect(createButton.disabled).toBe(true);
    expect((screen.getByRole('button', { name: '终端类型' }) as HTMLButtonElement).disabled).toBe(
      true,
    );
    expect((screen.getByRole('button', { name: '绑定工作区' }) as HTMLButtonElement).disabled).toBe(
      true,
    );
    fireEvent.click(createButton);
    expect(detectWsl).toHaveBeenCalledTimes(2);
    expect(useAppStore.getState().terminalTabs).toHaveLength(0);

    await act(async () => {
      resolveCreate({
        ok: true,
        data: {
          supported: true,
          distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: false, duplicateCount: 1 }],
        },
      });
    });
    expect(
      useAppStore.getState().terminalTabs.filter((tab) => tab.location === 'center'),
    ).toHaveLength(1);
    expect(detectWsl).toHaveBeenCalledTimes(2);
  });

  it('所选工作区变为不可用后回退为「默认终端目录」（不展示裸 ID、不绑定失效工作区）', () => {
    useAppStore.setState({ recentWorkspaces: [makeWorkspace('ws-1', '工作区一')] });
    renderView('c1', null);

    fireEvent.click(screen.getByRole('button', { name: '绑定工作区' }));
    fireEvent.click(screen.getByRole('option', { name: '工作区一' }));
    expect(screen.getByRole('button', { name: '绑定工作区' }).textContent).toContain('工作区一');

    // 卡片打开期间该工作区变为不可用 → 下拉与创建都回退到「默认终端目录」
    act(() => {
      useAppStore.setState({
        recentWorkspaces: [{ ...makeWorkspace('ws-1', '工作区一'), available: false }],
      });
    });

    expect(screen.getByRole('button', { name: '绑定工作区' }).textContent).toContain(
      '默认终端目录',
    );
    fireEvent.click(screen.getByRole('button', { name: '新建终端' }));
    const created = useAppStore.getState().terminalTabs.find((x) => x.location === 'center');
    expect(created?.workspaceId).toBe('');
  });

  it('选择器与右侧终端面板 Shell 解耦，并把终端类型/绑定工作区各自持久化', () => {
    useAppStore.setState({
      shellSelectorProfile: 'bash',
      terminalWorkspaceId: 'ws-right',
      centerTerminalProfile: 'powershell',
      centerTerminalWorkspaceId: '',
      recentWorkspaces: [makeWorkspace('ws-1', '工作区一'), makeWorkspace('ws-2', '工作区二')],
    });
    const { unmount } = renderView('c1', null);
    expect(screen.getByRole('button', { name: '终端类型' }).textContent).toContain('PowerShell');
    expect(screen.getByRole('button', { name: '终端类型' }).textContent).not.toContain('Bash');

    fireEvent.click(screen.getByRole('button', { name: '终端类型' }));
    fireEvent.click(screen.getByRole('option', { name: 'CMD' }));
    fireEvent.click(screen.getByRole('button', { name: '绑定工作区' }));
    fireEvent.click(screen.getByRole('option', { name: '工作区二' }));

    const state = useAppStore.getState();
    expect(state.centerTerminalProfile).toBe('cmd');
    expect(state.centerTerminalWorkspaceId).toBe('ws-2');
    // 右侧终端面板与侧栏默认终端的 Shell/工作区状态不受影响。
    expect(state.shellSelectorProfile).toBe('bash');
    expect(state.terminalWorkspaceId).toBe('ws-right');
    flushCrossSliceWrites();
    expect(window.localStorage.getItem('adl:terminal.centerProfile')).toBe(JSON.stringify('cmd'));
    expect(window.localStorage.getItem('adl:terminal.centerWorkspaceId')).toBe(
      JSON.stringify('ws-2'),
    );

    // 重新挂载后保留中心选择器自己的持久值，而不是右侧面板的 shellSelectorProfile。
    unmount();
    renderView('c1', null);
    expect(screen.getByRole('button', { name: '终端类型' }).textContent).toContain('CMD');
    expect(screen.getByRole('button', { name: '绑定工作区' }).textContent).toContain('工作区二');
  });

  it('terminalTabId 非空时工具栏含菜单与增加终端，内容区渲染一个窗格', () => {
    const centerTerm = makeTerminalTab('tc', 'center');
    useAppStore.setState({
      terminalTabs: [centerTerm],
      terminalTabsById: { tc: centerTerm },
      terminalActiveTabId: 'tc',
    });

    const { container } = renderView('c1', 'tc');

    expect(screen.getByRole('button', { name: '更多操作' })).toBeTruthy();
    expect(screen.getByRole('button', { name: '增加终端' })).toBeTruthy();
    // 旧的单双列 / 交换 / 新建终端 / 目录导航入口全部移除
    expect(screen.queryByRole('button', { name: '单列' })).toBeNull();
    expect(screen.queryByRole('button', { name: '双列' })).toBeNull();
    expect(screen.queryByRole('button', { name: /交换/ })).toBeNull();
    expect(screen.queryByRole('button', { name: '新建终端' })).toBeNull();
    expect(screen.queryByRole('button', { name: '终端目录' })).toBeNull();
    expect(screen.queryByRole('button', { name: '返回入口页' })).toBeNull();
    // 内容区渲染一个窗格，内含一个实时终端
    expect(container.querySelectorAll('.adl-terminal-pane')).toHaveLength(1);
    expect(container.querySelectorAll('.adl-terminal-canvas')).toHaveLength(1);
    expect(container.querySelector('.adl-terminal-live')).not.toBeNull();
  });

  it('工具栏渲染均分/自由分段与恢复自动布局，并分别调用 setMode / resetAuto', () => {
    const centerTerm = makeTerminalTab('tc', 'center');
    useAppStore.setState({
      terminalTabs: [centerTerm],
      terminalTabsById: { tc: centerTerm },
      terminalActiveTabId: 'tc',
    });

    renderView('c1', 'tc');

    const equalBtn = screen.getByRole('button', { name: '均分' });
    const freeBtn = screen.getByRole('button', { name: '自由' });
    const resetBtn = screen.getByRole('button', { name: '恢复自动布局' });
    // 分段选择器：aria-pressed 反映当前 mode（mock 为 equal）。
    expect(equalBtn.getAttribute('aria-pressed')).toBe('true');
    expect(freeBtn.getAttribute('aria-pressed')).toBe('false');

    fireEvent.click(freeBtn);
    expect(paneLayoutMock.setMode).toHaveBeenCalledWith('free');

    fireEvent.click(resetBtn);
    expect(paneLayoutMock.resetAuto).toHaveBeenCalledTimes(1);
  });

  it('会话已终止且无 session 时用项目 warning SVG 图标（非硬编码字符）', () => {
    const deadPane = {
      id: 'td-pane0',
      profile: 'powershell',
      status: 'terminated',
      colorIndex: 0,
    } as const;
    const dead: TerminalTabState = {
      ...makeTerminalTab('td', 'center'),
      panes: [deadPane],
      activePaneId: deadPane.id,
    };
    useAppStore.setState({
      terminalTabs: [dead],
      terminalTabsById: { td: dead },
      terminalActiveTabId: 'td',
    });

    const { container } = renderView('c1', 'td');

    expect(screen.getByText('终端不可用：无法启动终端会话。')).toBeTruthy();
    // 装饰性 SVG 图标，不再是 '⚠' 文字符。
    expect(container.querySelector('.adl-terminal-error-note svg')).toBeTruthy();
    expect(screen.queryByText('⚠')).toBeNull();
  });
});

describe('CenterTerminalView 自定义布局卡片接线', () => {
  function setTwoPaneTab(): void {
    const tab = makeMultiPaneTab('tc', 2);
    useAppStore.setState({
      terminalTabs: [tab],
      terminalTabsById: { tc: tab },
      terminalActiveTabId: 'tc',
    });
  }

  it('自定义布局按钮开合卡片，渲染与窗格数一致的方块，外部点击关闭', () => {
    setTwoPaneTab();
    const { container } = renderView('c1', 'tc');

    expect(container.querySelector('.adl-layout-card')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: '自定义布局' }));
    expect(container.querySelector('.adl-layout-card')).not.toBeNull();
    expect(container.querySelectorAll('.adl-layout-card__tile')).toHaveLength(2);

    fireEvent.mouseDown(document.body);
    expect(container.querySelector('.adl-layout-card')).toBeNull();
  });

  it('Esc 关闭卡片', () => {
    setTwoPaneTab();
    const { container } = renderView('c1', 'tc');

    fireEvent.click(screen.getByRole('button', { name: '自定义布局' }));
    expect(container.querySelector('.adl-layout-card')).not.toBeNull();

    fireEvent.keyDown(document, { key: 'Escape' });
    expect(container.querySelector('.adl-layout-card')).toBeNull();
  });

  it('卡片拖拽到另一块上对调：同时交换 store 窗格顺序与布局 rect（不再重排）', () => {
    setTwoPaneTab();
    const { container } = renderView('c1', 'tc');

    fireEvent.click(screen.getByRole('button', { name: '自定义布局' }));
    const tiles = Array.from(container.querySelectorAll<HTMLElement>('.adl-layout-card__tile'));
    tiles.forEach((tile, index) => {
      const left = index * 100;
      tile.getBoundingClientRect = () =>
        ({
          left,
          top: 0,
          right: left + 100,
          bottom: 100,
          width: 100,
          height: 100,
          x: left,
          y: 0,
          toJSON: () => ({}),
        }) as DOMRect;
    });
    dispatchPointer(tiles[0], 'pointerdown', { button: 0, clientX: 50, clientY: 50 });
    dispatchPointer(document, 'pointermove', { clientX: 150, clientY: 50 });
    dispatchPointer(document, 'pointerup', { clientX: 150, clientY: 50 });

    expect(useAppStore.getState().terminalTabsById['tc'].panes.map((pane) => pane.id)).toEqual([
      'tc-pane1',
      'tc-pane0',
    ]);
    expect(paneLayoutMock.swapPaneRects).toHaveBeenCalledWith('tc-pane0', 'tc-pane1');
  });

  it('卡片交换模式点选两块：同时调用 store 顺序交换与布局 rect 交换', () => {
    setTwoPaneTab();
    const { container } = renderView('c1', 'tc');

    fireEvent.click(screen.getByRole('button', { name: '自定义布局' }));
    fireEvent.click(screen.getByRole('button', { name: '进入交换位置模式' }));
    const tiles = container.querySelectorAll('.adl-layout-card__tile');
    fireEvent.click(tiles[0]);
    fireEvent.click(tiles[1]);
    fireEvent.click(screen.getByRole('button', { name: '交换' }));

    expect(useAppStore.getState().terminalTabsById['tc'].panes.map((pane) => pane.id)).toEqual([
      'tc-pane1',
      'tc-pane0',
    ]);
    expect(paneLayoutMock.swapPaneRects).toHaveBeenCalledWith('tc-pane0', 'tc-pane1');
  });

  it('卡片双击标注接线到 store（terminalUpdatePane，限 1 码点）', () => {
    setTwoPaneTab();
    const { container } = renderView('c1', 'tc');

    fireEvent.click(screen.getByRole('button', { name: '自定义布局' }));
    fireEvent.doubleClick(container.querySelectorAll('.adl-layout-card__tile')[0]);
    const input = container.querySelector('.adl-layout-card__label-input') as HTMLInputElement;
    fireEvent.change(input, { target: { value: '中文' } });
    fireEvent.keyDown(input, { key: 'Enter' });

    expect(useAppStore.getState().terminalTabsById['tc'].panes[0].label).toBe('中');
  });

  it('清空标注写入 undefined，使序列化时省略 label 键', () => {
    setTwoPaneTab();
    const { container } = renderView('c1', 'tc');

    fireEvent.click(screen.getByRole('button', { name: '自定义布局' }));
    fireEvent.doubleClick(container.querySelectorAll('.adl-layout-card__tile')[0]);
    const input = container.querySelector('.adl-layout-card__label-input') as HTMLInputElement;
    fireEvent.change(input, { target: { value: '' } });
    fireEvent.keyDown(input, { key: 'Enter' });

    const pane = useAppStore.getState().terminalTabsById['tc'].panes[0];
    expect(pane.label).toBeUndefined();
    expect(JSON.stringify(pane)).not.toContain('"label"');
  });

  it('编辑标注时按 Esc 只取消编辑，不关闭卡片', () => {
    setTwoPaneTab();
    const { container } = renderView('c1', 'tc');

    fireEvent.click(screen.getByRole('button', { name: '自定义布局' }));
    fireEvent.doubleClick(container.querySelectorAll('.adl-layout-card__tile')[0]);
    const input = container.querySelector('.adl-layout-card__label-input') as HTMLInputElement;

    fireEvent.keyDown(input, { key: 'Escape' });

    expect(container.querySelector('.adl-layout-card__label-input')).toBeNull();
    expect(container.querySelector('.adl-layout-card')).not.toBeNull();
  });

  it('中心宿主每个窗格只渲染最大化 / 关闭动作，不再有「清空内容」按钮', () => {
    const tab = makeMultiPaneTab('tc', 2);
    useAppStore.setState({
      terminalTabs: [tab],
      terminalTabsById: { tc: tab },
      terminalActiveTabId: 'tc',
    });

    const { container } = renderView('c1', 'tc');

    const actions = container.querySelectorAll('.adl-terminal-region-actions');
    expect(actions).toHaveLength(2);
    actions.forEach((group) => {
      expect(group.querySelectorAll('button')).toHaveLength(2);
    });
    expect(screen.queryByRole('button', { name: '清空内容' })).toBeNull();
  });
});

describe('CenterTerminalView 四向新建接线', () => {
  function setPaneTab(count: number) {
    const tab = makeMultiPaneTab('tc', count);
    useAppStore.setState({
      terminalTabs: [tab],
      terminalTabsById: { tc: tab },
      terminalActiveTabId: 'tc',
    });
    return tab;
  }

  function stubBtnRect(button: HTMLElement) {
    button.getBoundingClientRect = () =>
      ({
        left: 0,
        top: 0,
        right: 30,
        bottom: 30,
        width: 30,
        height: 30,
        x: 0,
        y: 0,
        toJSON: () => ({}),
      }) as DOMRect;
  }

  it('四象限点击：按方向调用 splitPane 并把同一个预分配 paneId 交给 PTY 生命周期', () => {
    setPaneTab(1);
    renderView('c1', 'tc');
    const addBtn = screen.getByRole('button', { name: '增加终端' });
    stubBtnRect(addBtn);

    fireEvent.click(addBtn, { detail: 1, clientX: 15, clientY: 3 });
    expect(paneLayoutMock.splitPane).toHaveBeenCalledTimes(1);
    const [activeId, direction, newPaneId] = paneLayoutMock.splitPane.mock.calls[0];
    expect(activeId).toBe('tc-pane0');
    expect(direction).toBe('up');
    expect(typeof newPaneId).toBe('string');
    expect(newPaneId).not.toBe('');
    expect(ptyMock.handleCreatePane).toHaveBeenCalledWith('tc', undefined, newPaneId);

    paneLayoutMock.splitPane.mockClear();
    ptyMock.handleCreatePane.mockClear();
    fireEvent.click(addBtn, { detail: 1, clientX: 27, clientY: 15 });
    expect(paneLayoutMock.splitPane.mock.calls[0][1]).toBe('right');
    fireEvent.click(addBtn, { detail: 1, clientX: 15, clientY: 27 });
    expect(paneLayoutMock.splitPane.mock.calls[1][1]).toBe('down');
    fireEvent.click(addBtn, { detail: 1, clientX: 3, clientY: 15 });
    expect(paneLayoutMock.splitPane.mock.calls[2][1]).toBe('left');
  });

  it('splitPane 拒绝（窗格过小）时不创建窗格并提示空间不足', () => {
    setPaneTab(1);
    paneLayoutMock.splitPane.mockReturnValueOnce(false);
    renderView('c1', 'tc');
    const addBtn = screen.getByRole('button', { name: '增加终端' });
    stubBtnRect(addBtn);
    fireEvent.click(addBtn, { detail: 1, clientX: 15, clientY: 3 });
    expect(ptyMock.handleCreatePane).not.toHaveBeenCalled();
    const toasts = useAppStore.getState().toasts;
    expect(toasts.some((toast) => toast.message === '当前窗格空间不足，无法继续分屏')).toBe(true);
  });

  it('键盘聚焦按钮后方向键直接分屏，Enter 打开四向菜单', () => {
    setPaneTab(1);
    renderView('c1', 'tc');
    const addBtn = screen.getByRole('button', { name: '增加终端' });
    fireEvent.keyDown(addBtn, { key: 'ArrowRight' });
    expect(paneLayoutMock.splitPane.mock.calls[0][1]).toBe('right');
    fireEvent.click(addBtn, { detail: 0 });
    expect(screen.getByRole('menu', { name: '选择新建终端的方向' })).toBeTruthy();
    expect(screen.getAllByRole('menuitem')).toHaveLength(4);
  });

  it('终端上下文快捷键：在终端面板内按 Alt+Shift+方向键触发对应分屏，焦点在面板外不触发', () => {
    setPaneTab(2);
    const { container } = renderView('c1', 'tc');
    const pane = container.querySelector('.adl-terminal-live') as HTMLElement;
    fireEvent.keyDown(pane, { key: 'ArrowRight', altKey: true, shiftKey: true });
    expect(paneLayoutMock.splitPane).toHaveBeenCalledTimes(1);
    expect(paneLayoutMock.splitPane.mock.calls[0][1]).toBe('right');
    expect(ptyMock.handleCreatePane).toHaveBeenCalledTimes(1);

    // 面板外（如编辑器 / 设置输入框）不触发
    paneLayoutMock.splitPane.mockClear();
    ptyMock.handleCreatePane.mockClear();
    const outside = document.createElement('input');
    document.body.appendChild(outside);
    fireEvent.keyDown(outside, { key: 'ArrowLeft', altKey: true, shiftKey: true });
    expect(paneLayoutMock.splitPane).not.toHaveBeenCalled();
    expect(ptyMock.handleCreatePane).not.toHaveBeenCalled();
    outside.remove();

    // 面板内真实输入框（自定义布局卡片标注）不拦截快捷键
    const labelInput = document.createElement('input');
    labelInput.className = 'adl-layout-card__label-input';
    container.appendChild(labelInput);
    fireEvent.keyDown(labelInput, { key: 'ArrowLeft', altKey: true, shiftKey: true });
    expect(paneLayoutMock.splitPane).not.toHaveBeenCalled();
    expect(ptyMock.handleCreatePane).not.toHaveBeenCalled();
    labelInput.remove();

    // 中心终端工具栏按钮（面板内）聚焦时仍属于终端上下文
    const addBtn = screen.getByRole('button', { name: '增加终端' });
    fireEvent.keyDown(addBtn, { key: 'ArrowDown', altKey: true, shiftKey: true });
    expect(paneLayoutMock.splitPane).toHaveBeenCalledWith('tc-pane0', 'down', expect.any(String));
  });

  it('终端上下文快捷键尊重用户改绑（keybinds）', () => {
    setPaneTab(1);
    useAppStore.setState({
      appInfo: createAppInfo({ config: { keybinds: { 'terminal.split-up': 'alt+shift+u' } } }),
    });
    const { container } = renderView('c1', 'tc');
    const pane = container.querySelector('.adl-terminal-live') as HTMLElement;
    fireEvent.keyDown(pane, { key: 'ArrowUp', altKey: true, shiftKey: true });
    expect(paneLayoutMock.splitPane).not.toHaveBeenCalled();
    fireEvent.keyDown(pane, { key: 'u', altKey: true, shiftKey: true });
    expect(paneLayoutMock.splitPane).toHaveBeenCalledWith('tc-pane0', 'up', expect.any(String));
  });
});

describe('CenterTerminalView 工具栏布局（跟进 24，中心专属）', () => {
  it('操作控件靠左、右侧只留更多操作（均分模式 5 控件在左）', () => {
    const tab = makeMultiPaneTab('tc', 2);
    useAppStore.setState({
      terminalTabs: [tab],
      terminalTabsById: { tc: tab },
      terminalActiveTabId: 'tc',
    });
    const { container } = renderView('c1', 'tc');

    const toolbar = container.querySelector('.adl-tool-context--files') as HTMLElement;
    const groups = toolbar.querySelectorAll(':scope > .adl-tool-context__group');
    expect(groups).toHaveLength(2);
    const [leftGroup, rightGroup] = Array.from(groups);

    const leftNames = Array.from(leftGroup.querySelectorAll('button')).map(
      // 分段按钮无 aria-label，取文本；图标按钮取 aria-label
      (button) => button.textContent?.trim() || button.getAttribute('aria-label'),
    );
    expect(leftNames).toEqual(['均分', '自由', '恢复自动布局', '增加终端', '自定义布局']);

    const rightButtons = rightGroup.querySelectorAll('button');
    expect(rightButtons).toHaveLength(1);
    expect(rightButtons[0].getAttribute('aria-label')).toBe('更多操作');
  });
});
