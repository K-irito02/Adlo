import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { createRef, type MutableRefObject } from 'react';
import { renderHook } from '@testing-library/react';
import { useAppStore } from '@stores/slicedStore';
import type { BrowserTabState } from '@stores/slices/browserSlice';
import { shouldHostHideTab } from '@stores/slices/tabLocation';
import { HIDDEN_WEBVIEW_OFFSCREEN_COORD, hideTabWebViewOffscreen } from '../useWebViewVisibility';
import { useWebViewLifecycle } from '../useWebViewLifecycle';

const HIDDEN_BOUNDS = {
  x: HIDDEN_WEBVIEW_OFFSCREEN_COORD,
  y: HIDDEN_WEBVIEW_OFFSCREEN_COORD,
  width: 1,
  height: 1,
};

describe('shouldHostHideTab（E1 双宿主竞态守卫）', () => {
  it('面板不隐藏已归属中心的标签，中心不隐藏已归属面板的标签', () => {
    expect(shouldHostHideTab('panel', { location: 'center' })).toBe(false);
    expect(shouldHostHideTab('center', { location: 'center' })).toBe(true);
    expect(shouldHostHideTab('center', { location: 'panel' })).toBe(false);
    expect(shouldHostHideTab('panel', { location: 'panel' })).toBe(true);
    // 缺省 location 等同面板。
    expect(shouldHostHideTab('panel', {})).toBe(true);
    expect(shouldHostHideTab('center', {})).toBe(false);
  });

  it('已删除的标签允许隐藏（不残留表面）', () => {
    expect(shouldHostHideTab('panel', undefined)).toBe(true);
    expect(shouldHostHideTab('center', undefined)).toBe(true);
  });
});

describe('hideTabWebViewOffscreen（生产隐藏助手）', () => {
  const setTabBounds = vi.fn(async (_tabId: string, _bounds: unknown) => undefined);

  beforeEach(() => {
    setTabBounds.mockClear();
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    (window as unknown as { digitalLife?: unknown }).digitalLife = {
      browser: { setTabBounds },
    };
    useAppStore.setState({
      browserTabs: [],
      browserTabsById: {},
      browserActiveTabId: '',
      centerTabs: [],
      centerActiveTabId: '',
      downloads: [],
    });
  });

  afterEach(() => {
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
    (window as unknown as { digitalLife?: unknown }).digitalLife = undefined;
  });

  function openTab(url: string, title: string, location?: 'panel' | 'center'): string {
    return useAppStore.getState().browserOpenTab(url, title, undefined, undefined, location);
  }

  it('归属本宿主的标签被移出屏幕并缩到 1×1', () => {
    const tabId = openTab('https://owner.test', 'Owner', 'panel');
    hideTabWebViewOffscreen('panel', tabId, () => true);
    expect(setTabBounds).toHaveBeenCalledTimes(1);
    expect(setTabBounds).toHaveBeenCalledWith(tabId, HIDDEN_BOUNDS);
  });

  it('归属中心的标签由中心隐藏', () => {
    const tabId = openTab('https://owner.test', 'Owner', 'center');
    hideTabWebViewOffscreen('center', tabId, () => true);
    expect(setTabBounds).toHaveBeenCalledTimes(1);
    expect(setTabBounds).toHaveBeenCalledWith(tabId, HIDDEN_BOUNDS);
  });

  it('非归属宿主跳过隐藏（双向）', () => {
    const panelTabId = openTab('https://panel.test', 'Panel', 'panel');
    const centerTabId = openTab('https://center.test', 'Center', 'center');
    hideTabWebViewOffscreen('center', panelTabId, () => true);
    hideTabWebViewOffscreen('panel', centerTabId, () => true);
    expect(setTabBounds).not.toHaveBeenCalled();
  });

  it('已删除的标签（store 无快照）仍允许隐藏', () => {
    useAppStore.setState({ browserTabsById: {} });
    hideTabWebViewOffscreen('panel', 'tab-gone', () => true);
    hideTabWebViewOffscreen('center', 'tab-gone-2', () => true);
    expect(setTabBounds).toHaveBeenCalledTimes(2);
  });

  it('不在池中的标签不调用桥接', () => {
    const tabId = openTab('https://out.test', 'Out', 'panel');
    hideTabWebViewOffscreen('panel', tabId, () => false);
    expect(setTabBounds).not.toHaveBeenCalled();
  });
});

