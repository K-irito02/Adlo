import React from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import type { CopyDict } from '../../i18n';
import { TCopyProvider } from '../../i18n/TCopyContext';
import { useAppStore } from '../../stores/slicedStore';

vi.mock('@shared/ipc/unsupported', () => ({
  UNAVAILABLE_DEFAULT_BROWSER_STATUS: {
    supported: true,
    isDefault: true,
    httpDefault: true,
    httpsDefault: true,
    htmlDefault: true,
  },
}));

import { BrowserDefaultSettings } from './BrowserDefaultSettings';

const mockT = new Proxy({} as Record<string, string>, {
  get: (_, key) => (typeof key === 'string' ? key : ''),
}) as unknown as CopyDict;

describe('BrowserDefaultSettings shared unavailable status', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    Object.defineProperty(document, 'visibilityState', { configurable: true, value: 'visible' });
    delete (window as unknown as { digitalLife?: unknown }).digitalLife;
    useAppStore.setState({
      isTauri: true,
      isLoadingSettings: false,
      browserDefaultOpenLocation: 'center',
      showToast: vi.fn() as never,
    });
  });

  afterEach(() => {
    cleanup();
    Reflect.deleteProperty(document, 'visibilityState');
  });

  it('reads the shared UNAVAILABLE_DEFAULT_BROWSER_STATUS instead of a local literal', async () => {
    render(
      <TCopyProvider t={mockT} locale="en-US">
        <BrowserDefaultSettings />
      </TCopyProvider>,
    );

    await waitFor(() =>
      expect(screen.getByTestId('default-browser-status').textContent).toBe(
        'browserDefaultBrowserStatusDefault',
      ),
    );
  });
});
