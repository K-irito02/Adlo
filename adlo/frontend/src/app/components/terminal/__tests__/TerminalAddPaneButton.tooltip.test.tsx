import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, waitFor } from '@testing-library/react';
import { createAppInfo } from '../../../../test-fixtures/appInfo';
import { useAppStore } from '@stores/slicedStore';
import { TerminalAddPaneButton } from '../TerminalAddPaneButton';

const COPY = vi.hoisted(() => ({
  terminalAddPane: 'Add terminal',
  terminalSplitUp: 'New terminal above',
  terminalSplitDown: 'New terminal below',
  terminalSplitLeft: 'New terminal left',
  terminalSplitRight: 'New terminal right',
  terminalSplitDirUp: 'above',
  terminalSplitDirDown: 'below',
  terminalSplitDirLeft: 'left',
  terminalSplitDirRight: 'right',
  terminalSplitMenuLabel: 'Choose a split direction',
}));

vi.mock('@i18n/useTCopy', () => ({
  useTCopy: () => ({ t: COPY, locale: 'en-US', formatT: vi.fn() }),
}));

function stubButtonRect(button: HTMLElement, left = 0, top = 0, width = 30, height = 30): void {
  button.getBoundingClientRect = () =>
    ({
      left,
      top,
      right: left + width,
      bottom: top + height,
      width,
      height,
      x: left,
      y: top,
      toJSON: () => ({}),
    }) as DOMRect;
}

describe('TerminalAddPaneButton 真实 Tooltip：Escape 关闭且不吞全局按键', () => {
  let originalPlatform: string;

  beforeEach(() => {
    originalPlatform = navigator.platform;
    Object.defineProperty(navigator, 'platform', { value: 'Win32', configurable: true });
    useAppStore.setState({ appInfo: createAppInfo() });
  });

  afterEach(() => {
    Object.defineProperty(navigator, 'platform', { value: originalPlatform, configurable: true });
    useAppStore.setState({ appInfo: undefined });
  });

  it('悬停象限打开 tooltip 后按 Escape：tooltip 关闭，window 监听仍收到未阻止的 Escape', async () => {
    const { container } = render(<TerminalAddPaneButton onAdd={vi.fn()} />);
    const button = container.querySelector<HTMLButtonElement>('.adl-terminal-add-pane__btn')!;
    stubButtonRect(button);
    act(() => {
      button.dispatchEvent(
        new MouseEvent('pointermove', {
          bubbles: true,
          cancelable: true,
          composed: true,
          clientX: 15,
          clientY: 3,
        }),
      );
    });
    await waitFor(() => {
      const tip = document.querySelector('.tooltip[role="tooltip"]');
      expect(tip?.getAttribute('data-state')).toBe('open');
    });

    const onWindowKeyDown = vi.fn();
    window.addEventListener('keydown', onWindowKeyDown);
    try {
      // 从按钮冒泡：若 Tooltip 仍启用 document Escape 监听，会 stopPropagation 使 window 监听收不到事件
      act(() => {
        fireEvent.keyDown(button, { key: 'Escape' });
      });
      expect(onWindowKeyDown).toHaveBeenCalledTimes(1);
      expect((onWindowKeyDown.mock.calls[0][0] as KeyboardEvent).defaultPrevented).toBe(false);
      await waitFor(
        () => {
          const tip = document.querySelector('.tooltip[role="tooltip"]');
          expect(tip === null || tip.getAttribute('data-state') === 'closed').toBe(true);
        },
        { timeout: 1000 },
      );
    } finally {
      window.removeEventListener('keydown', onWindowKeyDown);
    }
  });
});
