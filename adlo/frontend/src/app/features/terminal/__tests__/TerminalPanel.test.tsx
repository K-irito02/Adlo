import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { TerminalPanel } from '../TerminalPanel';
import { TCopyProvider } from '@i18n/TCopyContext';
import { useAppStore } from '@stores/slicedStore';
import type { CopyDict } from '@i18n/types';
import type { TerminalTabState } from '@stores/slices/terminalSlice';
import { terminalPtyRuntime } from '../terminalPtyRuntime';

// useTerminalMenus 直调运行时单例：mock 后断言 kill/重建接线（PTY 生命周期另见其 mock）。
vi.mock('../terminalPtyRuntime', () => ({
  terminalPtyRuntime: { handleKillPane: vi.fn(), activatePane: vi.fn() },
}));

// 本文件验证右面板终端操作接线：增加终端禁用态、自定义布局卡片、更多操作菜单；
// PTY 生命周期、布局 Hook 与工作区树均与该接线无关，予以隔离。
vi.mock('@features/terminal/useTerminalPtyLifecycle', () => ({
  useTerminalPtyLifecycle: () => ({
    handleTerminalResize: vi.fn(),
    handleCreatePane: vi.fn(),
    handleClosePane: vi.fn(),
    handleCreateTab: vi.fn(),
    handleSelectTab: vi.fn(),
    handleCloseTab: vi.fn(),
    handleCloseAllTabs: vi.fn(),
  }),
}));

vi.mock('@features/terminal/useTerminalPaneLayout', () => ({
  useTerminalPaneLayout: () => ({
    layout: { mode: 'equal', colFractions: [1], rowFractions: [1], rects: {} },
    setMode: vi.fn(),
    resetAuto: vi.fn(),
    handleColDividerPointerDown: vi.fn(),
    handleRowDividerPointerDown: vi.fn(),
    handleFreeDragPointerDown: vi.fn(),
  }),
}));

vi.mock('@features/workspace-terminal', () => ({
  MultiWorkspaceTerminal: () => null,
}));

const t = {
  toolTerminal: '终端',
  panelNavigatorToggle: '折叠导航',
  terminalLabel: '终端目录',
  terminalLayoutModeLabel: '终端布局模式',
  terminalLayoutEqual: '均分',
  terminalLayoutFree: '自由',
  terminalAutoLayout: '恢复自动布局',
  terminalAddPane: '增加终端',
  terminalCustomLayout: '自定义布局',
  terminalCollapseAll: '折叠全部',
  terminalExpandAll: '展开全部',
  terminalClearAllTabs: '清空全部终端',
  terminalMoreActions: '更多操作',
  menuNewTerminal: '新建终端',
  shellTypeSelect: 'Shell 类型',
  terminalIndependent: '默认终端目录',
  terminalBindWorkspace: '绑定工作区',
  terminalKillProcess: '杀死进程',
  terminalPaneResizeDivider: '调整窗格大小',
  terminalPaneMaximize: '最大化',
  terminalPaneRestore: '还原',
  terminalPaneClose: '关闭窗口',
  terminalPaneBorders: '边界线',
  terminalActiveHighlight: '活动窗口高亮',
  terminalFontIncrease: '增大字号',
  terminalFontDecrease: '减小字号',
  terminalFontReset: '重置字号',
  terminalKillProcessHintTitle: '结束鼠标最近一次所点击的终端窗口',
  terminalKillProcessHintBody: '· 只影响这一格',
  close: '关闭',
  resizeTerminalNavigator: '调整终端导航宽度',
  terminalLayoutCardSwap: '交换位置',
  terminalLayoutCardSwapConfirm: '交换',
  terminalLayoutCardSwapRevert: '撤回',
  terminalLayoutCardSwapCancel: '取消',
  terminalLayoutCardSwapMode: '进入交换位置模式',
  terminalLayoutCardAnnotateHint: '双击方块标注（限 1 字符）',
  terminalLayoutCardSwapHint: '点击两个需要交换位置的方块',
} as unknown as CopyDict;

function makePanelTab(id: string, count: number): TerminalTabState {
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
    activePaneId: panes[0]?.id ?? '',
    sortOrder: 1,
    location: 'panel',
  };
}

function renderPanel() {
  return render(
    <TCopyProvider t={t} locale="zh-CN">
      <TerminalPanel />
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
  const tab = makePanelTab('tp', 2);
  useAppStore.setState({
    terminalTabs: [tab],
    terminalTabsById: { tp: tab },
    terminalActiveTabId: 'tp',
    recentWorkspaces: [],
    terminalWorkspaceExpanded: {},
    injectedWslProfiles: [],
    shellSelectorProfile: 'powershell',
    errorToasts: [],
    toasts: [],
  });
});

