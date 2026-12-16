import { describe, it, expect, vi } from 'vitest';
import { useAppStore } from '@stores/slicedStore';
import { openIncomingTarget } from '../useExternalOpenSubscription';

describe('openIncomingTarget', () => {
  it('opens in the center when the location is center', () => {
    const browserOpenTab = vi.fn(() => 'tab-center');
    const centerShowBrowserTab = vi.fn();
    const navigateRightTool = vi.fn();
    useAppStore.setState({
      browserDefaultOpenLocation: 'center',
      browserOpenTab,
      centerShowBrowserTab,
      navigateRightTool,
    } as never);

    openIncomingTarget('https://example.com/center');

    expect(browserOpenTab).toHaveBeenCalledWith(
      'https://example.com/center',
      undefined,
      undefined,
      undefined,
      'center',
    );
    expect(centerShowBrowserTab).toHaveBeenCalledWith('tab-center');
    expect(navigateRightTool).not.toHaveBeenCalled();
  });

  it('opens in the right browser panel when the location is panel', () => {
    const browserOpenTab = vi.fn(() => 'tab-panel');
    const centerShowBrowserTab = vi.fn();
    const navigateRightTool = vi.fn();
    useAppStore.setState({
      browserDefaultOpenLocation: 'panel',
      browserOpenTab,
      centerShowBrowserTab,
      navigateRightTool,
    } as never);

    openIncomingTarget('file:///C:/tmp/page.html');

    expect(browserOpenTab).toHaveBeenCalledWith('file:///C:/tmp/page.html');
    expect(navigateRightTool).toHaveBeenCalledWith('browser');
    expect(centerShowBrowserTab).not.toHaveBeenCalled();
  });
});
