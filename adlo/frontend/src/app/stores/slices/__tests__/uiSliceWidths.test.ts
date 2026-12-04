import { describe, it, expect, beforeEach, afterEach } from 'vitest';
import { createUIWidthSlice } from '../uiSliceWidths';
import type { UIWidthSlice } from '../uiSliceWidths';
import { persistField } from '@stores/persisted/apply';
import { hydrateAll, resetHydrationForTest } from '@stores/persisted/hydrate';
import { flushCrossSliceWrites } from '@stores/storageHelpers';
import {
  DEFAULT_LEFT_PANEL_WIDTH,
  LEFT_PANEL_WIDTH_MIN,
  LEFT_PANEL_WIDTH_MAX,
  FILES_NAVIGATOR_WIDTH_MIN,
  FILES_NAVIGATOR_WIDTH_MAX,
  DEFAULT_FILES_NAVIGATOR_WIDTH,
  CHANGES_NAVIGATOR_WIDTH_MIN,
  DEFAULT_CHANGES_NAVIGATOR_WIDTH,
  DEFAULT_BROWSER_NAVIGATOR_WIDTH,
  BROWSER_NAVIGATOR_WIDTH_MIN,
  BROWSER_NAVIGATOR_WIDTH_MAX,
  PLUGINS_NAVIGATOR_WIDTH_MIN,
  PLUGINS_NAVIGATOR_WIDTH_MAX,
  DEFAULT_PLUGINS_NAVIGATOR_WIDTH,
  SETTINGS_NAVIGATOR_WIDTH_MIN,
  DEFAULT_SETTINGS_NAVIGATOR_WIDTH,
} from '../uiSliceTypes';
import {
  DEFAULT_TERMINAL_NAVIGATOR_WIDTH,
  TERMINAL_NAVIGATOR_WIDTH_MIN,
} from '../terminalSliceTypes';

function createSlice() {
  let state: Record<string, unknown> = {};
  const get = () => state;
  const set = (partial: unknown) => {
    if (typeof partial === 'function') {
      const next = (partial as (s: Record<string, unknown>) => Record<string, unknown>)(state);
      state = { ...state, ...next };
    } else {
      state = { ...state, ...(partial as Record<string, unknown>) };
    }
  };
  const slice = createUIWidthSlice(set as never, get as never);
  state = { ...slice };
  // 每次经 get() 读新鲜状态：setter 经 set() 更新 backing state，快照对象本身不会变。
  return { current: () => get() as unknown as UIWidthSlice };
}