afterEach(() => {
  vi.clearAllMocks();
  delete (window as unknown as { digitalLife?: unknown }).digitalLife;
  useAppStore.setState({
    injectedWslProfiles: [],
    shellSelectorProfile: 'powershell',
    errorToasts: [],
    toasts: [],
  });
});

describe('TerminalPanel shell 选择器 WSL 选项', () => {
  it('lists injected WSL profiles and validates them on selection', async () => {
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
      injectedWslProfiles: [
        { name: 'Ubuntu 24.04', version: 2, status: 'active', inMenus: true },
        { name: 'CentOS 7', version: 2, status: 'active', inMenus: true },
      ],
    });
    renderPanel();

    fireEvent.click(screen.getByRole('button', { name: /Shell 类型/ }));
    const ubuntuItem = screen.getByRole('menuitemradio', { name: 'Ubuntu 24.04' });
    expect(ubuntuItem.getAttribute('title')).toBe('Ubuntu 24.04');
    fireEvent.click(ubuntuItem);
    await waitFor(() =>
      expect(useAppStore.getState().shellSelectorProfile).toBe('wsl:Ubuntu 24.04'),
    );
    expect(detectWsl).toHaveBeenCalledTimes(1);

    detectWsl.mockResolvedValueOnce({ ok: true, data: { supported: true, distros: [] } });
    fireEvent.click(screen.getByRole('button', { name: /Shell 类型/ }));
    fireEvent.click(screen.getByRole('menuitemradio', { name: 'CentOS 7' }));
    await waitFor(() =>
      expect(
        useAppStore.getState().injectedWslProfiles.find((e) => e.name === 'CentOS 7'),
      ).toMatchObject({
        status: 'deleted',
        inMenus: false,
      }),
    );
    await waitFor(() => expect(useAppStore.getState().errorToasts[0]?.title).toContain('CentOS 7'));
    expect(useAppStore.getState().shellSelectorProfile).toBe('wsl:Ubuntu 24.04');
  });
  it('ignores a late WSL selection probe after choosing a built-in shell', async () => {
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
    renderPanel();

    fireEvent.click(screen.getByRole('button', { name: /Shell 类型/ }));
    fireEvent.click(screen.getByRole('menuitemradio', { name: 'Ubuntu 24.04' }));
    fireEvent.click(screen.getByRole('button', { name: /Shell 类型/ }));
    fireEvent.click(screen.getByRole('menuitemradio', { name: 'PowerShell' }));
    expect(useAppStore.getState().shellSelectorProfile).toBe('powershell');

    await act(async () => {
      resolveDetect({
        ok: true,
        data: {
          supported: true,
          distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: false, duplicateCount: 1 }],
        },
      });
    });
    expect(useAppStore.getState().shellSelectorProfile).toBe('powershell');
  });
});

describe('TerminalPanel 增加终端禁用态', () => {
  it('有窗格时可用', () => {
    renderPanel();
    const button = screen.getByRole('button', { name: '增加终端' }) as HTMLButtonElement;
    expect(button.disabled).toBe(false);
  });

  it('无活动标签时禁用', () => {
    useAppStore.setState({ terminalTabs: [], terminalTabsById: {}, terminalActiveTabId: '' });
    renderPanel();
    const button = screen.getByRole('button', { name: '增加终端' }) as HTMLButtonElement;
    expect(button.disabled).toBe(true);
  });
});

