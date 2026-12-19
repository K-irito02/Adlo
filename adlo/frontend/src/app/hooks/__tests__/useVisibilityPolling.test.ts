import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, renderHook } from '@testing-library/react';
import { useVisibilityPolling } from '../useVisibilityPolling';

interface HookProps {
  active: boolean;
  intervalMs: number;
  tick: (trigger: 'immediate' | 'interval' | 'resume' | 'focus') => void;
  immediate?: boolean;
  refreshOnFocus?: boolean;
}

describe('useVisibilityPolling', () => {
  let hidden = false;

  beforeEach(() => {
    vi.useFakeTimers();
    hidden = false;
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => hidden });
    Object.defineProperty(document, 'visibilityState', {
      configurable: true,
      get: () => (hidden ? 'hidden' : 'visible'),
    });
  });

  afterEach(() => {
    cleanup();
    vi.useRealTimers();
    Reflect.deleteProperty(document, 'hidden');
    Reflect.deleteProperty(document, 'visibilityState');
  });

  function setHidden(next: boolean) {
    hidden = next;
    act(() => {
      document.dispatchEvent(new Event('visibilitychange'));
    });
  }

  function renderPolling(overrides: Partial<HookProps> = {}) {
    const props: HookProps = {
      active: true,
      intervalMs: 1000,
      tick: vi.fn(),
      ...overrides,
    };
    const view = renderHook(
      (current: HookProps) =>
        useVisibilityPolling({
          active: current.active,
          intervalMs: current.intervalMs,
          tick: current.tick,
          immediate: current.immediate,
          refreshOnFocus: current.refreshOnFocus,
        }),
      { initialProps: props },
    );
    return { ...view, props };
  }

  it('tick 立即执行一次并按 interval 周期执行', () => {
    const { props } = renderPolling();
    expect(props.tick).toHaveBeenCalledTimes(1);
    expect(props.tick).toHaveBeenLastCalledWith('immediate');

    act(() => {
      vi.advanceTimersByTime(3000);
    });
    expect(props.tick).toHaveBeenCalledTimes(4);
    expect(props.tick).toHaveBeenLastCalledWith('interval');
  });

  it('以隐藏状态挂载时不 tick 也不启动计时器，直到恢复可见', () => {
    hidden = true;
    const { props } = renderPolling();
    expect(props.tick).not.toHaveBeenCalled();
    expect(vi.getTimerCount()).toBe(0);

    act(() => {
      vi.advanceTimersByTime(5000);
    });
    expect(props.tick).not.toHaveBeenCalled();

    setHidden(false);
    expect(props.tick).toHaveBeenCalledTimes(1);
    expect(props.tick).toHaveBeenLastCalledWith('resume');
    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(props.tick).toHaveBeenCalledTimes(2);
  });

  it('隐藏时停表，恢复可见时立即 tick 并重建 interval', () => {
    const { props } = renderPolling();
    expect(props.tick).toHaveBeenCalledTimes(1);

    setHidden(true);
    act(() => {
      vi.advanceTimersByTime(5000);
    });
    expect(props.tick).toHaveBeenCalledTimes(1);
    expect(vi.getTimerCount()).toBe(0);

    setHidden(false);
    expect(props.tick).toHaveBeenCalledTimes(2);
    expect(props.tick).toHaveBeenLastCalledWith('resume');
    act(() => {
      vi.advanceTimersByTime(2000);
    });
    expect(props.tick).toHaveBeenCalledTimes(4);
  });

  it('active=false 时不 tick，切换为 false 会清理计时器', () => {
    const { props, rerender } = renderPolling({ active: false });
    expect(props.tick).not.toHaveBeenCalled();
    expect(vi.getTimerCount()).toBe(0);

    act(() => {
      vi.advanceTimersByTime(3000);
    });
    expect(props.tick).not.toHaveBeenCalled();

    rerender({ ...props, active: true });
    expect(props.tick).toHaveBeenCalledTimes(1);
    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(props.tick).toHaveBeenCalledTimes(2);

    rerender({ ...props, active: false });
    expect(vi.getTimerCount()).toBe(0);
    act(() => {
      vi.advanceTimersByTime(3000);
    });
    expect(props.tick).toHaveBeenCalledTimes(2);
  });

  it('卸载后清理计时器与监听器', () => {
    const { props, unmount } = renderPolling();
    expect(props.tick).toHaveBeenCalledTimes(1);
    expect(vi.getTimerCount()).toBe(1);

    unmount();
    expect(vi.getTimerCount()).toBe(0);
    act(() => {
      vi.advanceTimersByTime(3000);
      document.dispatchEvent(new Event('visibilitychange'));
    });
    expect(props.tick).toHaveBeenCalledTimes(1);
  });

  it('tick 身份变化不会重置计时器', () => {
    const { props, rerender } = renderPolling();
    const nextTick = vi.fn();
    act(() => {
      vi.advanceTimersByTime(400);
    });

    rerender({ ...props, tick: nextTick });
    expect(nextTick).not.toHaveBeenCalled();
    expect(props.tick).toHaveBeenCalledTimes(1);
    expect(vi.getTimerCount()).toBe(1);

    act(() => {
      vi.advanceTimersByTime(600);
    });
    expect(nextTick).toHaveBeenCalledTimes(1);
    expect(nextTick).toHaveBeenLastCalledWith('interval');
    expect(props.tick).toHaveBeenCalledTimes(1);
  });

  it('intervalMs 变化时重建计时器并遵循 immediate', () => {
    const { props, rerender } = renderPolling({ intervalMs: 1000 });
    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(props.tick).toHaveBeenCalledTimes(2);

    rerender({ ...props, intervalMs: 2000 });
    expect(props.tick).toHaveBeenCalledTimes(3);
    expect(props.tick).toHaveBeenLastCalledWith('immediate');
    act(() => {
      vi.advanceTimersByTime(2000);
    });
    expect(props.tick).toHaveBeenCalledTimes(4);

    rerender({ ...props, intervalMs: 3000, immediate: false });
    expect(props.tick).toHaveBeenCalledTimes(4);
    act(() => {
      vi.advanceTimersByTime(3000);
    });
    expect(props.tick).toHaveBeenCalledTimes(5);
  });

  it('immediate=false 时挂载不立即 tick，恢复可见仍立即 tick', () => {
    const { props } = renderPolling({ immediate: false });
    expect(props.tick).not.toHaveBeenCalled();

    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(props.tick).toHaveBeenCalledTimes(1);
    expect(props.tick).toHaveBeenLastCalledWith('interval');

    setHidden(true);
    setHidden(false);
    expect(props.tick).toHaveBeenCalledTimes(2);
    expect(props.tick).toHaveBeenLastCalledWith('resume');
  });

  it('refreshOnFocus 在隐藏时仅 tick，可见时触发 tick 且保持单一计时器', () => {
    const { props } = renderPolling({ refreshOnFocus: true });
    expect(props.tick).toHaveBeenCalledTimes(1);

    act(() => {
      window.dispatchEvent(new Event('focus'));
    });
    expect(props.tick).toHaveBeenCalledTimes(2);
    expect(vi.getTimerCount()).toBe(1);

    setHidden(true);
    act(() => {
      window.dispatchEvent(new Event('focus'));
    });
    expect(props.tick).toHaveBeenCalledTimes(3);
    expect(vi.getTimerCount()).toBe(0);

    setHidden(false);
    expect(props.tick).toHaveBeenCalledTimes(4);
    expect(props.tick).toHaveBeenLastCalledWith('resume');
    act(() => {
      window.dispatchEvent(new Event('focus'));
    });
    expect(props.tick).toHaveBeenCalledTimes(5);
    expect(props.tick).toHaveBeenLastCalledWith('focus');
    expect(vi.getTimerCount()).toBe(1);
  });
});
