import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest';
import { createStore } from 'zustand';
import { useAppStore } from '@stores/slicedStore';
import { createPluginActions } from '../pluginActions';
import type { PluginSummary } from '../../../../shared/ipc/plugin';
import { pluginsZh } from '../../../i18n/zh-CN/plugins';

/** pluginActions 依赖的最小 store 表面；只用真实实现覆盖被测的 uninstallPlugin。 */
interface PluginTestStore {
  plugins: PluginSummary[];
  pluginsLoading: boolean;
  errorToasts: { code: string; detail: string; scope?: string }[];
  reportError: (code: string, detail: string, scope?: string) => string;
  clearErrorToasts: (scope?: string) => void;
  refreshPlugins: () => Promise<void>;
  refreshBuiltinPlugins: () => Promise<void>;
  refreshPluginLists: () => Promise<void>;
  pluginBuiltins?: unknown[];
  uninstallPlugin: ReturnType<typeof createPluginActions>['uninstallPlugin'];
  restorePlugin: ReturnType<typeof createPluginActions>['restorePlugin'];
  clearPluginData: ReturnType<typeof createPluginActions>['clearPluginData'];
}

function pluginFixture(overrides: Partial<PluginSummary> = {}): PluginSummary {
  return {
    id: 'dev.example.demo',
    name: '演示插件',
    version: '1.0.0',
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
    refreshBuiltinPlugins: vi.fn(async () => {}),
    refreshPluginLists: vi.fn(async () => {
      set({ plugins: [], pluginBuiltins: [] });
    }),
    uninstallPlugin: createPluginActions(set as never, get as never).uninstallPlugin,
    restorePlugin: createPluginActions(set as never, get as never).restorePlugin,
    clearPluginData: createPluginActions(set as never, get as never).clearPluginData,
  }));
}

const uninstallMock = vi.fn();
/** 工具栏可见性走完整 store（涉及持久化写盘通道），激活同步同理。 */
const toggleActivationMock = vi.fn();

beforeEach(() => {
  uninstallMock.mockReset();
  toggleActivationMock.mockReset();
  Object.assign(window, {
    digitalLife: { plugin: { uninstall: uninstallMock, toggleActivation: toggleActivationMock } },
  });
  // 每个用例从干净状态开始：可见性与激活表都是可写字段。
  useAppStore.setState({ pluginToolbarVisible: {}, pluginTabActivation: {} });
});

afterEach(() => {
  Reflect.deleteProperty(window, 'digitalLife');
});

describe('toolbar visibility', () => {
  it('persists one host at a time without touching the other', () => {
    useAppStore.getState().setPluginToolbarVisible('dev.example.demo', 'center', true);

    const visible = useAppStore.getState().pluginToolbarVisible['dev.example.demo'];
    expect(visible.center).toBe(true);
    expect(visible.panel ?? false).toBe(false);
  });
});