describe('uiSliceWidths leftbarWidth persistence', () => {
  beforeEach(() => {
    window.localStorage.clear();
    resetHydrationForTest();
  });

  afterEach(() => {
    window.localStorage.clear();
  });

  it('defaults to DEFAULT_LEFT_PANEL_WIDTH before hydration', () => {
    expect(createSlice().current().leftbarWidth).toBe(DEFAULT_LEFT_PANEL_WIDTH);
  });

  it('restores a stored width within bounds via registry hydration', () => {
    persistField('adl:ui.leftPanelWidth', 240);
    flushCrossSliceWrites();
    resetHydrationForTest();
    expect(hydrateAll().patch.leftbarWidth).toBe(240);
  });

  it('clamps an out-of-range persisted width on hydration', () => {
    localStorage.setItem('adl:ui.leftPanelWidth', '9999');
    expect(hydrateAll().patch.leftbarWidth).toBe(LEFT_PANEL_WIDTH_MAX);
    resetHydrationForTest();
    localStorage.setItem('adl:ui.leftPanelWidth', '1');
    expect(hydrateAll().patch.leftbarWidth).toBe(LEFT_PANEL_WIDTH_MIN);
  });

  it('setLeftbarWidth writes the value through to the registry key', () => {
    const { current } = createSlice();
    current().setLeftbarWidth(200);
    flushCrossSliceWrites();
    resetHydrationForTest();
    expect(hydrateAll().patch.leftbarWidth).toBe(200);
  });

  it('clamps an out-of-range argument in the store state and persists the clamped value', () => {
    const { current } = createSlice();

    current().setLeftbarWidth(9999);
    expect(current().leftbarWidth).toBe(LEFT_PANEL_WIDTH_MAX);

    current().setLeftbarWidth(1);
    expect(current().leftbarWidth).toBe(LEFT_PANEL_WIDTH_MIN);

    flushCrossSliceWrites();
    expect(JSON.parse(localStorage.getItem('adl:ui.leftPanelWidth') as string)).toBe(
      LEFT_PANEL_WIDTH_MIN,
    );
  });

  it('clamps an out-of-range files navigator width in the store state and persists it clamped', () => {
    const { current } = createSlice();

    current().setFilesNavigatorWidth(FILES_NAVIGATOR_WIDTH_MAX + 1000);
    expect(current().filesNavigatorWidth).toBe(FILES_NAVIGATOR_WIDTH_MAX);

    current().setFilesNavigatorWidth(FILES_NAVIGATOR_WIDTH_MIN - 1000);
    expect(current().filesNavigatorWidth).toBe(FILES_NAVIGATOR_WIDTH_MIN);

    flushCrossSliceWrites();
    expect(JSON.parse(localStorage.getItem('adl:files.navigatorWidth') as string)).toBe(
      FILES_NAVIGATOR_WIDTH_MIN,
    );
  });

  it('defaults browserNavigatorWidth to DEFAULT_BROWSER_NAVIGATOR_WIDTH (single owner, T19)', () => {
    expect(createSlice().current().browserNavigatorWidth).toBe(DEFAULT_BROWSER_NAVIGATOR_WIDTH);
  });

  it('五个面板导航器默认宽度统一为各自最小值（首次安装）', () => {
    expect(DEFAULT_FILES_NAVIGATOR_WIDTH).toBe(FILES_NAVIGATOR_WIDTH_MIN);
    expect(DEFAULT_CHANGES_NAVIGATOR_WIDTH).toBe(CHANGES_NAVIGATOR_WIDTH_MIN);
    expect(DEFAULT_BROWSER_NAVIGATOR_WIDTH).toBe(BROWSER_NAVIGATOR_WIDTH_MIN);
    expect(DEFAULT_PLUGINS_NAVIGATOR_WIDTH).toBe(PLUGINS_NAVIGATOR_WIDTH_MIN);
    expect(DEFAULT_TERMINAL_NAVIGATOR_WIDTH).toBe(TERMINAL_NAVIGATOR_WIDTH_MIN);
    expect(DEFAULT_SETTINGS_NAVIGATOR_WIDTH).toBe(SETTINGS_NAVIGATOR_WIDTH_MIN);
  });

  it('navigateRightTool sets the tool and expands a collapsed right panel', () => {
    const { current } = createSlice();
    current().setRightCollapsed(true);
    current().navigateRightTool('terminal');
    expect(current().activeRightTool).toBe('terminal');
    expect(current().rightCollapsed).toBe(false);
  });

  it('navigateRightTool keeps an expanded panel expanded', () => {
    const { current } = createSlice();
    current().setRightCollapsed(false);
    current().navigateRightTool('browser');
    expect(current().activeRightTool).toBe('browser');
    expect(current().rightCollapsed).toBe(false);
  });

  it('navigateRightTool re-selecting the same tool while collapsed still expands', () => {
    const { current } = createSlice();
    current().navigateRightTool('files');
    current().setRightCollapsed(true);
    current().navigateRightTool('files');
    expect(current().activeRightTool).toBe('files');
    expect(current().rightCollapsed).toBe(false);
  });

  it('clamps an out-of-range browser navigator width in the store state and persists it clamped', () => {
    const { current } = createSlice();

    current().setBrowserNavigatorWidth(0);
    expect(current().browserNavigatorWidth).toBe(BROWSER_NAVIGATOR_WIDTH_MIN);

    current().setBrowserNavigatorWidth(500);
    expect(current().browserNavigatorWidth).toBe(BROWSER_NAVIGATOR_WIDTH_MAX);

    current().setBrowserNavigatorWidth(200);
    expect(current().browserNavigatorWidth).toBe(200);

    flushCrossSliceWrites();
    expect(JSON.parse(localStorage.getItem('adl:browser.navigatorWidth') as string)).toBe(200);
  });

  it('clamps the plugins navigator width and persists it for restart', () => {
    const { current } = createSlice();
    expect(current().pluginsNavigatorWidth).toBe(DEFAULT_PLUGINS_NAVIGATOR_WIDTH);

    current().setPluginsNavigatorWidth(0);
    expect(current().pluginsNavigatorWidth).toBe(PLUGINS_NAVIGATOR_WIDTH_MIN);

    current().setPluginsNavigatorWidth(9999);
    expect(current().pluginsNavigatorWidth).toBe(PLUGINS_NAVIGATOR_WIDTH_MAX);

    current().setPluginsNavigatorWidth(240);
    expect(current().pluginsNavigatorWidth).toBe(240);

    flushCrossSliceWrites();
    expect(JSON.parse(localStorage.getItem('adl:plugins.navigatorWidth') as string)).toBe(240);
  });
});
