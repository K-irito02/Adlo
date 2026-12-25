// src/app/components/terminal/__tests__/TerminalPaneView.test.tsx
import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render } from '@testing-library/react';
import type { TerminalPane } from '@stores/slices/terminalSliceTypes';
import { TerminalPaneView } from '../TerminalPaneView';

vi.mock('@i18n/useTCopy', () => ({
  useTCopy: () => ({
    t: { terminalShellNotFound: 'SHELL_NOT_FOUND' },
    locale: 'zh-CN',
    formatT: vi.fn(),
  }),
}));

// 模拟真实 TerminalView：内部 pointerdown 会 stopPropagation；父级用捕获阶段 onPointerDownCapture 激活。
vi.mock('../TerminalView', () => ({
  TerminalView: () => (
    <div
      data-testid="terminal-view"
      onPointerDown={(event) => {
        event.stopPropagation();
      }}
    />
  ),
}));

const PANE: TerminalPane = {
  id: 'pane-1',
  profile: 'bash',
  status: 'idle',
  colorIndex: 0,
};

function renderPane() {
  const onActivate = vi.fn();
  const onClose = vi.fn();
  const onToggleMaximize = vi.fn();
  const { container } = render(
    <TerminalPaneView
      pane={PANE}
      isActive={false}
      isMaximized={false}
      hostVisible
      onActivate={onActivate}
      onClose={onClose}
      onToggleMaximize={onToggleMaximize}
      onResize={vi.fn()}
      titles={{ maximize: 'MAX', restore: 'RESTORE', close: 'CLOSE' }}
    />,
  );
  return { container, onActivate, onClose, onToggleMaximize };
}

describe('TerminalPaneView 激活（用户 2026-12-25 反馈：四向新建应跟随点击聚焦的窗格）', () => {
  it('点击 TerminalView 内部（内部 stopPropagation）仍触发 onActivate', () => {
    const { container, onActivate } = renderPane();
    fireEvent.pointerDown(container.querySelector('[data-testid="terminal-view"]')!);
    expect(onActivate).toHaveBeenCalledTimes(1);
  });

  it('点击窗格动作按钮区域（最大化/关闭）不触发 onActivate', () => {
    const { container, onActivate, onClose, onToggleMaximize } = renderPane();
    const buttons = container.querySelectorAll<HTMLButtonElement>(
      '.adl-terminal-region-actions__btn',
    );
    fireEvent.pointerDown(buttons[0]);
    fireEvent.pointerDown(buttons[1]);
    fireEvent.click(buttons[0]);
    fireEvent.click(buttons[1]);
    expect(onActivate).not.toHaveBeenCalled();
    expect(onToggleMaximize).toHaveBeenCalledTimes(1);
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
