import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { renderHook, act } from '@testing-library/react';
import * as mod from '../useBrowserPageMeta';
import { useAppStore } from '@stores/slicedStore';
import * as siteMetaCache from '@utils/siteMetaCache';
import { pageMetaClient } from '@utils/pageMetaClient';
import { historyDedupKey } from '@utils/browserDisplayUtils';
import type { PageMetaUpdatedPayload } from '@shared/ipc/browser';

const { applyBroadcastTitle, titleSourceRef } = mod;

vi.mock('@utils/pageMetaClient', () => ({
  pageMetaClient: {
    subscribeUpdated: vi.fn(),
    report: vi.fn(),
  },
}));

let capturedListener: ((p: PageMetaUpdatedPayload) => void) | undefined;

describe('useBrowserPageMeta history title dedup (⑤)', () => {
  beforeEach(async () => {
    capturedListener = undefined;
    vi.mocked(pageMetaClient.subscribeUpdated).mockImplementation((cb) => {
      capturedListener = cb;
      return () => {};
    });
    vi.mocked(pageMetaClient.report).mockReset();
    siteMetaCache.setSiteMetaBackendForTest(siteMetaCache.createMockSiteMetaBackend());
    await siteMetaCache.initSiteMetaCache();
    useAppStore.setState({
      browserTabs: [],
      browserHistory: [
        { id: 'h1', url: 'https://example.com/page#section', title: 'Old', visitedAt: Date.now() },
      ],
    });
  });

  afterEach(() => {
    useAppStore.setState({ browserHistory: [], browserTabs: [] });
  });

  it('broadcast for a hash-variant URL updates the dedup-matching history entry title', () => {
    renderHook(() => mod.useBrowserPageMeta());
    expect(capturedListener).toBeDefined();
    act(() => {
      capturedListener!({
        url: 'https://example.com/page#section',
        title: 'NewTitle',
        faviconUrl: '',
        faviconDataUri: '',
        source: 'http',
      });
    });
    const entry = useAppStore
      .getState()
      .browserHistory.find(
        (h) => historyDedupKey(h.url) === historyDedupKey('https://example.com/page'),
      );
    expect(entry?.title).toBe('NewTitle');
  });
});

describe('useBrowserPageMeta handlePageMeta http(s) guard (⑩)', () => {
  beforeEach(async () => {
    vi.mocked(pageMetaClient.report).mockReset();
    siteMetaCache.setSiteMetaBackendForTest(siteMetaCache.createMockSiteMetaBackend());
    await siteMetaCache.initSiteMetaCache();
    useAppStore.setState({
      browserTabs: [
        {
          id: 'tab1',
          workspaceId: 'ws1',
          title: '',
          url: 'https://example.com/',
          titleResolved: false,
          isPinned: false,
          sortOrder: 0,
          isPlayingAudio: false,
          isAudioMuted: false,
          isDownloading: false,
        },
      ],
      browserActiveTabId: 'tab1',
      browserHistory: [],
    });
  });

  afterEach(() => {
    useAppStore.setState({ browserHistory: [], browserTabs: [], browserActiveTabId: '' });
    titleSourceRef.clear();
  });

  it('non-http(s) meta url is ignored: no tab/history update and no report', () => {
    const { result } = renderHook(() => mod.useBrowserPageMeta());
    act(() => {
      result.current.handlePageMeta({ url: 'about:blank', title: 'X', favicon: '' });
    });
    expect(useAppStore.getState().browserTabs[0].title).toBe('');
    expect(vi.mocked(pageMetaClient.report)).not.toHaveBeenCalled();
    expect(siteMetaCache.getCachedSiteMeta('about:blank')).toBeUndefined();
  });

  it('http(s) meta url is processed normally', () => {
    const { result } = renderHook(() => mod.useBrowserPageMeta());
    act(() => {
      result.current.handlePageMeta({
        url: 'https://example.com/',
        title: '真实标题',
        favicon: '',
      });
    });
    expect(useAppStore.getState().browserTabs[0].title).toBe('真实标题');
    expect(vi.mocked(pageMetaClient.report)).toHaveBeenCalledTimes(1);
  });

  it('file:// meta updates the local tab title without hitting the HTTP meta cache', () => {
    useAppStore.setState({
      browserTabs: [{ ...useAppStore.getState().browserTabs[0], url: 'file:///D:/Desktop/a.html' }],
    });
    const { result } = renderHook(() => mod.useBrowserPageMeta());
    act(() => {
      result.current.handlePageMeta({
        url: 'file:///D:/Desktop/a.html',
        title: 'Bookmarks',
        favicon: '',
      });
    });
    expect(useAppStore.getState().browserTabs[0].title).toBe('Bookmarks');
    expect(vi.mocked(pageMetaClient.report)).not.toHaveBeenCalled();
  });
});