describe('tab activation', () => {
  it('overwrites the tab list from the bridge report', async () => {
    // 预置一条陈旧条目：若实现是「追加」而非「覆盖」，它会残留在结果里。
    useAppStore.setState({ pluginTabActivation: { 'tab-1': ['p.old'] } });
    toggleActivationMock.mockResolvedValueOnce({
      ok: true,
      data: { tabId: 'tab-1', pluginId: 'p.a', active: true, plugins: ['p.a'] },
    });

    await useAppStore.getState().togglePluginTabActivation('p.a', 'tab-1');

    expect(useAppStore.getState().pluginTabActivation['tab-1']).toEqual(['p.a']);
    // 追加实现会得到 ['p.old', 'p.a']，这条断言必须排除它。
    expect(useAppStore.getState().pluginTabActivation['tab-1']).not.toContain('p.old');
  });

  it('leaves other tabs untouched', async () => {
    toggleActivationMock.mockResolvedValueOnce({
      ok: true,
      data: { tabId: 'tab-1', pluginId: 'p.a', active: true, plugins: ['p.a'] },
    });
    await useAppStore.getState().togglePluginTabActivation('p.a', 'tab-1');
    toggleActivationMock.mockResolvedValueOnce({
      ok: true,
      data: { tabId: 'tab-2', pluginId: 'p.a', active: true, plugins: ['p.a'] },
    });

    await useAppStore.getState().togglePluginTabActivation('p.a', 'tab-2');

    expect(useAppStore.getState().pluginTabActivation['tab-1']).toEqual(['p.a']);
    expect(useAppStore.getState().pluginTabActivation['tab-2']).toEqual(['p.a']);
  });

  it('captures the error without throwing when the bridge is NOT_SUPPORTED (browser mode)', async () => {
    useAppStore.setState({ errorToasts: [] });
    const language = vi.spyOn(navigator, 'language', 'get').mockReturnValue('zh-CN');
    toggleActivationMock.mockResolvedValueOnce({
      ok: false,
      error: { code: 'NOT_SUPPORTED', message: '浏览器模式不支持插件激活' },
    });

    const result = await useAppStore.getState().togglePluginTabActivation('p.a', 'tab-3');
    language.mockRestore();

    expect(result.ok).toBe(false);
    expect(useAppStore.getState().pluginTabActivation['tab-3']).toBeUndefined();
    // NOT_SUPPORTED 的技术诊断必须换成可操作的提示，而不是原样进错误卡。
    const toast = useAppStore.getState().errorToasts.find((t) => t.scope === 'plugin');
    expect(toast?.detail).toBe(pluginsZh.pluginUnavailableNotSupportedInBrowser);
  });

  it('drops a closed tab entry', () => {
    useAppStore.setState({ pluginTabActivation: { 'tab-9': ['p.a'], 'tab-10': ['p.b'] } });

    useAppStore.getState().pruneTabActivation('tab-9');

    expect(useAppStore.getState().pluginTabActivation['tab-9']).toBeUndefined();
    // 其余标签的条目必须原样保留（否则挂起一个标签会连带清空别的标签）。
    expect(useAppStore.getState().pluginTabActivation['tab-10']).toEqual(['p.b']);
  });
});

