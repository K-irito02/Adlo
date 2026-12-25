import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen } from '@testing-library/react';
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

// 模拟受控 TooltipSimple：open=false 时与真实 TooltipContent 一样不渲染内容。
vi.mock('@components/Tooltip', () => ({
  TooltipSimple: ({
    content,
    children,
    open = true,
  }: {
    content: React.ReactNode;
    children: React.ReactNode;
    open?: boolean;
  }) => (
    <div data-testid="tip-wrap">
      {open && content ? <span data-testid="tip-content">{content}</span> : null}
      {children}
    </div>
  ),
}));

function dispatchPointer(
  target: Element,
  type: 'pointermove' | 'pointerleave' | 'pointerdown',
  init: MouseEventInit = {},
): void {
  act(() => {
    target.dispatchEvent(
      new MouseEvent(type, { bubbles: true, cancelable: true, composed: true, ...init }),
    );
  });
}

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

function renderButton(disabled = false) {
  const onAdd = vi.fn();
  const { container } = render(<TerminalAddPaneButton onAdd={onAdd} disabled={disabled} />);
  const button = container.querySelector<HTMLButtonElement>('.adl-terminal-add-pane__btn');
  if (!button) {
    throw new Error('add button not found');
  }
  stubButtonRect(button);
  return { container, onAdd, button };
}