describe('TerminalPanel 自定义布局卡片接线', () => {
  it('自定义布局按钮开合卡片，渲染与窗格数一致的方块，外部点击关闭', () => {
    const { container } = renderPanel();

    expect(container.querySelector('.adl-layout-card')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: '自定义布局' }));
    expect(container.querySelector('.adl-layout-card')).not.toBeNull();
    expect(
      container.querySelectorAll(
        '.adl-layout-card__square:not(.adl-layout-card__square--placeholder)',
      ),
    ).toHaveLength(2);

    fireEvent.mouseDown(document.body);
    expect(container.querySelector('.adl-layout-card')).toBeNull();
  });

  it('Esc 关闭卡片', () => {
    const { container } = renderPanel();

    fireEvent.click(screen.getByRole('button', { name: '自定义布局' }));
    expect(container.querySelector('.adl-layout-card')).not.toBeNull();

    fireEvent.keyDown(document, { key: 'Escape' });
    expect(container.querySelector('.adl-layout-card')).toBeNull();
  });

  it('卡片头部关闭按钮调用宿主 onClose 关闭卡片', () => {
    const { container } = renderPanel();

    fireEvent.click(screen.getByRole('button', { name: '自定义布局' }));
    expect(container.querySelector('.adl-layout-card')).not.toBeNull();

    fireEvent.click(screen.getByRole('button', { name: '关闭' }));
    expect(container.querySelector('.adl-layout-card')).toBeNull();
  });

  it('卡片拖拽排序接线到 store（terminalReorderPanes）', () => {
    const { container } = renderPanel();

    fireEvent.click(screen.getByRole('button', { name: '自定义布局' }));
    // 2 窗格（cols=2）：槽位中心 slot0=(20,20) slot1=(68,20)；
    // jsdom PointerEvent 构造丢弃坐标，改用带坐标的 MouseEvent 派发。
    const squares = Array.from(
      container.querySelectorAll(
        '.adl-layout-card__square:not(.adl-layout-card__square--placeholder)',
      ),
    );
    dispatchPointer(squares[0], 'pointerdown', { button: 0, clientX: 20, clientY: 20 });
    dispatchPointer(document, 'pointermove', { clientX: 68, clientY: 20 });
    dispatchPointer(document, 'pointerup');

    expect(useAppStore.getState().terminalTabsById['tp'].panes.map((pane) => pane.id)).toEqual([
      'tp-pane1',
      'tp-pane0',
    ]);
  });

  it('卡片双击标注接线到 store（terminalUpdatePane，限 1 码点）', () => {
    const { container } = renderPanel();

    fireEvent.click(screen.getByRole('button', { name: '自定义布局' }));
    fireEvent.doubleClick(container.querySelectorAll('.adl-layout-card__square')[0]);
    const input = container.querySelector('.adl-layout-card__label-input') as HTMLInputElement;
    fireEvent.change(input, { target: { value: '中文' } });
    fireEvent.keyDown(input, { key: 'Enter' });

    expect(useAppStore.getState().terminalTabsById['tp'].panes[0].label).toBe('中');
  });
});

