// src/app/components/terminal/__tests__/TerminalPaneActions.test.tsx
import { describe, expect, it, vi } from 'vitest';
import type { ComponentProps } from 'react';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { TerminalPaneActions } from '../TerminalPaneActions';

const titles = {
  close: '关闭窗口',
  maximize: '最大化',
  restore: '还原',
};

function renderActions(overrides: Partial<ComponentProps<typeof TerminalPaneActions>> = {}) {
  const onClose = vi.fn();
  const onToggleMaximize = vi.fn();
  const { container } = render(
    <TerminalPaneActions
      onClose={onClose}
      isMaximized={false}
      onToggleMaximize={onToggleMaximize}
      titles={titles}
      {...overrides}
    />,
  );
  return { container, onClose, onToggleMaximize };
}

describe('TerminalPaneActions', () => {
  it('只渲染最大化 / 关闭两颗按钮，aria-label 与 title 均取 titles', () => {
    renderActions();
    const buttons = screen.getAllByRole('button');
    expect(buttons).toHaveLength(2);

    const [maximizeBtn, closeBtn] = buttons;
    expect(maximizeBtn.getAttribute('aria-label')).toBe('最大化');
    expect(maximizeBtn.getAttribute('title')).toBe('最大化');
    expect(closeBtn.getAttribute('aria-label')).toBe('关闭窗口');
    expect(closeBtn.getAttribute('title')).toBe('关闭窗口');
    // 回归（用户 2026-12-12）：「清空内容」按钮已移除，不再出现在窗格动作区。
    expect(screen.queryByRole('button', { name: '清空内容' })).toBeNull();
  });

  it('点击两颗按钮分别触发 onToggleMaximize / onClose', async () => {
    const { onToggleMaximize, onClose } = renderActions();
    const [maximizeBtn, closeBtn] = screen.getAllByRole('button');

    await userEvent.click(maximizeBtn);
    await userEvent.click(closeBtn);

    expect(onToggleMaximize).toHaveBeenCalledTimes(1);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('isMaximized 时最大化按钮文案切换为「还原」', () => {
    renderActions({ isMaximized: true });
    const maximizeBtn = screen.getByRole('button', { name: '还原' });
    expect(maximizeBtn.getAttribute('title')).toBe('还原');
    expect(screen.queryByRole('button', { name: '最大化' })).toBeNull();
  });

  it('「关闭窗口」按钮带 --danger 类', () => {
    const { container } = renderActions();
    expect(container.querySelector('.adl-terminal-region-actions__btn--danger')).not.toBeNull();
  });

  it('默认由 CSS 隐藏（容器存在；显露规则由 CSS 守卫锁）', () => {
    const { container } = renderActions();
    expect(container.querySelector('.adl-terminal-region-actions')).not.toBeNull();
  });
});