describe('refreshPluginLists', () => {
  it('writes both lists in a single set (no intermediate empty tree)', async () => {
    // 用真实 store 与真实 bridge mock：验证「只 set 一次」这一契约本身。
    const listMock = vi.fn(async () => ({ ok: true as const, data: [] }));
    const builtinMock = vi.fn(async () => ({ ok: true as const, data: [] }));
    Object.assign(window, {
      digitalLife: { plugin: { list: listMock, listBuiltin: builtinMock } },
    });

    const writes: string[] = [];
    let prevPlugins = useAppStore.getState().plugins;
    let prevBuiltins = useAppStore.getState().pluginBuiltins;
    const unsubscribe = useAppStore.subscribe((state) => {
      // 只统计「列表字段被替换」的写入：clearError 清空陈旧报错也会 set 一次，
      // 但那次不改列表引用，与闪烁无关。
      if (state.plugins !== prevPlugins || state.pluginBuiltins !== prevBuiltins) {
        writes.push(`${state.plugins.length}:${state.pluginBuiltins.length}`);
        prevPlugins = state.plugins;
        prevBuiltins = state.pluginBuiltins;
      }
    });

    await useAppStore.getState().refreshPluginLists();
    unsubscribe();

    expect(listMock).toHaveBeenCalledTimes(1);
    expect(builtinMock).toHaveBeenCalledTimes(1);
    // 中间不应出现「plugins 先换、builtins 后换」的两次列表写入。
    expect(writes.length).toBe(1);
  });

  it('keeps the other list when only one side fails', async () => {
    // 单边失败只更新成功那份：失败侧保持上一份引用，不能误清空。
    const listMock = vi.fn(async () => ({
      ok: false as const,
      error: { code: 'STORAGE', message: '登记表读取失败' },
    }));
    const builtinMock = vi.fn(async () => ({
      ok: true as const,
      data: [
        {
          id: 'adlo.builtin.translate',
          name: '翻译',
          version: '0.1.0',
          installed: false,
          dismissed: true,
        },
      ],
    }));
    Object.assign(window, {
      digitalLife: { plugin: { list: listMock, listBuiltin: builtinMock } },
    });

    const pluginsBefore = useAppStore.getState().plugins;
    await useAppStore.getState().refreshPluginLists();

    expect(useAppStore.getState().plugins).toBe(pluginsBefore);
    expect(useAppStore.getState().pluginBuiltins).toHaveLength(1);
    expect(useAppStore.getState().errorToasts.length).toBeGreaterThan(0);
  });

  it('keeps both lists untouched when both sides fail', async () => {
    const fail = { ok: false as const, error: { code: 'STORAGE', message: '读取失败' } };
    const listMock = vi.fn(async () => fail);
    const builtinMock = vi.fn(async () => fail);
    Object.assign(window, {
      digitalLife: { plugin: { list: listMock, listBuiltin: builtinMock } },
    });

    const pluginsBefore = useAppStore.getState().plugins;
    const builtinsBefore = useAppStore.getState().pluginBuiltins;
    await useAppStore.getState().refreshPluginLists();

    expect(useAppStore.getState().plugins).toBe(pluginsBefore);
    expect(useAppStore.getState().pluginBuiltins).toBe(builtinsBefore);
  });

  it('ignores a stale refreshPlugins response that lands after the merge', async () => {
    // 代际守卫：较早发出的 list 晚到，不能把旧插件行写回（否则与墓碑并存）。
    let resolveEarly: ((value: unknown) => void) | undefined;
    let call = 0;
    const listMock = vi.fn(() => {
      call += 1;
      if (call === 1) {
        // 第一次（旧的）刷新：挂起，稍后才回包
        return new Promise((resolve) => {
          resolveEarly = resolve;
        });
      }
      // 第二次（合并刷新）：立即返回最新空表
      return Promise.resolve({ ok: true as const, data: [] });
    });
    const builtinMock = vi.fn(async () => ({ ok: true as const, data: [] }));
    Object.assign(window, {
      digitalLife: { plugin: { list: listMock, listBuiltin: builtinMock } },
    });

    // 1) 发起一次「刷新」（慢响应，还没落定）
    const staleRefresh = useAppStore.getState().refreshPlugins();
    // 2) 期间发起合并刷新，它是更新的一次请求
    await useAppStore.getState().refreshPluginLists();
    // 3) 慢响应此刻才回来，带着旧插件行
    resolveEarly?.({ ok: true, data: [pluginFixture({ id: 'ghost.plugin', name: '幽灵插件' })] });
    await staleRefresh;

    // 旧响应必须被丢弃：列表里不出现幽灵插件。
    expect(useAppStore.getState().plugins.some((p) => p.id === 'ghost.plugin')).toBe(false);
    // 且不能把 loading 留在 true（否则首屏加载行不消失）。
    expect(useAppStore.getState().pluginsLoading).toBe(false);
  });

  it('ignores a stale merged-refresh response that lands after a newer single-channel refresh', async () => {
    // 反方向代际守卫：较早发出的**合并刷新**晚于更新的单频道请求落地时，两个频道
    // 都必须丢弃旧结果。删掉 `refreshPluginLists` 里的两处 `delete patch.*` 会变红。
    let resolveMergedList: ((value: unknown) => void) | undefined;
    let resolveMergedBuiltin: ((value: unknown) => void) | undefined;
    let listCall = 0;
    let builtinCall = 0;
    const listMock = vi.fn(() => {
      listCall += 1;
      if (listCall === 1) {
        return new Promise((resolve) => {
          resolveMergedList = resolve;
        });
      }
      return Promise.resolve({ ok: true as const, data: [] });
    });
    const builtinMock = vi.fn(() => {
      builtinCall += 1;
      if (builtinCall === 1) {
        return new Promise((resolve) => {
          resolveMergedBuiltin = resolve;
        });
      }
      return Promise.resolve({ ok: true as const, data: [] });
    });
    Object.assign(window, {
      digitalLife: { plugin: { list: listMock, listBuiltin: builtinMock } },
    });

    // 1) 先发起合并刷新（两个请求都挂起）
    const staleMerged = useAppStore.getState().refreshPluginLists();
    // 2) 期间更新的单频道请求落地，抢在两个频道上写入新值
    await useAppStore.getState().refreshPlugins();
    await useAppStore.getState().refreshBuiltinPlugins();
    // 3) 旧合并响应此刻才回来，携带过时的「幽灵插件 + 已复活墓碑」
    resolveMergedList?.({
      ok: true,
      data: [pluginFixture({ id: 'ghost.plugin', name: '幽灵插件' })],
    });
    resolveMergedBuiltin?.({
      ok: true,
      data: [
        {
          id: 'adlo.builtin.translate',
          name: '翻译',
          version: '0.1.0',
          installed: false,
          dismissed: true,
        },
      ],
    });
    await staleMerged;

    // 两个频道都不能被过时的合并结果覆盖。
    expect(useAppStore.getState().plugins.some((p) => p.id === 'ghost.plugin')).toBe(false);
    expect(useAppStore.getState().pluginBuiltins).toHaveLength(0);
  });
});

