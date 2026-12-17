import React from 'react';
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { render, cleanup, screen, fireEvent, waitFor, act } from '@testing-library/react';
import type { CopyDict } from '../../i18n';
import { TCopyProvider } from '../../i18n/TCopyContext';
import { useAppStore } from '../../stores/slicedStore';
import { BrowserDefaultSettings } from './BrowserDefaultSettings';

const mockT = new Proxy({} as Record<string, string>, {
  get: (_, key) => (typeof key === 'string' ? key : ''),
}) as unknown as CopyDict;

function renderBlock(t: CopyDict = mockT) {
  return render(
    <TCopyProvider t={t} locale="en-US">
      <BrowserDefaultSettings />
    </TCopyProvider>,
  );
}

function makeStatus(overrides: Record<string, boolean> = {}) {
  return {
    supported: true,
    isDefault: false,
    httpDefault: false,
    httpsDefault: false,
    htmlDefault: false,
    ...overrides,
  };
}

function setVisibility(state: 'visible' | 'hidden') {
  Object.defineProperty(document, 'visibilityState', { configurable: true, value: state });
  document.dispatchEvent(new Event('visibilitychange'));
}

async function settleAsyncWork() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

const getDefaultBrowserStatus = vi.fn();
const openDefaultBrowserSettings = vi.fn();
const showToast = vi.fn();

beforeEach(() => {
  vi.clearAllMocks();
  Object.defineProperty(document, 'visibilityState', { configurable: true, value: 'visible' });
  getDefaultBrowserStatus.mockResolvedValue(makeStatus());
  openDefaultBrowserSettings.mockResolvedValue(
    makeStatus({
      isDefault: true,
      httpDefault: true,
      httpsDefault: true,
      htmlDefault: true,
    }),
  );
  (window as unknown as { digitalLife: unknown }).digitalLife = {
    window: {
      getDefaultBrowserStatus,
      openDefaultBrowserSettings,
    },
  };
  useAppStore.setState({
    isTauri: true,
    isLoadingSettings: false,
    browserDefaultOpenLocation: 'center',
    showToast: showToast as never,
  });
});

afterEach(() => {
  vi.useRealTimers();
  cleanup();
  Reflect.deleteProperty(document, 'visibilityState');
  delete (window as unknown as { digitalLife?: unknown }).digitalLife;
});

