import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { WorkspaceTerminalEntry } from '../WorkspaceTerminalEntry';
import { useAppStore } from '@stores/slicedStore';
import type { RecentWorkspaceEntry } from '@shared/ipc';

const workspace: RecentWorkspaceEntry = {
  id: 'ws-1',
  path: '/fake/ws-1',
  rootPath: '/fake/ws-1',
  name: 'ws-1',
  lastOpenedAt: 0,
  isPinned: false,
  pinnedOrder: 0,
  unpinnedOrder: 0,
  removedFromSidebar: false,
  available: true,
};

const originalRect = HTMLElement.prototype.getBoundingClientRect;
const originalInnerHeight = Object.getOwnPropertyDescriptor(window, 'innerHeight');
const originalInnerWidth = Object.getOwnPropertyDescriptor(window, 'innerWidth');

afterEach(() => {
  cleanup();
  HTMLElement.prototype.getBoundingClientRect = originalRect;
  if (originalInnerHeight) {
    Object.defineProperty(window, 'innerHeight', originalInnerHeight);
  }
  if (originalInnerWidth) {
    Object.defineProperty(window, 'innerWidth', originalInnerWidth);
  }
  delete (window as unknown as { digitalLife?: unknown }).digitalLife;
  useAppStore.setState({
    injectedWslProfiles: [],
    workspaceDefaultProfiles: {},
    defaultTerminalProfile: 'powershell',
    errorToasts: [],
    toasts: [],
    appInfo: undefined,
  });
});

function renderEntry() {
  return render(
    <TCopyProvider t={zhCN} locale="zh-CN">
      <WorkspaceTerminalEntry
        workspace={workspace}
        isExpanded={false}
        tabs={[]}
        activeTabId={undefined}
        editingTabId={null}
        editValue=""
        editInputRef={{ current: null }}
        tabCount={0}
        onToggleExpand={vi.fn()}
        onCreateTab={vi.fn()}
        onSelectTab={vi.fn()}
        onCloseTab={vi.fn()}
        onHideFromRightPanels={vi.fn()}
        onCloseAllTabs={vi.fn()}
        onDoubleClick={vi.fn()}
        onEditChange={vi.fn()}
        onEditSubmit={vi.fn()}
        onEditKeyDown={vi.fn()}
        t={zhCN}
      />
    </TCopyProvider>,
  );
}