describe('restorePlugin', () => {
  it('refreshes both lists in one merged write after a successful restore', async () => {
    const restoreMock = vi.fn(async () => ({ ok: true as const, data: pluginFixture() }));
    const listMock = vi.fn(async () => ({ ok: true as const, data: [pluginFixture()] }));
    const builtinMock = vi.fn(async () => ({ ok: true as const, data: [] }));
    Object.assign(window, {
      digitalLife: { plugin: { restore: restoreMock, list: listMock, listBuiltin: builtinMock } },
    });

    const store = makeStore();
    const result = await store.getState().restorePlugin('dev.example.demo');

    expect(result.ok).toBe(true);
    // 与卸载同源：一次合并写入，绝不回退成分两次顺序刷新（那是闪烁的根因）。
    expect(store.getState().refreshPluginLists).toHaveBeenCalledTimes(1);
    expect(store.getState().refreshPlugins).not.toHaveBeenCalled();
    expect(store.getState().refreshBuiltinPlugins).not.toHaveBeenCalled();
  });

  it('does not refresh when the bridge rejects', async () => {
    const restoreMock = vi.fn(async () => ({
      ok: false as const,
      error: { code: 'NOT_FOUND', message: '插件不存在' },
    }));
    Object.assign(window, { digitalLife: { plugin: { restore: restoreMock } } });

    const store = makeStore();
    const result = await store.getState().restorePlugin('dev.example.demo');

    expect(result.ok).toBe(false);
    expect(store.getState().refreshPluginLists).not.toHaveBeenCalled();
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
  it('refreshes both lists in one write after a successful uninstall', async () => {
    uninstallMock.mockResolvedValueOnce({ ok: true, data: null });
    const store = makeStore();

    const result = await store.getState().uninstallPlugin('dev.example.demo');

    expect(result).toEqual({ ok: true, data: null });
    expect(uninstallMock).toHaveBeenCalledWith('dev.example.demo');
    // 一次合并写入：分两次顺序 set 会露出「空树 / 同名两行」的中间帧（左侧树闪烁）。
    expect(store.getState().refreshPluginLists).toHaveBeenCalledTimes(1);
    expect(store.getState().refreshPlugins).not.toHaveBeenCalled();
    expect(store.getState().refreshBuiltinPlugins).not.toHaveBeenCalled();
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
    expect(store.getState().refreshPluginLists).not.toHaveBeenCalled();
    expect(store.getState().errorToasts).toHaveLength(1);
    expect(store.getState().errorToasts[0].scope).toBe('plugin');
  });
});