describe('面板→中心移动：最终 setTabBounds 为中心矩形（Tauri mock 集成）', () => {
  const setTabBounds = vi.fn(async (_tabId: string, _bounds: unknown) => undefined);

  beforeEach(() => {
    setTabBounds.mockClear();
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    (window as unknown as { digitalLife?: unknown }).digitalLife = {
      browser: { setTabBounds },
    };
    useAppStore.setState({
      browserTabs: [],
      browserTabsById: {},
      browserActiveTabId: '',
      centerTabs: [],
      centerActiveTabId: '',
      downloads: [],
    });
  });

  afterEach(() => {
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
    (window as unknown as { digitalLife?: unknown }).digitalLife = undefined;
  });

  function centerShow(
    tabId: string,
    rect: { x: number; y: number; width: number; height: number },
  ) {
    void window.digitalLife?.browser?.setTabBounds(tabId, rect);
  }

  it.each([['panel-first'], ['center-first']] as const)(
    '跑序 %s：面板隐藏被守卫跳过，中心显示胜出',
    (order) => {
      useAppStore.getState().browserOpenTab('https://move.test', 'Move');
      const tabId = useAppStore.getState().browserActiveTabId;
      // 面板→中心移动（store 先更新，effects 后跑 —— 与生产时序一致）。
      useAppStore.getState().centerShowBrowserTab(tabId);
      expect(useAppStore.getState().browserTabsById[tabId].location).toBe('center');

      const centerRect = { x: 300, y: 50, width: 700, height: 950 };
      if (order === 'panel-first') {
        hideTabWebViewOffscreen('panel', tabId, () => true);
        centerShow(tabId, centerRect);
      } else {
        centerShow(tabId, centerRect);
        hideTabWebViewOffscreen('panel', tabId, () => true);
      }

      expect(setTabBounds).toHaveBeenCalledTimes(1);
      expect(setTabBounds).toHaveBeenLastCalledWith(tabId, centerRect);
    },
  );

  it('中心→面板移动：中心隐藏被守卫跳过，面板显示胜出', () => {
    useAppStore.getState().browserOpenTab('https://back.test', 'Back');
    const tabId = useAppStore.getState().browserActiveTabId;
    useAppStore.getState().centerShowBrowserTab(tabId);
    const centerTab = useAppStore.getState().centerTabs.find((t) => t.refId === tabId)!;
    useAppStore.getState().centerReturnToPanel(centerTab.id);
    expect(useAppStore.getState().browserTabsById[tabId].location).toBe('panel');

    const panelRect = { x: 1200, y: 50, width: 700, height: 950 };
    // 中心隐藏尝试（守卫跳过）→ 面板显示。
    hideTabWebViewOffscreen('center', tabId, () => true);
    void window.digitalLife?.browser?.setTabBounds(tabId, panelRect);

    expect(setTabBounds).toHaveBeenCalledTimes(1);
    expect(setTabBounds).toHaveBeenLastCalledWith(tabId, panelRect);
  });
});

describe('useWebViewLifecycle about:blank 隐藏归属守卫（E1 回归）', () => {
  const setTabBounds = vi.fn(async (_tabId: string, _bounds: unknown) => undefined);

  beforeEach(() => {
    setTabBounds.mockClear();
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    (window as unknown as { digitalLife?: unknown }).digitalLife = {
      browser: { setTabBounds },
    };
    useAppStore.setState({
      browserTabs: [],
      browserTabsById: {},
      browserActiveTabId: '',
      centerTabs: [],
      centerActiveTabId: '',
      downloads: [],
    });
  });

  afterEach(() => {
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
    (window as unknown as { digitalLife?: unknown }).digitalLife = undefined;
  });

  function renderAboutBlank(hostId: 'panel' | 'center', activeTab: BrowserTabState) {
    const webViewActiveRef = createRef<boolean>() as MutableRefObject<boolean>;
    webViewActiveRef.current = false;
    const overlayActiveRef = createRef<boolean>() as MutableRefObject<boolean>;
    overlayActiveRef.current = false;
    return renderHook(() =>
      useWebViewLifecycle({
        hostId,
        activeTab,
        webViewDisabled: false,
        isTabInPool: () => true,
        createWebViewForTab: vi.fn().mockResolvedValue(null),
        activateTabInPool: vi.fn().mockResolvedValue(undefined),
        webViewActiveRef,
        overlayActiveRef,
        updateWebViewBounds: vi.fn(),
      }),
    );
  }

  it('面板不隐藏 about:blank 标签（标签已归属中心）', () => {
    const tabId = useAppStore
      .getState()
      .browserOpenTab('about:blank', 'Blank', undefined, undefined, 'center');
    const current = useAppStore.getState().browserTabsById[tabId];
    renderAboutBlank('panel', { ...current, url: 'about:blank' });
    expect(setTabBounds).not.toHaveBeenCalled();
  });

  it('面板隐藏归属本面板的 about:blank 标签', () => {
    const tabId = useAppStore.getState().browserOpenTab('about:blank', 'Blank');
    const current = useAppStore.getState().browserTabsById[tabId];
    renderAboutBlank('panel', { ...current, url: 'about:blank' });
    expect(setTabBounds).toHaveBeenCalledWith(tabId, HIDDEN_BOUNDS);
  });
});