describe('TerminalAddPaneButton (方案 B · 四象限直点)', () => {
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

  it('renders a single button with the four wedges + icon and honors disabled', () => {
    const { container, onAdd, button } = renderButton(true);
    expect(button.disabled).toBe(true);
    expect(container.querySelectorAll('.adl-terminal-add-pane__wedge')).toHaveLength(4);
    expect(container.querySelectorAll('.adl-terminal-add-pane__btn')).toHaveLength(1);
    fireEvent.click(button, { detail: 1, clientX: 15, clientY: 3 });
    expect(onAdd).not.toHaveBeenCalled();
    expect(container.querySelector('.adl-terminal-add-pane__menu')).toBeNull();
  });

  it('空闲/落点外部不显示 tooltip；悬停象限显示方向 + 快捷键并高亮方向词与箭头', () => {
    const { container, button } = renderButton();
    const wrapper = container.querySelector<HTMLElement>('.adl-terminal-add-pane')!;
    // 未悬停任何象限：无 tooltip（idle 只保留 aria-label）
    expect(screen.queryByTestId('tip-content')).toBeNull();
    expect(button.getAttribute('aria-label')).toBe('Add terminal');

    dispatchPointer(button, 'pointermove', { clientX: 15, clientY: 3 });
    expect(wrapper.getAttribute('data-hover-dir')).toBe('up');
    let tip = screen.getByTestId('tip-content');
    expect(tip.textContent).toBe('New terminal above · Alt+Shift+↑');
    // 可访问名称保持恒定（方向信息由 tooltip / 菜单项承担），与 aria-expanded 并存不冲突
    expect(button.getAttribute('aria-label')).toBe('Add terminal');
    expect(tip.querySelector('.adl-terminal-add-pane__tip-token')?.textContent).toBe('above');
    expect(tip.querySelector('.adl-terminal-add-pane__tip-arrow')?.textContent).toBe('↑');

    dispatchPointer(button, 'pointermove', { clientX: 27, clientY: 15 });
    expect(wrapper.getAttribute('data-hover-dir')).toBe('right');
    tip = screen.getByTestId('tip-content');
    expect(tip.textContent).toBe('New terminal right · Alt+Shift+→');
    expect(tip.querySelector('.adl-terminal-add-pane__tip-token')?.textContent).toBe('right');
    expect(tip.querySelector('.adl-terminal-add-pane__tip-arrow')?.textContent).toBe('→');

    dispatchPointer(button, 'pointermove', { clientX: 15, clientY: 27 });
    expect(wrapper.getAttribute('data-hover-dir')).toBe('down');
    tip = screen.getByTestId('tip-content');
    expect(tip.textContent).toBe('New terminal below · Alt+Shift+↓');
    expect(tip.querySelector('.adl-terminal-add-pane__tip-token')?.textContent).toBe('below');

    dispatchPointer(button, 'pointermove', { clientX: 3, clientY: 15 });
    expect(wrapper.getAttribute('data-hover-dir')).toBe('left');
    tip = screen.getByTestId('tip-content');
    expect(tip.textContent).toBe('New terminal left · Alt+Shift+←');
    expect(tip.querySelector('.adl-terminal-add-pane__tip-token')?.textContent).toBe('left');

    act(() => {
      fireEvent.pointerLeave(button);
    });
    expect(wrapper.getAttribute('data-hover-dir')).toBeNull();
    expect(screen.queryByTestId('tip-content')).toBeNull();
  });

  it('中文标签高亮方向字（上/下/左/右）', () => {
    const originalLabel = COPY.terminalSplitUp;
    const originalToken = COPY.terminalSplitDirUp;
    COPY.terminalSplitUp = '向上新建终端';
    COPY.terminalSplitDirUp = '上';
    try {
      const { button } = renderButton();
      dispatchPointer(button, 'pointermove', { clientX: 15, clientY: 3 });
      const tip = screen.getByTestId('tip-content');
      expect(tip.textContent).toBe('向上新建终端 · Alt+Shift+↑');
      expect(tip.querySelector('.adl-terminal-add-pane__tip-token')?.textContent).toBe('上');
      expect(tip.querySelector('.adl-terminal-add-pane__tip-arrow')?.textContent).toBe('↑');
    } finally {
      COPY.terminalSplitUp = originalLabel;
      COPY.terminalSplitDirUp = originalToken;
    }
  });

  it('pointer click adds in the quadrant under the cursor (one click, no popup)', () => {
    const { container, onAdd, button } = renderButton();
    const wrapper = container.querySelector<HTMLElement>('.adl-terminal-add-pane')!;
    fireEvent.click(button, { detail: 1, clientX: 15, clientY: 3 });
    fireEvent.click(button, { detail: 1, clientX: 27, clientY: 15 });
    fireEvent.click(button, { detail: 1, clientX: 15, clientY: 27 });
    fireEvent.click(button, { detail: 1, clientX: 3, clientY: 15 });
    expect(onAdd.mock.calls.map((call) => call[0])).toEqual(['up', 'right', 'down', 'left']);
    expect(container.querySelector('.adl-terminal-add-pane__menu')).toBeNull();
    expect(wrapper.getAttribute('data-hover-dir')).toBeNull();
  });

  it('focused keyboard arrow keys split directly; modifier combinations are left to the panel shortcut handler', () => {
    const { onAdd, button } = renderButton();
    fireEvent.keyDown(button, { key: 'ArrowUp' });
    fireEvent.keyDown(button, { key: 'ArrowDown' });
    fireEvent.keyDown(button, { key: 'ArrowLeft' });
    fireEvent.keyDown(button, { key: 'ArrowRight' });
    expect(onAdd.mock.calls.map((call) => call[0])).toEqual(['up', 'down', 'left', 'right']);

    onAdd.mockClear();
    fireEvent.keyDown(button, { key: 'ArrowUp', altKey: true, shiftKey: true });
    expect(onAdd).not.toHaveBeenCalled();
  });

  it('Enter (keyboard click) opens a four-way menu; arrows move focus, Enter picks and refocuses the button', () => {
    const { container, onAdd, button } = renderButton();
    fireEvent.click(button, { detail: 0 });
    const menu = container.querySelector<HTMLElement>('.adl-terminal-add-pane__menu')!;
    expect(menu).not.toBeNull();
    expect(button.getAttribute('aria-expanded')).toBe('true');
    const items = Array.from(
      menu.querySelectorAll<HTMLButtonElement>('.adl-terminal-add-pane__menu-item'),
    );
    expect(items.map((item) => item.dataset.direction)).toEqual(['up', 'down', 'left', 'right']);
    expect(items[0].getAttribute('aria-label')).toBe('New terminal above (Alt+Shift+↑)');
    expect(items[0].textContent).toContain('↑');
    expect(items[0].textContent).toContain('Alt+Shift+↑');
    expect(document.activeElement).toBe(items[0]);

    fireEvent.keyDown(items[0], { key: 'ArrowDown' });
    expect(document.activeElement).toBe(items[1]);
    fireEvent.keyDown(items[1], { key: 'ArrowUp' });
    expect(document.activeElement).toBe(items[0]);

    fireEvent.click(items[2], { detail: 0 });
    expect(onAdd).toHaveBeenCalledWith('left');
    expect(container.querySelector('.adl-terminal-add-pane__menu')).toBeNull();
    expect(document.activeElement).toBe(button);
  });

  it('Escape closes the menu and refocuses the button', () => {
    const { container, button } = renderButton();
    fireEvent.click(button, { detail: 0 });
    const first = container.querySelector<HTMLButtonElement>('.adl-terminal-add-pane__menu-item')!;
    fireEvent.keyDown(first, { key: 'Escape' });
    expect(container.querySelector('.adl-terminal-add-pane__menu')).toBeNull();
    expect(document.activeElement).toBe(button);
  });

  it('reflects user keybind overrides and cleared bindings in tooltip/menu shortcuts', () => {
    useAppStore.setState({
      appInfo: createAppInfo({
        config: {
          keybinds: {
            'terminal.split-up': 'alt+shift+u',
            'terminal.split-down': 'none',
          },
        },
      }),
    });
    const { container, button } = renderButton();
    dispatchPointer(button, 'pointermove', { clientX: 15, clientY: 3 });
    expect(screen.getByTestId('tip-content').textContent).toBe('New terminal above · Alt+Shift+U');
    fireEvent.click(button, { detail: 0 });
    const items = Array.from(
      container.querySelectorAll<HTMLButtonElement>('.adl-terminal-add-pane__menu-item'),
    );
    expect(items[0].textContent).toContain('Alt+Shift+U');
    // 不下发 'none' 的 keycap，也不显示系统默认键
    expect(items[1].textContent).not.toContain('Alt+Shift+Down');
    expect(items[1].querySelector('.adl-terminal-add-pane__kbd')).toBeNull();
  });
});
