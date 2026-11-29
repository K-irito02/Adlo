import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { FileCreationDialog } from '../FileCreationDialog';

vi.mock('@i18n/useTCopy', () => ({
  useTCopy: () => ({
    t: {
      fileNewFile: '新建文件',
      fileNewFolder: '新建文件夹',
      fileNewNamePlaceholder: '请输入名称',
      cancel: '取消',
      confirm: '确认',
      processing: '处理中',
      close: '关闭',
    },
    locale: 'zh-CN',
  }),
}));

const baseProps = {
  open: true,
  value: '',
  inputRef: { current: null },
  onChange: vi.fn(),
  onSubmit: vi.fn().mockResolvedValue(undefined),
  onCancel: vi.fn(),
};

describe('FileCreationDialog 按钮样式', () => {
  it.each([
    ['file', '新建文件'],
    ['folder', '新建文件夹'],
  ] as const)('%s 弹窗的确认按钮与取消按钮同款', (target, title) => {
    const { container } = render(<FileCreationDialog {...baseProps} target={target} />);
    expect(screen.getByRole('dialog', { name: title })).not.toBeNull();

    const confirm = screen.getByRole('button', { name: '确认' });
    const cancel = screen.getByRole('button', { name: '取消' });

    // 用户诉求：确认按钮样式与同框取消按钮一致（回归前确认按钮为 adl-btn--primary-soft）。
    expect(confirm.className).toBe(cancel.className);
    expect(container.querySelector('.adl-btn--primary-soft')).toBeNull();
  });
});