describe('TerminalPanel 更多操作 → 边界线', () => {
  it('开关切换 store 并落到网格 has-borders/no-borders 类名', () => {
    useAppStore.setState({ terminalShowPaneBorders: true });
    const { container } = renderPanel();

    fireEvent.click(screen.getByRole('button', { name: '更多操作' }));
    const checkbox = screen.getByRole('menuitemcheckbox', { name: '边界线' });
    expect(checkbox.getAttribute('aria-checked')).toBe('true');

    fireEvent.click(checkbox);
    expect(useAppStore.getState().terminalShowPaneBorders).toBe(false);
    expect(
      container.querySelector('.adl-terminal-pane-grid')?.classList.contains('no-borders'),
    ).toBe(true);

    fireEvent.click(screen.getByRole('menuitemcheckbox', { name: '边界线' }));
    expect(useAppStore.getState().terminalShowPaneBorders).toBe(true);
    expect(
      container.querySelector('.adl-terminal-pane-grid')?.classList.contains('has-borders'),
    ).toBe(true);
  });

  it('活动窗口高亮默认关，菜单开关切换 store 并增删覆盖层高亮框', () => {
    expect(useAppStore.getState().terminalShowActiveHighlight).toBe(false);
    const { container } = renderPanel();

    fireEvent.click(screen.getByRole('button', { name: '更多操作' }));
    const checkbox = screen.getByRole('menuitemcheckbox', { name: '活动窗口高亮' });
    expect(checkbox.getAttribute('aria-checked')).toBe('false');
    expect(container.querySelector('.adl-terminal-active-frame')).toBeNull();

    fireEvent.click(checkbox);
    expect(useAppStore.getState().terminalShowActiveHighlight).toBe(true);
    expect(container.querySelector('.adl-terminal-active-frame')).not.toBeNull();

    fireEvent.click(checkbox);
    expect(useAppStore.getState().terminalShowActiveHighlight).toBe(false);
    expect(checkbox.getAttribute('aria-checked')).toBe('false');
    expect(container.querySelector('.adl-terminal-active-frame')).toBeNull();
  });

  it('增大/减小字号步进 store（上界禁用增大）', () => {
    useAppStore.setState({ terminalFontSize: 13 });
    renderPanel();

    fireEvent.click(screen.getByRole('button', { name: '更多操作' }));
    fireEvent.click(screen.getByRole('menuitem', { name: '增大字号' }));
    expect(useAppStore.getState().terminalFontSize).toBe(14);

    act(() => {
      useAppStore.setState({ terminalFontSize: 24 });
    });
    expect(screen.getByRole('menuitem', { name: '增大字号' })).toBeDisabled();
    fireEvent.click(screen.getByRole('menuitem', { name: '减小字号' }));
    expect(useAppStore.getState().terminalFontSize).toBe(23);
  });

  it('重置字号恢复默认并持久化（默认字号时禁用）', () => {
    useAppStore.setState({ terminalFontSize: 13 });
    renderPanel();

    fireEvent.click(screen.getByRole('button', { name: '更多操作' }));
    expect(screen.getByRole('menuitem', { name: '重置字号' })).toBeDisabled();

    fireEvent.click(screen.getByRole('menuitem', { name: '增大字号' }));
    fireEvent.click(screen.getByRole('menuitem', { name: '增大字号' }));
    expect(useAppStore.getState().terminalFontSize).toBe(15);
    const resetItem = screen.getByRole('menuitem', { name: '重置字号' });
    expect(resetItem).not.toBeDisabled();

    fireEvent.click(resetItem);
    expect(useAppStore.getState().terminalFontSize).toBe(13);
    expect(screen.getByRole('menuitem', { name: '重置字号' })).toBeDisabled();
  });

  it('点击终端区域（pointerdown 被终端 preventDefault）时更多操作菜单自动关闭', () => {
    const { container } = renderPanel();
    fireEvent.click(screen.getByRole('button', { name: '更多操作' }));
    expect(screen.getByRole('menuitemcheckbox', { name: '边界线' })).toBeTruthy();

    // 终端 pointerdown 调用 preventDefault 抑制兼容 mousedown；菜单跟随 pointerdown 关闭。
    fireEvent.pointerDown(container.querySelector('.adl-terminal-pane-grid') ?? document.body, {
      button: 0,
    });
    expect(screen.queryByRole('menuitemcheckbox', { name: '边界线' })).toBeNull();
  });

  it('同一菜单展开态下连续两次增大字号 = +2（步进无合并）', () => {
    useAppStore.setState({ terminalFontSize: 13 });
    renderPanel();

    fireEvent.click(screen.getByRole('button', { name: '更多操作' }));
    fireEvent.click(screen.getByRole('menuitem', { name: '增大字号' }));
    fireEvent.click(screen.getByRole('menuitem', { name: '增大字号' }));
    expect(useAppStore.getState().terminalFontSize).toBe(15);
  });

  it('杀死进程项带感叹号提示；无会话窗格点击为无操作（不崩溃）', () => {
    const { container } = renderPanel();

    fireEvent.click(screen.getByRole('button', { name: '更多操作' }));
    // 可访问名含感叹号附加文本，用正则匹配标签部分
    const killItem = screen.getByRole('menuitem', { name: /杀死进程/ });
    expect(killItem.querySelector('.adl-menu-item__hint')?.textContent).toBe('!');
    // idle 无会话：菜单项本身即禁用（真实语义），点击为无操作
    expect(killItem).toBeDisabled();

    fireEvent.click(killItem);
    // handleKillActivePane 早退分支：不杀、不改 store、不抛错
    expect(useAppStore.getState().terminalTabsById['tp'].panes).toHaveLength(2);
    expect(container.querySelector('.adl-terminal-pane-grid')).not.toBeNull();
  });

  it('有会话窗格：杀死进程调运行时 kill+重建并关闭菜单', () => {
    const livePane = {
      id: 'tp-pane0',
      profile: 'powershell' as const,
      status: 'running' as const,
      sessionId: 's-1',
      colorIndex: 0,
    };
    const idlePane = {
      id: 'tp-pane1',
      profile: 'powershell' as const,
      status: 'idle' as const,
      colorIndex: 1,
    };
    const tab: TerminalTabState = {
      id: 'tp',
      workspaceId: '',
      title: 'PowerShell',
      profile: 'powershell',
      panes: [livePane, idlePane],
      activePaneId: livePane.id,
      sortOrder: 1,
      location: 'panel',
    };
    useAppStore.setState({
      terminalTabs: [tab],
      terminalTabsById: { tp: tab },
      terminalActiveTabId: 'tp',
      recentWorkspaces: [],
      terminalWorkspaceExpanded: {},
    });
    renderPanel();

    fireEvent.click(screen.getByRole('button', { name: '更多操作' }));
    const killItem = screen.getByRole('menuitem', { name: /杀死进程/ });
    expect(killItem).not.toBeDisabled();
    fireEvent.click(killItem);

    // 只杀活动窗格：其它标签/窗格不受影响由 killTarget 派生保证，此处锁定调用参数
    expect(vi.mocked(terminalPtyRuntime.handleKillPane)).toHaveBeenCalledWith({
      tabId: 'tp',
      paneId: 'tp-pane0',
      sessionId: 's-1',
    });
    expect(vi.mocked(terminalPtyRuntime.activatePane)).toHaveBeenCalledWith('tp', 'tp-pane0');
    // 破坏性动作无 keepOpen：执行后菜单关闭
    expect(screen.queryByRole('menu')).toBeNull();
  });
});
