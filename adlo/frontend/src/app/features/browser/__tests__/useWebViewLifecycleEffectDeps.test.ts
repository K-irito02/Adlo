import { createRef, type MutableRefObject } from 'react';
import { act, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useAppStore } from '@stores/slicedStore';
import type { BrowserTabState } from '@stores/slices/browserSlice';
import { HIDDEN_WEBVIEW_OFFSCREEN_COORD } from '../useWebViewVisibility';
import { resetRevealGateForTest } from '../browserRevealGate';
import { resetDownloadOnlyTabsForTest } from '../downloadOnlyTabs';

const consume = vi.hoisted(() => vi.fn());

vi.mock('../webViewLifecyclePolicy', () => ({
  consumeFreshAndDecideWebViewCreation: consume,
}));
vi.mock('@shared/env', () => ({ isTauriShell: () => true }));
vi.mock('../useBrowserThemeSync', () => ({ getResolvedTheme: () => 'light' }));

import { useWebViewLifecycle } from '../useWebViewLifecycle';

const HIDDEN_BOUNDS = {
  x: HIDDEN_WEBVIEW_OFFSCREEN_COORD,
  y: HIDDEN_WEBVIEW_OFFSCREEN_COORD,
  width: 1,
  height: 1,
};

function tab(id: string, url: string, title = ''): BrowserTabState {
  return {
    id,
    workspaceId: '',
    title,
    url,
    titleResolved: true,
    isPinned: false,
    sortOrder: 0,
    isPlayingAudio: false,
    isAudioMuted: false,
    isDownloading: false,
  };
}

function seedTabs(tabs: BrowserTabState[]) {
  useAppStore.setState({
    browserTabs: tabs,
    browserTabsById: Object.fromEntries(tabs.map((item) => [item.id, item])),
    browserActiveTabId: tabs[0]?.id ?? '',
    centerTabs: [],
    centerActiveTabId: '',
    downloads: [],
  });
}

interface HostProps {
  tab: BrowserTabState;
  hostId: 'panel' | 'center';
}

function setup(initialTab: BrowserTabState) {
  const isTabInPool = () => true;
  const createWebViewForTab = vi.fn(async () => null);
  const activateTabInPool = vi.fn(async (_tabId: string) => {});
  const updateWebViewBounds = vi.fn();
  const webViewActiveRef = createRef<boolean>() as MutableRefObject<boolean>;
  webViewActiveRef.current = false;
  const overlayActiveRef = createRef<boolean>() as MutableRefObject<boolean>;
  overlayActiveRef.current = false;

  const view = renderHook(
    ({ tab: activeTab, hostId }: HostProps) =>
      useWebViewLifecycle({
        hostId,
        activeTab,
        webViewDisabled: false,
        isTabInPool,
        createWebViewForTab,
        activateTabInPool,
        webViewActiveRef,
        overlayActiveRef,
        updateWebViewBounds,
      }),
    { initialProps: { tab: initialTab, hostId: 'panel' } as HostProps },
  );
  return { ...view, createWebViewForTab, activateTabInPool, updateWebViewBounds };
}

async function flushEffectFrames() {
  await act(async () => {
    await new Promise<void>((resolve) => {
      requestAnimationFrame(() => {
        requestAnimationFrame(() => {
          requestAnimationFrame(() => resolve());
        });
      });
    });
  });
}

describe('useWebViewLifecycle effect identity', () => {
  const setTabBounds = vi.fn(async (_tabId: string, _bounds: unknown) => undefined);

  beforeEach(() => {
    consume.mockReturnValue({ isFresh: true, suppressDownload: false });
    resetRevealGateForTest();
    resetDownloadOnlyTabsForTest();
    setTabBounds.mockClear();
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    (window as unknown as { digitalLife?: unknown }).digitalLife = {
      browser: { setTabBounds },
    };
    seedTabs([]);
  });

  afterEach(() => {
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
    (window as unknown as { digitalLife?: unknown }).digitalLife = undefined;
  });

  it('title-only rerender on the same tab id/url does not re-activate or refresh bounds', async () => {
    const active = tab('t1', 'https://example.com/a', 'Original');
    seedTabs([active]);
    const { rerender, createWebViewForTab, activateTabInPool, updateWebViewBounds } = setup(active);

    await flushEffectFrames();
    expect(activateTabInPool).toHaveBeenCalledTimes(1);
    expect(activateTabInPool).toHaveBeenLastCalledWith('t1');
    expect(updateWebViewBounds).toHaveBeenCalledTimes(1);

    rerender({ tab: { ...active, title: 'Updated title' }, hostId: 'panel' });
    await flushEffectFrames();

    expect(createWebViewForTab).not.toHaveBeenCalled();
    expect(activateTabInPool).toHaveBeenCalledTimes(1);
    expect(updateWebViewBounds).toHaveBeenCalledTimes(1);
    expect(setTabBounds).not.toHaveBeenCalled();
  });

  it('same-tab URL change still re-activates the tab and refreshes bounds', async () => {
    const active = tab('t1', 'https://example.com/a');
    seedTabs([active]);
    const { rerender, activateTabInPool, updateWebViewBounds } = setup(active);

    await flushEffectFrames();
    expect(activateTabInPool).toHaveBeenCalledTimes(1);
    expect(updateWebViewBounds).toHaveBeenCalledTimes(1);

    rerender({ tab: { ...active, url: 'https://example.com/b' }, hostId: 'panel' });
    await flushEffectFrames();

    expect(activateTabInPool).toHaveBeenCalledTimes(2);
    expect(activateTabInPool).toHaveBeenLastCalledWith('t1');
    expect(updateWebViewBounds).toHaveBeenCalledTimes(2);
    expect(setTabBounds).not.toHaveBeenCalled();
  });

  it('switching to another tab still hides the previous WebView and activates the new tab', async () => {
    const first = tab('t1', 'https://example.com/a');
    const second = tab('t2', 'https://example.com/b');
    seedTabs([first, second]);
    const { rerender, activateTabInPool, updateWebViewBounds } = setup(first);

    await flushEffectFrames();
    expect(activateTabInPool).toHaveBeenCalledTimes(1);
    expect(activateTabInPool).toHaveBeenLastCalledWith('t1');

    rerender({ tab: second, hostId: 'panel' });
    await flushEffectFrames();

    expect(setTabBounds).toHaveBeenCalledWith('t1', HIDDEN_BOUNDS);
    expect(activateTabInPool).toHaveBeenCalledTimes(2);
    expect(activateTabInPool).toHaveBeenLastCalledWith('t2');
    expect(updateWebViewBounds).toHaveBeenCalledTimes(2);
  });

  it('hostId change with unchanged tab id/url still re-runs activation', async () => {
    const active = tab('t1', 'https://example.com/a');
    seedTabs([active]);
    const { rerender, activateTabInPool, updateWebViewBounds } = setup(active);

    await flushEffectFrames();
    expect(activateTabInPool).toHaveBeenCalledTimes(1);
    expect(updateWebViewBounds).toHaveBeenCalledTimes(1);

    rerender({ tab: active, hostId: 'center' });
    await flushEffectFrames();

    expect(activateTabInPool).toHaveBeenCalledTimes(2);
    expect(activateTabInPool).toHaveBeenLastCalledWith('t1');
    expect(updateWebViewBounds).toHaveBeenCalledTimes(2);
  });
});
