// @vitest-environment jsdom
import { act, cleanup, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SystemMonitorPanel } from '../SystemMonitorPanel';
import { useAppStore } from '@stores/slicedStore';

vi.mock('@i18n/useTCopy', () => ({
  useTCopy: () => ({
    t: { systemMonitor: 'System Monitor' },
    formatT: (_t: unknown, key: string) => key,
  }),
}));
vi.mock('../CpuMemoryMini', () => ({ CpuMemoryMini: () => null }));
vi.mock('../SysmonDetails', () => ({ SysmonDetails: () => null }));

describe('SystemMonitorPanel polling', () => {
  let fetchSpy: ReturnType<typeof vi.fn>;
  let hidden = false;

  beforeEach(() => {
    vi.useFakeTimers();
    fetchSpy = vi.fn(async () => {});
    hidden = false;
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => hidden });
    Object.defineProperty(document, 'visibilityState', {
      configurable: true,
      get: () => (hidden ? 'hidden' : 'visible'),
    });
    useAppStore.setState({
      sysmonCollapsed: false,
      fetchSystemSnapshot: fetchSpy as never,
    });
  });

  afterEach(() => {
    cleanup();
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it('隐藏（侧栏折叠）时不轮询，恢复 active 后立即拉取并恢复节奏', () => {
    const view = render(<SystemMonitorPanel active={false} />);
    expect(fetchSpy).not.toHaveBeenCalled();

    view.rerender(<SystemMonitorPanel active />);
    expect(fetchSpy).toHaveBeenCalledTimes(1);
    act(() => {
      vi.advanceTimersByTime(2000);
    });
    expect(fetchSpy).toHaveBeenCalledTimes(3);

    hidden = true;
    act(() => {
      document.dispatchEvent(new Event('visibilitychange'));
      vi.advanceTimersByTime(5000);
    });
    expect(fetchSpy).toHaveBeenCalledTimes(3);

    hidden = false;
    act(() => {
      document.dispatchEvent(new Event('visibilitychange'));
    });
    expect(fetchSpy).toHaveBeenCalledTimes(4);
  });
});
