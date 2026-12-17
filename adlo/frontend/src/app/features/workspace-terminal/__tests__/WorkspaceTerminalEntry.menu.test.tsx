import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { WorkspaceTerminalEntry } from '../WorkspaceTerminalEntry';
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
});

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
          onTogglePin={vi.fn()}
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
          onTogglePin={vi.fn()}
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
          onTogglePin={vi.fn()}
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
});
