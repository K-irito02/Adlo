import { describe, expect, it, beforeEach, afterEach, vi } from 'vitest';
import { act, fireEvent, render, screen } from '@testing-library/react';
import { useAppStore } from '@stores/slicedStore';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { useReadOnlyEditGuard } from './useReadOnlyEditGuard';

function GuardHarness({ active }: { active: boolean }) {
  const guard = useReadOnlyEditGuard(active);
  return (
    <div {...guard} data-testid="guard">
      <p data-testid="surface-text">preview body</p>
      <a href="#x" data-testid="surface-link">
        link
      </a>
      <button type="button" data-testid="surface-button">
        action
      </button>
      <div role="textbox" contentEditable="true" data-testid="readonly-code" />
    </div>
  );
}

function CustomMessageHarness() {
  const guard = useReadOnlyEditGuard(true, '文件已删除，无法编辑');
  return <div {...guard} data-testid="guard" />;
}

function renderHarness(active: boolean) {
  return render(
    <TCopyProvider t={zhCN} locale="zh-CN">
      <GuardHarness active={active} />
    </TCopyProvider>,
  );
}

const toastText = () => useAppStore.getState().toasts.at(-1)?.message;
const toastCount = () => useAppStore.getState().toasts.length;

describe('useReadOnlyEditGuard', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    useAppStore.setState({ toasts: [] });
  });

  afterEach(() => {
    vi.useRealTimers();
    useAppStore.setState({ toasts: [] });
  });

  const resetToastAndAdvance = () => {
    act(() => {
      useAppStore.setState({ toasts: [] });
      vi.advanceTimersByTime(1600);
    });
  };

  it('预览模式点击正文后键入/粘贴/剪切/拖放/IME 组合均提示切换编辑模式', () => {
    renderHarness(true);
    const guard = screen.getByTestId('guard');
    expect(guard.tabIndex).toBe(-1);

    fireEvent.pointerDown(screen.getByTestId('surface-text'));
    expect(document.activeElement).toBe(guard);

    expect(fireEvent.keyDown(guard, { key: 'a' })).toBe(false);
    expect(toastText()).toBe('请切换为「编辑文件」状态');
    expect(useAppStore.getState().toasts.at(-1)?.type).toBe('warning');

    resetToastAndAdvance();
    expect(fireEvent.paste(guard)).toBe(false);
    expect(toastText()).toBe('请切换为「编辑文件」状态');

    resetToastAndAdvance();
    expect(fireEvent.cut(guard)).toBe(false);
    expect(toastText()).toBe('请切换为「编辑文件」状态');

    resetToastAndAdvance();
    expect(fireEvent.drop(guard)).toBe(false);
    expect(toastText()).toBe('请切换为「编辑文件」状态');

    resetToastAndAdvance();
    expect(fireEvent.compositionStart(guard)).toBe(false);
    expect(toastText()).toBe('请切换为「编辑文件」状态');
  });

  it('不打扰选择/滚动/复制等非编辑操作，短时间重复输入只弹一次', () => {
    renderHarness(true);
    const guard = screen.getByTestId('guard');

    fireEvent.keyDown(guard, { key: 'ArrowDown' });
    fireEvent.keyDown(guard, { key: 'Tab' });
    fireEvent.keyDown(guard, { key: 'c', ctrlKey: true });
    expect(toastCount()).toBe(0);

    fireEvent.keyDown(guard, { key: 'a' });
    expect(toastCount()).toBe(1);
    fireEvent.keyDown(guard, { key: 'b' });
    expect(toastCount()).toBe(1);
  });

  it('点击链接不抢焦点；编辑模式下不拦截也不提示', () => {
    renderHarness(true);
    const guard = screen.getByTestId('guard');
    const link = screen.getByTestId('surface-link');
    fireEvent.pointerDown(link);
    expect(document.activeElement).not.toBe(guard);
    expect(link.getAttribute('tabindex')).toBeNull();

    const button = screen.getByTestId('surface-button');
    fireEvent.keyDown(button, { key: 'Enter' });
    fireEvent.paste(button);
    expect(toastCount()).toBe(0);

    fireEvent.keyDown(screen.getByTestId('readonly-code'), { key: 'a' });
    expect(toastText()).toBe('请切换为「编辑文件」状态');

    // 自定义提示（例如已删除文件）覆盖默认文案。
    resetToastAndAdvance();
    render(
      <TCopyProvider t={zhCN} locale="zh-CN">
        <CustomMessageHarness />
      </TCopyProvider>,
    );
    const customGuard = screen.getAllByTestId('guard').at(-1)!;
    fireEvent.keyDown(customGuard, { key: 'a' });
    expect(toastText()).toBe('文件已删除，无法编辑');

    act(() => {
      useAppStore.setState({ toasts: [] });
    });
    renderHarness(false);
    const inactiveGuard = screen.getAllByTestId('guard').at(-1)!;
    expect(inactiveGuard.getAttribute('tabindex')).toBeNull();
    fireEvent.keyDown(inactiveGuard, { key: 'a' });
    fireEvent.paste(inactiveGuard);
    expect(toastCount()).toBe(0);
  });
});
