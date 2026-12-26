import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, renderHook } from '@testing-library/react';
import { useAppStore } from '@stores/slicedStore';
import { createAppInfo } from '../../test-fixtures/appInfo';
import { useAppUpdateWatcher } from './useAppUpdateWatcher';

describe('useAppUpdateWatcher', () => {
  const original = useAppStore.getState();
  const originalAppInfo = original.appInfo;

  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    useAppStore.setState({
      appInfo: originalAppInfo,
      checkAppUpdate: original.checkAppUpdate,
      restoreAppUpdate: original.restoreAppUpdate,
      setAppUpdateProgress: original.setAppUpdateProgress,
    });
    Object.defineProperty(window, 'digitalLife', { value: undefined, configurable: true });
  });

  it('waits for appInfo language config before restoring staged update, then restores immediately and checks after the startup delay', () => {
    const restoreAppUpdate = vi.fn(async () => {});
    const checkAppUpdate = vi.fn(async () => {});
    const setAppUpdateProgress = vi.fn();
    useAppStore.setState({
      appInfo: undefined,
      restoreAppUpdate,
      checkAppUpdate,
      setAppUpdateProgress,
    });
    const unsubscribe = vi.fn();
    Object.defineProperty(window, 'digitalLife', {
      value: {
        update: {
          supported: true,
          onProgress: () => unsubscribe,
        },
      },
      configurable: true,
    });

    const { unmount } = renderHook(() => useAppUpdateWatcher());
    expect(restoreAppUpdate).not.toHaveBeenCalled();
    expect(checkAppUpdate).not.toHaveBeenCalled();

    act(() => {
      useAppStore.setState({
        appInfo: createAppInfo({ config: { language: 'en-US' } }),
      });
    });
    expect(restoreAppUpdate).toHaveBeenCalledTimes(1);
    expect(checkAppUpdate).not.toHaveBeenCalled();

    act(() => {
      vi.advanceTimersByTime(45_000);
    });
    expect(checkAppUpdate).toHaveBeenCalledTimes(1);

    unmount();
    expect(unsubscribe).toHaveBeenCalledTimes(1);
  });
});