describe('applyBroadcastTitle (light app gate)', () => {
  it('applyBroadcastTitle: placeholder tab is filled by com broadcast', () => {
    expect(applyBroadcastTitle({ title: '', id: 't1' }, 'https://a.com/', '新标题', 'com')).toBe(
      true,
    );
    expect(
      applyBroadcastTitle({ title: 'a.com', id: 't1' }, 'https://a.com/', '新标题', 'com'),
    ).toBe(true);
  });

  it('applyBroadcastTitle: http/iframe overwrites anything', () => {
    expect(
      applyBroadcastTitle({ title: '真实', id: 't1' }, 'https://a.com/', '新标题', 'http'),
    ).toBe(true);
  });

  it('applyBroadcastTitle: com does not overwrite http-sourced title', () => {
    titleSourceRef.set('t1', 'http');
    expect(
      applyBroadcastTitle(
        { title: '真实', id: 't1' },
        'https://a.com/',
        '陈旧',
        'com',
        titleSourceRef.get('t1'),
      ),
    ).toBe(false);
  });
});

function makeTab(id: string, url: string, active = false) {
  return {
    id,
    workspaceId: 'ws1',
    title: '',
    url,
    titleResolved: false,
    isPinned: false,
    sortOrder: 0,
    isPlayingAudio: false,
    isAudioMuted: false,
    isDownloading: false,
    ...(active ? { active: true } : {}),
  };
}

describe('useBrowserPageMeta tab URL identity key', () => {
  beforeEach(async () => {
    vi.mocked(pageMetaClient.report).mockReset();
    siteMetaCache.setSiteMetaBackendForTest(siteMetaCache.createMockSiteMetaBackend());
    await siteMetaCache.initSiteMetaCache();
    useAppStore.setState({ browserHistory: [], browserTabs: [], browserActiveTabId: '' });
  });

  afterEach(() => {
    useAppStore.setState({ browserHistory: [], browserTabs: [], browserActiveTabId: '' });
    titleSourceRef.clear();
  });

  it('does not cross-contaminate titles across different ports with the same path', () => {
    useAppStore.setState({
      browserTabs: [
        makeTab('t3000', 'http://localhost:3000/app'),
        makeTab('t5173', 'http://localhost:5173/app'),
      ],
      browserActiveTabId: 't3000',
    });
    const { result } = renderHook(() => mod.useBrowserPageMeta());
    act(() => {
      result.current.handlePageMeta({
        url: 'http://localhost:3000/app',
        title: 'Port3000',
        favicon: '',
      });
    });
    const tabs = useAppStore.getState().browserTabs;
    expect(tabs.find((t) => t.id === 't3000')?.title).toBe('Port3000');
    expect(tabs.find((t) => t.id === 't5173')?.title).toBe('');
  });

  it('matches a hash-variant meta URL to the tab and applies its title', () => {
    useAppStore.setState({
      browserTabs: [makeTab('tHash', 'https://example.com/page#section')],
      browserActiveTabId: 'tHash',
    });
    const { result } = renderHook(() => mod.useBrowserPageMeta());
    act(() => {
      result.current.handlePageMeta({
        url: 'https://example.com/page',
        title: 'HashTitle',
        favicon: '',
      });
    });
    expect(useAppStore.getState().browserTabs[0].title).toBe('HashTitle');
  });

  it('keeps modal_id variants distinct while ignoring tracking params', () => {
    useAppStore.setState({
      browserTabs: [
        makeTab('tVideo', 'https://a.com/p?modal_id=123&type=general'),
        makeTab('tBase', 'https://a.com/p?type=general'),
      ],
      browserActiveTabId: 'tVideo',
    });
    const { result } = renderHook(() => mod.useBrowserPageMeta());
    act(() => {
      result.current.handlePageMeta({
        url: 'https://a.com/p?modal_id=456&type=general&vd_source=x',
        title: 'OtherVideo',
        favicon: '',
      });
    });
    const tabs = useAppStore.getState().browserTabs;
    expect(tabs.find((t) => t.id === 'tVideo')?.title).toBe('');
    expect(tabs.find((t) => t.id === 'tBase')?.title).toBe('');

    // 正向：同 modal_id、不同 tracking 参数仍归一到同一视频标签并写入标题。
    act(() => {
      result.current.handlePageMeta({
        url: 'https://a.com/p?modal_id=456&type=general&vd_source=tracking',
        title: 'Video456',
        favicon: '',
      });
    });
    const updated = useAppStore.getState().browserTabs;
    expect(updated.find((t) => t.id === 'tVideo')?.title).toBe('Video456');
    expect(updated.find((t) => t.id === 'tBase')?.title).toBe('');
  });
});
