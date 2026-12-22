import { describe, it, expect, beforeEach, vi } from 'vitest';
import { markResolvedTitles } from '../composite';
import { isBrowserTab } from '../registry';
import { useAppStore } from '@stores/slicedStore';
import { hydrateAll, resetHydrationForTest } from '../hydrate';

describe('isBrowserTab shareProfile guard', () => {
  const base = { id: 'b', title: 't', url: 'https://example.com' };
  it('accepts a boolean snapshot', () => {
    expect(isBrowserTab({ ...base, shareProfile: false })).toBe(true);
    expect(isBrowserTab({ ...base, shareProfile: true })).toBe(true);
    expect(isBrowserTab(base)).toBe(true);
  });

  it('rejects a non-boolean snapshot', () => {
    expect(isBrowserTab({ ...base, shareProfile: 'false' })).toBe(false);
  });
});

describe('markResolvedTitles', () => {
  it('marks tabs with a real title as resolved', () => {
    const tabs = [{ id: 'browser-1', title: 'Example', url: 'https://example.com' }];
    expect(markResolvedTitles(tabs as never)[0].titleResolved).toBe(true);
  });

  it('keeps an explicit titleResolved flag untouched', () => {
    const tabs = [{ id: 'browser-1', title: '新建标签页', url: '', titleResolved: false }];
    expect(markResolvedTitles(tabs as never)[0].titleResolved).toBe(false);
  });

  it('does not mutate the input array', () => {
    const tabs = [{ id: 'browser-1', title: 'Example', url: 'https://example.com' }];
    markResolvedTitles(tabs as never);
    expect('titleResolved' in tabs[0]).toBe(false);
  });
});

describe('bookmark identity', () => {
  it('keeps bookmark entries independent from tab ids', () => {
    const state = useAppStore.getState();
    expect(state.browserBookmarks).toEqual([]);
    expect(state.browserBookmarkFolders).toEqual([]);
  });
});

describe('composite hydration is defensive', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    localStorage.clear();
    resetHydrationForTest();
  });

  it('does not throw and keeps browserTabs at its fallback when the raw value is not an array', () => {
    localStorage.setItem('adl:browser.tabs', JSON.stringify({ id: 'browser-1', url: 'x' }));

    let patch: Partial<Record<string, unknown>> = {};
    expect(() => {
      patch = hydrateAll().patch as Partial<Record<string, unknown>>;
    }).not.toThrow();

    expect(patch.browserTabs).toEqual([]);
  });

  it('resets transient runtime audio/download flags restored from disk', () => {
    localStorage.setItem(
      'adl:browser.tabs',
      JSON.stringify([
        {
          id: 'tab-music',
          title: '网易云音乐',
          url: 'https://music.163.com/',
          isPlayingAudio: true,
          isAudioMuted: true,
          isDownloading: true,
        },
      ]),
    );

    const patch = hydrateAll().patch as Partial<Record<string, unknown>>;
    const tabs = patch.browserTabs as {
      id: string;
      isPlayingAudio: boolean;
      isAudioMuted: boolean;
      isDownloading: boolean;
    }[];
    expect(tabs[0]).toMatchObject({
      id: 'tab-music',
      isPlayingAudio: false,
      isAudioMuted: false,
      isDownloading: false,
    });
  });

  it('keeps the tab shareProfile snapshot across a persistence round-trip', () => {
    localStorage.setItem(
      'adl:browser.tabs',
      JSON.stringify([
        { id: 'tab-snap', title: 'Snap', url: 'https://snap.test', shareProfile: false },
      ]),
    );

    const patch = hydrateAll().patch as Partial<Record<string, unknown>>;
    const tabs = patch.browserTabs as { id: string; shareProfile?: boolean }[];

    expect(tabs.find((tab) => tab.id === 'tab-snap')?.shareProfile).toBe(false);
  });

  it('rejects an array holding a malformed item instead of writing it back into the store', () => {
    // 登记表的 isBrowserTab 要求 id/title/url 均为字符串 ⇒ 整值拒绝、回退 fallback。
    // composite 必须复用同一份校验器：不得用同一份原始值再构造补丁覆盖 fallback。
    localStorage.setItem('adl:browser.tabs', JSON.stringify([{ id: 1 }]));

    let patch: Partial<Record<string, unknown>> = {};
    expect(() => {
      patch = hydrateAll().patch as Partial<Record<string, unknown>>;
    }).not.toThrow();

    expect(patch.browserTabs).toEqual([]);
    // 畸形项不得经由 composite 进入任何派生字段
    expect(patch.browserTabsById).toBeUndefined();
    expect(patch.browserActiveTabId).toBe('');
  });

  it('rejects a workspace-bookmark record holding a malformed item', () => {
    // 该项有 url，但缺 title / addedAt / lastModifiedAt ⇒ isBookmarkEntry 拒绝整值
    localStorage.setItem(
      'adl:browser.workspaceBookmarks',
      JSON.stringify({ ws1: [{ id: 'bm-a', url: 'https://malformed.test' }] }),
    );

    let patch: Partial<Record<string, unknown>> = {};
    expect(() => {
      patch = hydrateAll().patch as Partial<Record<string, unknown>>;
    }).not.toThrow();

    expect(patch.browserWorkspaceBookmarks).toEqual({});
  });

  it('rejects a bookmark-folder array holding a malformed folder', () => {
    // 该文件夹有 entries 子项，但缺 id/name/createdAt ⇒ isBookmarkFolder 拒绝整值
    localStorage.setItem(
      'adl:browser.bookmarkFolders',
      JSON.stringify([{ entries: [{ id: 'bm-b' }] }]),
    );
    localStorage.setItem(
      'adl:browser.tabs',
      JSON.stringify([{ id: 'tab-b', title: 'B', url: 'https://from-tab.test' }]),
    );

    let patch: Partial<Record<string, unknown>> = {};
    expect(() => {
      patch = hydrateAll().patch as Partial<Record<string, unknown>>;
    }).not.toThrow();

    expect(patch.browserBookmarkFolders).toEqual([]);
  });
});