describe('BrowserDefaultSettings', () => {
  const defaultStatus = () =>
    makeStatus({
      isDefault: true,
      httpDefault: true,
      httpsDefault: true,
      htmlDefault: true,
    });

  it('loads status and disables the settings button in browser mode', async () => {
    renderBlock();
    await waitFor(() =>
      expect(screen.getByTestId('default-browser-status').textContent).toBe(
        'browserDefaultBrowserStatusNone',
      ),
    );
    const status = screen.getByTestId('default-browser-status');
    expect(status.className).toContain('adl-settings-browser__status--info');
    expect(screen.getByTestId('default-browser-open-settings')).not.toBeDisabled();
    expect(screen.getByTestId('default-browser-open-settings').className).toContain(
      'adl-btn--path-pick',
    );
    expect(screen.getByTestId('default-browser-open-settings').className).toContain(
      'adl-settings-browser__open-btn',
    );
    expect(screen.queryByText('browserDefaultBrowserOpenSettings')).toBeTruthy();
    expect(document.querySelector('[data-settings-row="browserDefaultOpenTarget"]')).toBeNull();

    cleanup();
    useAppStore.setState({ isTauri: false });
    renderBlock();
    expect(screen.getByText('browserDefaultBrowserWindowsOnly')).toBeTruthy();
    expect(screen.getByTestId('default-browser-open-settings')).toBeDisabled();
  });

  it('opens Windows default apps settings and reveals the open target once default', async () => {
    renderBlock();
    await waitFor(() => expect(getDefaultBrowserStatus).toHaveBeenCalled());
    expect(document.querySelector('[data-settings-row="browserDefaultOpenTarget"]')).toBeNull();
    fireEvent.click(screen.getByTestId('default-browser-open-settings'));
    await waitFor(() => expect(openDefaultBrowserSettings).toHaveBeenCalledTimes(1));
    await waitFor(() =>
      expect(screen.getByText('browserDefaultBrowserStatusDefault')).toBeTruthy(),
    );
    expect(showToast).toHaveBeenCalledWith('browserDefaultBrowserSettingsOpened', 'success');
    const row = document.querySelector('[data-settings-row="browserDefaultBrowserToggle"]');
    expect(row?.classList.contains('adl-settings-row--no-divider')).toBe(true);
    expect(document.querySelector('[data-settings-row="browserDefaultOpenTarget"]')).not.toBeNull();
  });

  it('changes open location and resets it to center through confirm', async () => {
    getDefaultBrowserStatus.mockResolvedValue(defaultStatus());
    renderBlock();
    await waitFor(() =>
      expect(screen.getByTestId('default-browser-status').textContent).toBe(
        'browserDefaultBrowserStatusDefault',
      ),
    );
    expect(screen.getByTestId('default-browser-status').className).toContain(
      'adl-settings-browser__status--info',
    );
    fireEvent.click(screen.getByRole('button', { name: 'browserDefaultOpenTarget' }));
    fireEvent.click(screen.getByRole('option', { name: 'browserDefaultOpenPanel' }));
    expect(useAppStore.getState().browserDefaultOpenLocation).toBe('panel');
    expect(screen.getByTestId('default-browser-reset')).not.toBeDisabled();

    fireEvent.click(screen.getByTestId('default-browser-reset'));
    const confirmButtons = screen.getAllByRole('button', { name: 'confirm' });
    fireEvent.click(confirmButtons[confirmButtons.length - 1]);
    expect(useAppStore.getState().browserDefaultOpenLocation).toBe('center');
  });

  it('does not poll while hidden and pauses/resumes polling on visibility changes', async () => {
    vi.useFakeTimers();
    try {
      setVisibility('hidden');
      renderBlock();
      await settleAsyncWork();
      expect(getDefaultBrowserStatus).not.toHaveBeenCalled();
      await act(async () => {
        await vi.advanceTimersByTimeAsync(4500);
      });
      expect(getDefaultBrowserStatus).not.toHaveBeenCalled();

      setVisibility('visible');
      await settleAsyncWork();
      expect(getDefaultBrowserStatus).toHaveBeenCalledTimes(1);
      await act(async () => {
        await vi.advanceTimersByTimeAsync(1500);
      });
      expect(getDefaultBrowserStatus).toHaveBeenCalledTimes(2);

      setVisibility('hidden');
      await settleAsyncWork();
      const callsWhenHidden = getDefaultBrowserStatus.mock.calls.length;
      await act(async () => {
        await vi.advanceTimersByTimeAsync(4500);
      });
      expect(getDefaultBrowserStatus).toHaveBeenCalledTimes(callsWhenHidden);
    } finally {
      vi.useRealTimers();
    }
  });

  it('refreshes on focus without starting a timer while hidden and keeps one interval while visible', async () => {
    vi.useFakeTimers();
    try {
      setVisibility('hidden');
      renderBlock();
      await settleAsyncWork();
      await act(async () => {
        window.dispatchEvent(new Event('focus'));
        await Promise.resolve();
        await Promise.resolve();
      });
      expect(getDefaultBrowserStatus).toHaveBeenCalledTimes(1);
      await act(async () => {
        await vi.advanceTimersByTimeAsync(4500);
      });
      expect(getDefaultBrowserStatus).toHaveBeenCalledTimes(1);

      setVisibility('visible');
      await settleAsyncWork();
      expect(getDefaultBrowserStatus).toHaveBeenCalledTimes(2);
      await act(async () => {
        window.dispatchEvent(new Event('focus'));
        await Promise.resolve();
        await Promise.resolve();
      });
      expect(getDefaultBrowserStatus).toHaveBeenCalledTimes(3);
      await act(async () => {
        await vi.advanceTimersByTimeAsync(1500);
      });
      expect(getDefaultBrowserStatus).toHaveBeenCalledTimes(4);
    } finally {
      vi.useRealTimers();
    }
  });
});
