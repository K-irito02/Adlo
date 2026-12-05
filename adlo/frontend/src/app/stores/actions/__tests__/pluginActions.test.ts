import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest';
import { createStore } from 'zustand';
import { createPluginActions } from '../pluginActions';
import type { PluginSummary } from '../../../../shared/ipc/plugin';

/** pluginActions 依赖的最小 store 表面；只用真实实现覆盖被测的 uninstallPlugin。 */
interface PluginTestStore {
  plugins: PluginSummary[];
  pluginsLoading: boolean;
  errorToasts: { code: string; detail: string; scope?: string }[];
  reportError: (code: string, detail: string, scope?: string) => string;
  clearErrorToasts: (scope?: string) => void;
  refreshPlugins: () => Promise<void>;
  uninstallPlugin: ReturnType<typeof createPluginActions>['uninstallPlugin'];
  reconsentPlugin: ReturnType<typeof createPluginActions>['reconsentPlugin'];
  clearPluginData: ReturnType<typeof createPluginActions>['clearPluginData'];
}

function pluginFixture(overrides: Partial<PluginSummary> = {}): PluginSummary {
  return {
    id: 'dev.example.demo',
    name: '演示插件',
    version: '1.0.0',
    domain: 'browser',
    status: 'disabled',
    consented: false,
    builtin: false,
    grants: [],
    capabilities: ['panel.ui'],
    origins: [],
    panelEntry: 'panel/index.html',
    icon: null,
    installDir: 'C:/plugins/dev.example.demo',
    installedAt: '2026-12-03T00:00:00Z',
    ...overrides,
  };
}

/** 只装配被测动作；列表刷新与错误入队用最小真实实现（不触达其他域）。 */
function makeStore() {
  return createStore<PluginTestStore>()((set, get) => ({
    plugins: [pluginFixture()],
    pluginsLoading: false,
    errorToasts: [],
    reportError: (code, detail, scope) => {
      set({ errorToasts: [...get().errorToasts, { code, detail, scope }] });
      return 'toast-id';
    },
    clearErrorToasts: (scope) =>
      set({ errorToasts: scope ? get().errorToasts.filter((t) => t.scope !== scope) : [] }),
    refreshPlugins: vi.fn(async () => {
      set({ plugins: [] });
    }),
    uninstallPlugin: createPluginActions(set as never, get as never).uninstallPlugin,
    reconsentPlugin: createPluginActions(set as never, get as never).reconsentPlugin,
    clearPluginData: createPluginActions(set as never, get as never).clearPluginData,
  }));
}

const uninstallMock = vi.fn();

beforeEach(() => {
  uninstallMock.mockReset();
  Object.assign(window, { digitalLife: { plugin: { uninstall: uninstallMock } } });
});

afterEach(() => {
  Reflect.deleteProperty(window, 'digitalLife');
});

describe('reconsentPlugin', () => {
  const reconsentMock = vi.fn();

  beforeEach(() => {
    reconsentMock.mockReset();
    Object.assign(window, { digitalLife: { plugin: { reconsent: reconsentMock } } });
  });

  afterEach(() => {
    Reflect.deleteProperty(window, 'digitalLife');
  });

  it('refreshes the list after a successful re-consent reset', async () => {
    reconsentMock.mockResolvedValueOnce({ ok: true, data: pluginFixture({ status: 'disabled' }) });
    const store = makeStore();

    const result = await store.getState().reconsentPlugin('dev.example.demo');

    expect(result.ok).toBe(true);
    expect(reconsentMock).toHaveBeenCalledWith('dev.example.demo');
    expect(store.getState().refreshPlugins).toHaveBeenCalledTimes(1);
  });

  it('captures the error and does not refresh when the bridge rejects', async () => {
    reconsentMock.mockResolvedValueOnce({
      ok: false,
      error: { code: 'NOT_FOUND', message: '插件不存在' },
    });
    const store = makeStore();

    const result = await store.getState().reconsentPlugin('dev.example.demo');

    expect(result.ok).toBe(false);
    expect(store.getState().refreshPlugins).not.toHaveBeenCalled();
    expect(store.getState().errorToasts).toHaveLength(1);
  });
});

describe('clearPluginData', () => {
  const clearMock = vi.fn();

  beforeEach(() => {
    clearMock.mockReset();
    Object.assign(window, { digitalLife: { plugin: { clearStorage: clearMock } } });
  });

  afterEach(() => {
    Reflect.deleteProperty(window, 'digitalLife');
  });

  it('reports the number of removed keys and does not refresh the list', async () => {
    clearMock.mockResolvedValueOnce({ ok: true, data: 3 });
    const store = makeStore();

    const result = await store.getState().clearPluginData('dev.example.demo');

    expect(result).toEqual({ ok: true, data: 3 });
    expect(clearMock).toHaveBeenCalledWith('dev.example.demo');
    // 清空数据不动登记表，没有必要刷新列表。
    expect(store.getState().refreshPlugins).not.toHaveBeenCalled();
  });

  it('captures the error when the bridge rejects', async () => {
    clearMock.mockResolvedValueOnce({
      ok: false,
      error: { code: 'NOT_FOUND', message: '插件不存在' },
    });
    const store = makeStore();

    const result = await store.getState().clearPluginData('dev.example.demo');

    expect(result.ok).toBe(false);
    expect(store.getState().errorToasts).toHaveLength(1);
    expect(store.getState().errorToasts[0].scope).toBe('plugin');
  });
});

describe('uninstallPlugin', () => {
  it('refreshes the list after a successful uninstall', async () => {
    uninstallMock.mockResolvedValueOnce({ ok: true, data: null });
    const store = makeStore();

    const result = await store.getState().uninstallPlugin('dev.example.demo');

    expect(result).toEqual({ ok: true, data: null });
    expect(uninstallMock).toHaveBeenCalledWith('dev.example.demo');
    expect(store.getState().refreshPlugins).toHaveBeenCalledTimes(1);
    expect(store.getState().plugins).toEqual([]);
  });

  it('captures the error and does not refresh when the bridge rejects', async () => {
    uninstallMock.mockResolvedValueOnce({
      ok: false,
      error: { code: 'NOT_FOUND', message: '插件不存在' },
    });
    const store = makeStore();

    const result = await store.getState().uninstallPlugin('dev.example.demo');

    expect(result.ok).toBe(false);
    expect(store.getState().refreshPlugins).not.toHaveBeenCalled();
    expect(store.getState().errorToasts).toHaveLength(1);
    expect(store.getState().errorToasts[0].scope).toBe('plugin');
  });
});
