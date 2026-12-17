import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useAppStore } from '@stores/slicedStore';

const originalBrowserOpenTab = useAppStore.getState().browserOpenTab;
const originalCenterShowBrowserTab = useAppStore.getState().centerShowBrowserTab;
const originalNavigateRightTool = useAppStore.getState().navigateRightTool;

const reset = () =>
  useAppStore.setState({
    browserTabs: [],
    browserTabsById: {},
    browserActiveTabId: '',
    browserBookmarkFolders: [],
    browserBookmarks: [],
    centerTabs: [],
    centerActiveTabId: '',
    activeRightTool: 'files',
    rightCollapsed: false,
    browserOpenTab: originalBrowserOpenTab,
    centerShowBrowserTab: originalCenterShowBrowserTab,
    navigateRightTool: originalNavigateRightTool,
  });

describe('openBrowserUrl', () => {
  beforeEach(reset);

  it('creates a center tab, shows it in the center, and leaves panel state alone', () => {
    const panelActiveId = useAppStore.getState().browserOpenTab('https://panel.test', 'Panel');
    useAppStore.setState({
      activeRightTool: 'files',
      browserBookmarkFolders: [{ id: 'f-1', name: 'Folder', createdAt: 0, entries: [] }],
    });

    const id = useAppStore.getState().openBrowserUrl({
      url: 'https://center.test',
      title: 'Center',
      workspaceId: 'ws-1',
      folderId: 'f-1',
      location: 'center',
    });

    const state = useAppStore.getState();
    expect(id).toBeTruthy();
    expect(state.browserTabsById[id]).toMatchObject({
      url: 'https://center.test',
      title: 'Center',
      workspaceId: 'ws-1',
      location: 'center',
    });
    const centerTab = state.centerTabs.find((tab) => tab.kind === 'browser' && tab.refId === id);
    expect(centerTab).toBeTruthy();
    expect(state.centerActiveTabId).toBe(centerTab?.id);
    expect(state.browserActiveTabId).toBe(panelActiveId);
    expect(state.activeRightTool).toBe('files');
    expect(state.browserBookmarkFolders.find((f) => f.id === 'f-1')?.entries?.[0]).toMatchObject({
      url: 'https://center.test',
      title: 'Center',
    });
  });

  it('creates a panel tab and switches the right tool to the browser panel', () => {
    useAppStore.setState({ activeRightTool: 'files' });

    const id = useAppStore.getState().openBrowserUrl({
      url: 'https://panel.test',
      title: 'Panel',
      location: 'panel',
    });

    const state = useAppStore.getState();
    expect(id).toBeTruthy();
    expect(state.browserTabsById[id]).toMatchObject({ url: 'https://panel.test', title: 'Panel' });
    expect(state.browserTabsById[id].location).toBeUndefined();
    expect(state.browserActiveTabId).toBe(id);
    expect(state.activeRightTool).toBe('browser');
    expect(state.centerTabs).toHaveLength(0);
  });

  it('defaults to the browser panel when location is omitted', () => {
    useAppStore.setState({ activeRightTool: 'files' });

    const id = useAppStore.getState().openBrowserUrl({ url: 'https://default.test' });

    const state = useAppStore.getState();
    expect(id).toBeTruthy();
    expect(state.browserTabsById[id].url).toBe('https://default.test');
    expect(state.browserActiveTabId).toBe(id);
    expect(state.activeRightTool).toBe('browser');
    expect(state.centerTabs).toHaveLength(0);
  });

  it('still routes a blank url request', () => {
    useAppStore.setState({ activeRightTool: 'files' });

    const id = useAppStore.getState().openBrowserUrl({ location: 'center' });

    const state = useAppStore.getState();
    expect(id).toBeTruthy();
    expect(state.browserTabsById[id].url).toBe('');
    expect(state.centerTabs.some((tab) => tab.kind === 'browser' && tab.refId === id)).toBe(true);
    expect(state.activeRightTool).toBe('files');
  });

  it('does not show a center tab when no tab id was created', () => {
    useAppStore.setState({
      browserOpenTab: vi.fn(() => ''),
      centerShowBrowserTab: vi.fn(),
      navigateRightTool: vi.fn(),
    });

    const id = useAppStore.getState().openBrowserUrl({ url: 'https://x.test', location: 'center' });

    const state = useAppStore.getState();
    expect(id).toBe('');
    expect(state.browserOpenTab).toHaveBeenCalledWith(
      'https://x.test',
      undefined,
      undefined,
      undefined,
      'center',
    );
    expect(state.centerShowBrowserTab).not.toHaveBeenCalled();
    expect(state.navigateRightTool).not.toHaveBeenCalled();
  });

  it('switches to the browser panel even when no tab id was returned', () => {
    const navigateRightTool = vi.fn();
    useAppStore.setState({
      browserOpenTab: vi.fn(() => ''),
      navigateRightTool,
    });

    const id = useAppStore.getState().openBrowserUrl({ url: 'https://x.test', location: 'panel' });

    expect(id).toBe('');
    expect(navigateRightTool).toHaveBeenCalledWith('browser');
  });
});