describe('WorkspaceTerminalEntry menu viewport clamp', () => {
  it('moves the workspace menu inside the viewport when opened near the bottom/right edge', () => {
    Object.defineProperty(window, 'innerHeight', { configurable: true, value: 800 });
    Object.defineProperty(window, 'innerWidth', { configurable: true, value: 1200 });
    HTMLElement.prototype.getBoundingClientRect = function patchedRect() {
      if (this.classList.contains('adl-multitree-entry__menu')) {
        return {
          x: 0,
          y: 0,
          top: 0,
          left: 0,
          width: 240,
          height: 520,
          right: 240,
          bottom: 520,
          toJSON: () => ({}),
        } as DOMRect;
      }
      return originalRect.call(this);
    };

    render(
      <TCopyProvider t={zhCN} locale="zh-CN">
        <WorkspaceTerminalEntry
          workspace={workspace}
          isExpanded={false}
          tabs={[]}
          activeTabId={undefined}
          editingTabId={null}
          editValue=""
          editInputRef={{ current: null }}
          tabCount={0}
          onToggleExpand={vi.fn()}
          onCreateTab={vi.fn()}
          onSelectTab={vi.fn()}
          onCloseTab={vi.fn()}
          onHideFromRightPanels={vi.fn()}
          onCloseAllTabs={vi.fn()}
          onDoubleClick={vi.fn()}
          onEditChange={vi.fn()}
          onEditSubmit={vi.fn()}
          onEditKeyDown={vi.fn()}
          t={zhCN}
        />
      </TCopyProvider>,
    );

    const namezone = screen.getByRole('button', { name: 'ws-1' });
    fireEvent.contextMenu(namezone, { clientX: 1100, clientY: 720 });

    const menu = screen.getByRole('menu');
    expect(menu.style.top).toBe('272px');
    expect(menu.style.left).toBe('952px');
  });

  it('moves the default-profile submenu inside the viewport when opened near the bottom/right edge', () => {
    Object.defineProperty(window, 'innerHeight', { configurable: true, value: 800 });
    Object.defineProperty(window, 'innerWidth', { configurable: true, value: 1200 });
    HTMLElement.prototype.getBoundingClientRect = function patchedRect() {
      if (this.classList.contains('adl-multitree-entry__menu')) {
        return {
          x: 0,
          y: 0,
          top: 0,
          left: 0,
          width: 240,
          height: 520,
          right: 240,
          bottom: 520,
          toJSON: () => ({}),
        } as DOMRect;
      }
      if (this.classList.contains('adl-multitree-entry__menu-item--with-sub')) {
        return {
          x: 1180,
          y: 760,
          top: 760,
          left: 1180,
          width: 12,
          height: 24,
          right: 1180,
          bottom: 784,
          toJSON: () => ({}),
        } as DOMRect;
      }
      return originalRect.call(this);
    };

    render(
      <TCopyProvider t={zhCN} locale="zh-CN">
        <WorkspaceTerminalEntry
          workspace={workspace}
          isExpanded={false}
          tabs={[]}
          activeTabId={undefined}
          editingTabId={null}
          editValue=""
          editInputRef={{ current: null }}
          tabCount={0}
          onToggleExpand={vi.fn()}
          onCreateTab={vi.fn()}
          onSelectTab={vi.fn()}
          onCloseTab={vi.fn()}
          onHideFromRightPanels={vi.fn()}
          onCloseAllTabs={vi.fn()}
          onDoubleClick={vi.fn()}
          onEditChange={vi.fn()}
          onEditSubmit={vi.fn()}
          onEditKeyDown={vi.fn()}
          t={zhCN}
        />
      </TCopyProvider>,
    );

    const namezone = screen.getByRole('button', { name: 'ws-1' });
    fireEvent.contextMenu(namezone, { clientX: 1100, clientY: 720 });

    const trigger = document.querySelector<HTMLElement>(
      '.adl-multitree-entry__menu-item--with-sub',
    );
    expect(trigger).not.toBeNull();
    fireEvent.mouseEnter(trigger!);

    const subMenu = document.querySelector<HTMLElement>('.adl-multitree-entry__menu--sub');
    expect(subMenu).not.toBeNull();
    expect(subMenu?.style.top).toBe('272px');
    expect(subMenu?.style.left).toBe('952px');
  });

  it('dismisses on outside mousedown, Escape and scroll while keeping header and menu clicks', () => {
    render(
      <TCopyProvider t={zhCN} locale="zh-CN">
        <WorkspaceTerminalEntry
          workspace={workspace}
          isExpanded={false}
          tabs={[]}
          activeTabId={undefined}
          editingTabId={null}
          editValue=""
          editInputRef={{ current: null }}
          tabCount={0}
          onToggleExpand={vi.fn()}
          onCreateTab={vi.fn()}
          onSelectTab={vi.fn()}
          onCloseTab={vi.fn()}
          onHideFromRightPanels={vi.fn()}
          onCloseAllTabs={vi.fn()}
          onDoubleClick={vi.fn()}
          onEditChange={vi.fn()}
          onEditSubmit={vi.fn()}
          onEditKeyDown={vi.fn()}
          t={zhCN}
        />
      </TCopyProvider>,
    );

    const namezone = screen.getByRole('button', { name: 'ws-1' });
    const header = namezone.closest('.adl-multitree-entry__header') as HTMLElement;
    const openMenu = () => fireEvent.contextMenu(namezone, { clientX: 40, clientY: 40 });

    openMenu();
    const menu = screen.getByRole('menu');
    fireEvent.mouseDown(header);
    fireEvent.mouseDown(menu);
    expect(screen.getByRole('menu')).toBeInTheDocument();

    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole('menu')).toBeNull();

    openMenu();
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(screen.queryByRole('menu')).toBeNull();

    openMenu();
    fireEvent.scroll(document.body);
    expect(screen.queryByRole('menu')).toBeNull();
  });

  it('closes the workspace menu on pointerdown over terminal content that prevents compatibility mousedown', () => {
    render(
      <TCopyProvider t={zhCN} locale="zh-CN">
        <WorkspaceTerminalEntry
          workspace={workspace}
          isExpanded={false}
          tabs={[]}
          activeTabId={undefined}
          editingTabId={null}
          editValue=""
          editInputRef={{ current: null }}
          tabCount={0}
          onToggleExpand={vi.fn()}
          onCreateTab={vi.fn()}
          onSelectTab={vi.fn()}
          onCloseTab={vi.fn()}
          onHideFromRightPanels={vi.fn()}
          onCloseAllTabs={vi.fn()}
          onDoubleClick={vi.fn()}
          onEditChange={vi.fn()}
          onEditSubmit={vi.fn()}
          onEditKeyDown={vi.fn()}
          t={zhCN}
        />
      </TCopyProvider>,
    );

    // 模拟 TerminalView 主内容区：左键 pointerdown 取消默认（抑制兼容 mousedown）并停止冒泡。
    const terminalContent = document.createElement('div');
    terminalContent.addEventListener('pointerdown', (event) => {
      event.preventDefault();
      event.stopPropagation();
    });
    document.body.appendChild(terminalContent);

    const namezone = screen.getByRole('button', { name: 'ws-1' });
    fireEvent.contextMenu(namezone, { clientX: 40, clientY: 40 });
    expect(screen.getByRole('menu')).toBeInTheDocument();
    fireEvent.pointerDown(terminalContent, { button: 0 });
    expect(screen.queryByRole('menu')).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: '更多操作' }));
    expect(screen.getByRole('menu')).toBeInTheDocument();
    fireEvent.pointerDown(terminalContent, { button: 0 });
    expect(screen.queryByRole('menu')).toBeNull();

    terminalContent.remove();
  });

  it('lists injected WSL profiles in the default-terminal submenu and guards missing ones', async () => {
    let detectImpl: () => Promise<unknown> = async () => ({
      ok: true,
      data: {
        supported: true,
        distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: true, duplicateCount: 1 }],
      },
    });
    const detectWsl = vi.fn(() => detectImpl());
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
    renderEntry();

    const openSubmenu = () => {
      fireEvent.contextMenu(screen.getByRole('button', { name: 'ws-1' }), {
        clientX: 40,
        clientY: 40,
      });
      const trigger = document.querySelector<HTMLElement>(
        '.adl-multitree-entry__menu-item--with-sub',
      );
      expect(trigger).not.toBeNull();
      fireEvent.mouseEnter(trigger!);
    };

    openSubmenu();
    const ubuntuOption = screen.getByRole('menuitemradio', { name: 'Ubuntu 24.04' });
    expect(ubuntuOption.getAttribute('title')).toBe('Ubuntu 24.04');
    fireEvent.click(ubuntuOption);
    await waitFor(() =>
      expect(useAppStore.getState().workspaceDefaultProfiles['ws-1']).toBe('wsl:Ubuntu 24.04'),
    );
    expect(detectWsl).toHaveBeenCalledTimes(1);

    // 点击失效项：右下角提示卡、三处入口同步移出（inMenus=false），默认 profile 不被改写。
    detectImpl = async () => ({ ok: true, data: { supported: true, distros: [] } });
    openSubmenu();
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
    expect(useAppStore.getState().workspaceDefaultProfiles['ws-1']).toBe('wsl:Ubuntu 24.04');
  });

  it('ignores a late WSL default-profile probe after choosing a built-in terminal', async () => {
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
    renderEntry();

    fireEvent.contextMenu(screen.getByRole('button', { name: 'ws-1' }), {
      clientX: 40,
      clientY: 40,
    });
    const trigger = document.querySelector<HTMLElement>(
      '.adl-multitree-entry__menu-item--with-sub',
    );
    expect(trigger).not.toBeNull();
    fireEvent.mouseEnter(trigger!);
    fireEvent.click(screen.getByRole('menuitemradio', { name: 'Ubuntu 24.04' }));
    fireEvent.click(screen.getByRole('menuitemradio', { name: 'Bash' }));
    expect(useAppStore.getState().workspaceDefaultProfiles['ws-1']).toBe('bash');

    await act(async () => {
      resolveDetect({
        ok: true,
        data: {
          supported: true,
          distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: false, duplicateCount: 1 }],
        },
      });
    });
    expect(useAppStore.getState().workspaceDefaultProfiles['ws-1']).toBe('bash');
  });
});
