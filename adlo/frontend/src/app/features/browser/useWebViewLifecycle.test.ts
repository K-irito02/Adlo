import { createRef, useRef, type MutableRefObject } from 'react';
import { act, renderHook, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { BrowserTabState } from '@stores/slices/browserSlice';

const consume = vi.hoisted(() => vi.fn());
const ensureDshStartupRecovery = vi.hoisted(() => vi.fn());

vi.mock('./webViewLifecyclePolicy', () => ({
  consumeFreshAndDecideWebViewCreation: consume,
}));
vi.mock('@features/dsh/dshStartupRecovery', () => ({
  ensureDshStartupRecovery,
}));
vi.mock('./loopbackReadiness', () => ({
  isLoopbackHttpUrl: (url: string) =>
    /^https?:\/\/(127\.0\.0\.1|localhost|\[::1\])(?::\d+)?/i.test(url),
  waitForLoopbackReachable: vi.fn(async () => true),
}));
vi.mock('@shared/env', () => ({ isTauriShell: () => true }));
vi.mock('./useBrowserThemeSync', () => ({ getResolvedTheme: () => 'light' }));
vi.mock('./browserPoolSingleton', () => ({
  browserPool: { destroyTab: vi.fn().mockResolvedValue(undefined) },
}));

import { useWebViewLifecycle } from './useWebViewLifecycle';
import { useAppStore } from '@stores/slicedStore';
import { rememberDownloadSource, resetDownloadOnlyTabsForTest } from './downloadOnlyTabs';

function tab(id: string, url: string): BrowserTabState {
  return {
    id,
    workspaceId: '',
    title: '',
    url,
    titleResolved: true,
    isPinned: false,
    sortOrder: 0,
    isPlayingAudio: false,
    isAudioMuted: false,
    isDownloading: false,
  };
}

function setup(activeTab: BrowserTabState) {
  const createWebViewForTab = vi.fn().mockResolvedValue(null);
  const activateTabInPool = vi.fn().mockResolvedValue(undefined);
  const webViewActiveRef = createRef<boolean>() as MutableRefObject<boolean>;
  webViewActiveRef.current = false;
  const overlayActiveRef = createRef<boolean>() as MutableRefObject<boolean>;
  overlayActiveRef.current = false;

  const view = renderHook(() =>
    useWebViewLifecycle({
      hostId: 'panel',
      activeTab,
      webViewDisabled: false,
      isTabInPool: () => false,
      createWebViewForTab,
      activateTabInPool,
      webViewActiveRef,
      overlayActiveRef,
      updateWebViewBounds: vi.fn(),
    }),
  );
  return { ...view, createWebViewForTab, activateTabInPool };
}

describe('useWebViewLifecycle fresh consumption', () => {
  beforeEach(() => {
    consume.mockReset();
  });

  it('asks the policy before suppressing a download-URL WebView', async () => {
    consume.mockReturnValue({ isFresh: false, suppressDownload: true });
    const { createWebViewForTab } = setup(tab('t1', 'https://example.com/a.zip'));

    await waitFor(() => {
      expect(consume).toHaveBeenCalledWith('t1', 'https://example.com/a.zip');
    });
    expect(createWebViewForTab).not.toHaveBeenCalled();
  });

  it('creates the WebView when the policy reports a fresh tab', async () => {
    consume.mockReturnValue({ isFresh: true, suppressDownload: false });
    const { createWebViewForTab } = setup(tab('t2', 'https://example.com/a.zip'));

    await waitFor(() => {
      expect(createWebViewForTab).toHaveBeenCalledWith(
        't2',
        'https://example.com/a.zip',
        'light',
        'panel',
        undefined,
      );
    });
  });
});

describe('restored DSH tab startup recovery gate', () => {
  beforeEach(() => {
    consume.mockReturnValue({ isFresh: false, suppressDownload: false });
    ensureDshStartupRecovery.mockReset();
    useAppStore.setState({
      browserTabs: [],
      browserTabsById: {},
      browserActiveTabId: '',
      centerTabs: [],
      centerActiveTabId: '',
      downloads: [],
    });
  });

  it('启动恢复完成前不创建 WebView；恢复更新 URL 后才用认证入口创建', async () => {
    const initial = tab('t-dsh', 'http://127.0.0.1:3080/');
    useAppStore.setState({
      browserTabs: [initial],
      browserTabsById: { 't-dsh': initial },
    });
    let resolveRecovery!: (value: boolean) => void;
    const recovery = new Promise<boolean>((resolve) => {
      resolveRecovery = resolve;
    });
    ensureDshStartupRecovery.mockReturnValue(recovery);
    const createWebViewForTab = vi.fn().mockResolvedValue(null);
    const activateTabInPool = vi.fn().mockResolvedValue(undefined);

    renderHook(() => {
      const activeTab = useAppStore((s) => s.browserTabsById['t-dsh']);
      const webViewActiveRef = useRef(false);
      const overlayActiveRef = useRef(false);
      return useWebViewLifecycle({
        hostId: 'center',
        activeTab,
        webViewDisabled: false,
        isTabInPool: () => false,
        createWebViewForTab,
        activateTabInPool,
        webViewActiveRef,
        overlayActiveRef,
        updateWebViewBounds: vi.fn(),
      });
    });

    await waitFor(() => expect(ensureDshStartupRecovery).toHaveBeenCalled());
    expect(createWebViewForTab).not.toHaveBeenCalled();

    const refreshed = tab('t-dsh', 'http://127.0.0.1:3080/?token=fresh');
    act(() => {
      useAppStore.setState({
        browserTabs: [refreshed],
        browserTabsById: { 't-dsh': refreshed },
      });
      resolveRecovery(true);
    });

    await waitFor(() => {
      expect(createWebViewForTab).toHaveBeenCalledWith(
        't-dsh',
        'http://127.0.0.1:3080/?token=fresh',
        'light',
        'center',
        undefined,
      );
    });
    expect(createWebViewForTab).toHaveBeenCalledTimes(1);
    expect(createWebViewForTab).not.toHaveBeenCalledWith(
      't-dsh',
      'http://127.0.0.1:3080/',
      expect.anything(),
      expect.anything(),
      expect.anything(),
    );
  });

  it('store URL 已更新但 effect 尚未重跑时不抢先以旧裸根 URL 创建 WebView', async () => {
    const initial = tab('t-dsh-race', 'http://127.0.0.1:3080/');
    const refreshed = tab('t-dsh-race', 'http://127.0.0.1:3080/?token=fresh');
    useAppStore.setState({
      browserTabs: [initial],
      browserTabsById: { 't-dsh-race': initial },
    });
    let resolveRecovery!: (value: boolean) => void;
    const recovery = new Promise<boolean>((resolve) => {
      resolveRecovery = resolve;
    });
    ensureDshStartupRecovery.mockReturnValue(recovery);
    const createWebViewForTab = vi.fn().mockResolvedValue(null);
    const activateTabInPool = vi.fn().mockResolvedValue(undefined);

    const { rerender } = renderHook(
      ({ activeTab }: { activeTab: BrowserTabState }) => {
        const webViewActiveRef = useRef(false);
        const overlayActiveRef = useRef(false);
        return useWebViewLifecycle({
          hostId: 'center',
          activeTab,
          webViewDisabled: false,
          isTabInPool: () => false,
          createWebViewForTab,
          activateTabInPool,
          webViewActiveRef,
          overlayActiveRef,
          updateWebViewBounds: vi.fn(),
        });
      },
      { initialProps: { activeTab: initial } },
    );

    await waitFor(() => expect(ensureDshStartupRecovery).toHaveBeenCalled());
    expect(createWebViewForTab).not.toHaveBeenCalled();

    // 模拟生产竞态：恢复动作先同步更新 store，再 resolve promise；此时父组件尚未重渲染，
    // 旧 effect 仍持有旧裸根 URL，latestUrl 守卫必须阻止它抢建 WebView。
    await act(async () => {
      useAppStore.setState({
        browserTabs: [refreshed],
        browserTabsById: { 't-dsh-race': refreshed },
      });
      resolveRecovery(true);
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(createWebViewForTab).not.toHaveBeenCalled();

    rerender({ activeTab: refreshed });
    await waitFor(() => {
      expect(createWebViewForTab).toHaveBeenCalledWith(
        't-dsh-race',
        'http://127.0.0.1:3080/?token=fresh',
        'light',
        'center',
        undefined,
      );
    });
    expect(createWebViewForTab).toHaveBeenCalledTimes(1);
    expect(createWebViewForTab).not.toHaveBeenCalledWith(
      't-dsh-race',
      'http://127.0.0.1:3080/',
      expect.anything(),
      expect.anything(),
      expect.anything(),
    );
  });

  it('恢复被静默跳过且 URL 未变时按原 URL 继续创建 WebView', async () => {
    const initial = tab('t-dsh-fallback', 'http://127.0.0.1:3080/');
    useAppStore.setState({
      browserTabs: [initial],
      browserTabsById: { 't-dsh-fallback': initial },
    });
    ensureDshStartupRecovery.mockResolvedValue(false);
    const createWebViewForTab = vi.fn().mockResolvedValue(null);
    const activateTabInPool = vi.fn().mockResolvedValue(undefined);

    renderHook(() => {
      const activeTab = useAppStore((s) => s.browserTabsById['t-dsh-fallback']);
      const webViewActiveRef = useRef(false);
      const overlayActiveRef = useRef(false);
      return useWebViewLifecycle({
        hostId: 'center',
        activeTab,
        webViewDisabled: false,
        isTabInPool: () => false,
        createWebViewForTab,
        activateTabInPool,
        webViewActiveRef,
        overlayActiveRef,
        updateWebViewBounds: vi.fn(),
      });
    });

    await waitFor(() => {
      expect(createWebViewForTab).toHaveBeenCalledWith(
        't-dsh-fallback',
        'http://127.0.0.1:3080/',
        'light',
        'center',
        undefined,
      );
    });
    expect(ensureDshStartupRecovery).toHaveBeenCalled();
  });

  it('当次新建的 fresh DSH 标签不走启动恢复门控', async () => {
    consume.mockReturnValue({ isFresh: true, suppressDownload: false });
    ensureDshStartupRecovery.mockResolvedValue(true);
    const { createWebViewForTab } = setup(tab('t-fresh', 'http://127.0.0.1:3080/?token=x'));

    await waitFor(() => {
      expect(createWebViewForTab).toHaveBeenCalledWith(
        't-fresh',
        'http://127.0.0.1:3080/?token=x',
        'light',
        'panel',
        undefined,
      );
    });
    expect(ensureDshStartupRecovery).not.toHaveBeenCalled();
  });
});

describe('download-only tab lifecycle', () => {
  beforeEach(() => {
    resetDownloadOnlyTabsForTest();
    consume.mockReturnValue({ isFresh: true, suppressDownload: false });
    useAppStore.setState({
      browserTabs: [],
      browserTabsById: {},
      browserActiveTabId: '',
      centerTabs: [],
      centerActiveTabId: '',
      downloads: [],
    });
  });

  it('returns to the source and closes on completion', async () => {
    const source = tab('source', 'https://example.com/');
    const download = tab('dl', 'https://example.com/package.zip');
    useAppStore.setState({
      browserTabs: [source, download],
      browserTabsById: { source, dl: download },
      browserActiveTabId: 'dl',
      centerTabs: [],
      centerActiveTabId: '',
      downloads: [
        {
          id: 'd1',
          url: 'https://example.com/package.zip',
          file_name: 'package.zip',
          file_path: '',
          total_bytes: 10,
          bytes_received: 1,
          mime_type: null,
          status: 'in_progress',
          interrupt_reason: null,
          created_at: 0,
          completed_at: null,
          source_tab_id: 'dl',
        },
      ],
    });
    rememberDownloadSource('dl', 'source');

    setup(download);

    await waitFor(() => {
      expect(useAppStore.getState().browserActiveTabId).toBe('source');
    });

    useAppStore.setState((state) => ({
      downloads: state.downloads.map((d) => ({ ...d, status: 'completed' as const })),
    }));

    await waitFor(() => {
      expect(useAppStore.getState().browserTabs.map((t) => t.id)).toEqual(['source']);
    });
  });
});
