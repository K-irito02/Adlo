import { describe, it, expect, vi } from 'vitest';
import { useAppStore } from '@stores/slicedStore';
import { openIncomingTarget } from '../useExternalOpenSubscription';

describe('openIncomingTarget', () => {
  it('opens in the center when the location is center', () => {
    const openBrowserUrl = vi.fn();
    useAppStore.setState({
      browserDefaultOpenLocation: 'center',
      openBrowserUrl,
    } as never);

    openIncomingTarget('https://example.com/center');

    expect(openBrowserUrl).toHaveBeenCalledWith({
      url: 'https://example.com/center',
      location: 'center',
    });
  });

  it('opens in the right browser panel when the location is panel', () => {
    const openBrowserUrl = vi.fn();
    useAppStore.setState({
      browserDefaultOpenLocation: 'panel',
      openBrowserUrl,
    } as never);

    openIncomingTarget('file:///C:/tmp/page.html');

    expect(openBrowserUrl).toHaveBeenCalledWith({
      url: 'file:///C:/tmp/page.html',
      location: 'panel',
    });
  });

  it('falls back to center when no default location is configured', () => {
    const openBrowserUrl = vi.fn();
    useAppStore.setState({
      browserDefaultOpenLocation: undefined,
      openBrowserUrl,
    } as never);

    openIncomingTarget('https://example.com/default');

    expect(openBrowserUrl).toHaveBeenCalledWith({
      url: 'https://example.com/default',
      location: 'center',
    });
  });
});
