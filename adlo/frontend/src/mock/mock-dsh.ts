import type {
  DshBridge,
  DshVersionCatalog,
  DshVersionStatus,
  DshSourceStatus,
} from '../shared/ipc/dsh';
import {
  DSH_CATALOG_POLICY,
  localVersionStatus,
  parsePackumentCatalog,
  resolveVersionSource,
  resolveVersionStatus,
} from './harnessRules';

const MOCK_VERSION = '0.1.0-rc.8';
const MOCK_VERSION_PREV = '0.1.0-rc.7';
const MOCK_SYSTEM_PATH = '/usr/local/bin/dsh';

/** 静态离线目录夹具（按 Rust parse_catalog 同口径解析；next 标签滞后于桶首）。 */
const MOCK_CATALOG: DshVersionCatalog = parsePackumentCatalog(
  {
    'dist-tags': { latest: '0.2.0', next: '0.2.1-rc.1' },
    versions: {
      '0.2.0': {},
      '0.1.0': {},
      '0.2.1-rc.2': {},
      '0.2.1-rc.1': {},
    },
    time: {
      '0.2.0': '2026-09-29T09:56:27.000Z',
      '0.1.0': '2026-08-20T10:00:00.000Z',
      '0.2.1-rc.2': '2026-10-17T08:36:31.000Z',
    },
  },
  DSH_CATALOG_POLICY,
);

const localState: { currentSelected: string | null; installed: string[] } = {
  currentSelected: MOCK_VERSION,
  installed: [MOCK_VERSION, MOCK_VERSION_PREV],
};

const sourceStatus: DshSourceStatus = {
  system: { path: MOCK_SYSTEM_PATH, version: MOCK_VERSION_PREV },
  running: null,
  starting: false,
  versionSource: {
    mode: 'auto',
    effective: 'host',
    resolvedByMode: {
      auto: 'host',
      host: 'host',
      system: 'system',
    },
    hostVersion: MOCK_VERSION,
  },
  config: {
    npm_registry: 'https://registry.npmjs.org',
    dsh_mirror: null,
    source_mode: 'auto',
    version_source: 'auto',
    proxy: {
      mode: 'auto',
      http_proxy: null,
      https_proxy: null,
      no_proxy: null,
    },
  },
  proxyEffective: {
    endpoint: null,
    autoFallback: false,
  },
};

function currentStatus(): DshVersionStatus {
  return (
    resolveVersionStatus({
      currentSelected: localState.currentSelected,
      installed: localState.installed,
      catalog: MOCK_CATALOG,
      catalogComplete: true,
    }) ?? localVersionStatus(localState.currentSelected, localState.installed)
  );
}

function syncEffective(): void {
  sourceStatus.versionSource = resolveVersionSource({
    mode: sourceStatus.config.version_source,
    currentSelected: localState.currentSelected,
    installed: localState.installed,
    hasRunning: sourceStatus.running !== null,
    hasSystem: sourceStatus.system !== null,
  });
}

function cloneSourceStatus(): DshSourceStatus {
  return {
    ...sourceStatus,
    system: sourceStatus.system ? { ...sourceStatus.system } : null,
    config: { ...sourceStatus.config, proxy: { ...sourceStatus.config.proxy } },
    versionSource: {
      ...sourceStatus.versionSource,
      // resolvedByMode 与 running 按值拷贝：调用方原地修改返回体不影响
      // mock 内部单例，避免测试间别名污染。
      resolvedByMode: { ...sourceStatus.versionSource.resolvedByMode },
    },
    running: sourceStatus.running ? { ...sourceStatus.running } : null,
    proxyEffective: sourceStatus.proxyEffective ? { ...sourceStatus.proxyEffective } : undefined,
  };
}

function markMockRunning(): void {
  sourceStatus.running = {
    url: 'http://127.0.0.1:61234/',
    port: 3080,
    managed: true,
    version: localState.currentSelected ?? MOCK_VERSION,
    source: sourceStatus.versionSource.mode === 'system' ? 'system' : 'host',
  };
  syncEffective();
}

function cloneCatalog(): DshVersionCatalog {
  return {
    ...MOCK_CATALOG,
    stable: MOCK_CATALOG.stable.map((hit) => ({ ...hit })),
    prerelease: MOCK_CATALOG.prerelease.map((hit) => ({ ...hit })),
  };
}

export const mockDsh: DshBridge = {
  open: async () => {
    markMockRunning();
    return {
      ok: true,
      data: {
        status: 'opened',
        url: 'http://127.0.0.1:61234/?token=mock',
      },
    };
  },
  restart: async () => {
    markMockRunning();
    return {
      ok: true,
      data: { restarted: true, url: 'http://127.0.0.1:61234/?token=mock' },
    };
  },
  getVersionTask: async () => ({ ok: true, data: { task: null } }),
  cancelVersionTask: async () => ({ ok: true, data: true }),
  getVersionStatus: async () => ({ ok: true, data: currentStatus() }),
  getVersionCatalog: async () => ({ ok: true, data: cloneCatalog() }),
  installVersion: async (version, select = true) => {
    if (!localState.installed.includes(version)) {
      localState.installed = [version, ...localState.installed];
    }
    if (select) {
      localState.currentSelected = version;
    }
    syncEffective();
    return { ok: true, data: version };
  },
  update: async () => ({
    ok: true,
    data: currentStatus().latestAvailable ?? localState.currentSelected ?? MOCK_VERSION,
  }),
  revert: async (version) => {
    if (!localState.installed.includes(version)) {
      return {
        ok: false,
        error: { code: 'NOT_FOUND', message: `version ${version} not installed` },
      };
    }
    localState.currentSelected = version;
    syncEffective();
    return { ok: true, data: version };
  },
  uninstall: async (version) => {
    localState.installed = localState.installed.filter((v) => v !== version);
    if (localState.currentSelected === version) {
      localState.currentSelected = localState.installed[0] ?? null;
    }
    syncEffective();
    return { ok: true, data: true };
  },
  reinstall: async () => {
    return { ok: true, data: localState.currentSelected ?? MOCK_VERSION };
  },
  getSourceStatus: async (_force?: boolean) => ({
    ok: true,
    data: cloneSourceStatus(),
  }),
  getRunning: async () => ({
    ok: true,
    data: {
      running: sourceStatus.running ? { ...sourceStatus.running } : null,
      starting: sourceStatus.starting ?? false,
    },
  }),
  getSettingsSnapshot: async () => ({
    ok: true,
    data: {
      sourceStatus: cloneSourceStatus(),
      versionStatus: currentStatus(),
      catalog: cloneCatalog(),
    },
  }),
  saveSourceConfig: async (config) => {
    if (config.version_source) {
      sourceStatus.config.version_source = config.version_source;
    }
    if (config.npm_registry) {
      sourceStatus.config.npm_registry = config.npm_registry;
    }
    if (config.source_mode) {
      sourceStatus.config.source_mode = config.source_mode;
    }
    syncEffective();
    return { ok: true, data: true };
  },
  testSource: async () => ({
    ok: true,
    data: { reachable: true, latency_ms: 42, error: null },
  }),
};
