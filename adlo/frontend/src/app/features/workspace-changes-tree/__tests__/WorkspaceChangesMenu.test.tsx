import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen } from '@testing-library/react';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { WorkspaceChangesMenu } from '../WorkspaceChangesMenu';

function renderMenu(position: { top: number; left: number }) {
  return render(
    <TCopyProvider t={zhCN} locale="zh-CN">
      <WorkspaceChangesMenu
        menuOpen
        menuPosition={position}
        menuId="ws-menu-test"
        currentBranch="main"
        onRequestBranchOpen={vi.fn()}
        t={zhCN}
        onHideFromRightPanels={vi.fn()}
        onRevealInFileManager={vi.fn()}
        onCopyFullPath={vi.fn()}
        onCopyRelativePath={vi.fn()}
        onClose={vi.fn()}
        onStageAll={vi.fn()}
        onUnstageAll={vi.fn()}
        onRequestCommit={vi.fn()}
        onPush={vi.fn()}
        onPull={vi.fn()}
        onRequestDiscardAll={vi.fn()}
        hasChanges
        hasStaged
        busy={false}
      />
    </TCopyProvider>,
  );
}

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

describe('WorkspaceChangesMenu viewport clamp', () => {
  it('moves the menu upward when it would overflow the bottom and right edges', () => {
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

    renderMenu({ top: 720, left: 1100 });

    const menu = screen.getByRole('menu');
    // 底部：800 - 520 - 8 = 272；右侧：1200 - 240 - 8 = 952
    expect(menu.style.top).toBe('272px');
    expect(menu.style.left).toBe('952px');
  });
});
