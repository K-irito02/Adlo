import { describe, it, expect, beforeEach, vi } from 'vitest';
import { renderHook, act } from '@testing-library/react';
import { useOpenInCenterAction } from '../useOpenInCenterAction';
import { useAppStore } from '@stores/slicedStore';

const realOpenBrowserUrl = useAppStore.getState().openBrowserUrl;

describe('openUrlInCenter', () => {
  beforeEach(() =>
    useAppStore.setState({
      browserTabs: [],
      browserTabsById: {},
      browserActiveTabId: '',
      centerTabs: [],
      centerActiveTabId: '',
    }),
  );
  it('以该 URL 新建中心浏览器标签', () => {
    const { result } = renderHook(() => useOpenInCenterAction());
    act(() => result.current.openUrlInCenter('https://x.test', 'X'));
    const s = useAppStore.getState();
    expect(s.centerTabs.some((t) => t.kind === 'browser')).toBe(true);
    expect(s.browserActiveTabId).not.toBe(s.centerTabs.find((t) => t.kind === 'browser')?.refId);
  });

  it('新建中心浏览器标签时保持已有面板活动标签', () => {
    const panel1 = useAppStore.getState().browserOpenTab('https://one.test', 'One');
    useAppStore.getState().browserOpenTab('https://two.test', 'Two');
    useAppStore.getState().browserSelectTab(panel1);
    expect(useAppStore.getState().browserActiveTabId).toBe(panel1);

    const { result } = renderHook(() => useOpenInCenterAction());
    act(() => result.current.openUrlInCenter('https://x.test', 'X'));

    const s = useAppStore.getState();
    expect(s.browserActiveTabId).toBe(panel1);
    const centerBrowserTab = s.centerTabs.find((t) => t.kind === 'browser');
    expect(centerBrowserTab).toBeTruthy();
    const created = s.browserTabsById[centerBrowserTab?.refId ?? ''];
    expect(created?.location).toBe('center');
    expect(created?.url).toBe('https://x.test');
  });

  it('routes the request through the shared openBrowserUrl helper', () => {
    const openBrowserUrl = vi.fn(() => 'browser-x');
    useAppStore.setState({ openBrowserUrl } as never);
    try {
      const { result } = renderHook(() => useOpenInCenterAction());
      act(() => result.current.openUrlInCenter('https://x.test', 'X', 'ws-1'));
      expect(openBrowserUrl).toHaveBeenCalledWith({
        url: 'https://x.test',
        title: 'X',
        workspaceId: 'ws-1',
        location: 'center',
      });
    } finally {
      useAppStore.setState({ openBrowserUrl: realOpenBrowserUrl } as never);
    }
  });
});
