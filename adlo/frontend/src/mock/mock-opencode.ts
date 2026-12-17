import type {
  OpencodeBridge,
  OpencodeSourceStatus,
} from '../shared/ipc/opencode';
import type {
  DshVersionCatalog,
  DshVersionStatus,
  DshVersionTaskResult,
} from '../shared/ipc/dsh';
import {
  localVersionStatus,
  mergeCatalogs,
  OPENCODE_CATALOG_POLICY,
  parsePackumentCatalog,
  resolveVersionSource,
  resolveVersionStatus,
} from './harnessRules';

const MOCK_VERSION = '1.19.5';
const MOCK_V2_VERSION = '2.2.5';
const MOCK_PRERELEASE = '0.0.0-beta-202608110357';
const MOCK_PRERELEASE_OLDER = '0.0.0-beta-202608110326';

/**
 * 静态离线目录夹具：mock 不联网，按 Rust `parse_catalog` / `merge_catalog`
 * 同口径消费固定 npm 包 packument（`beta` 标签故意滞后于预发布桶首）。
 */
const MOCK_CATALOG: DshVersionCatalog = mergeCatalogs([
  parsePackumentCatalog(
    {
      'dist-tags': { latest: '1.19.5', beta: MOCK_PRERELEASE_OLDER },
      versions: {
        '1.19.5': {},
        '1.19.4': {},
        [MOCK_PRERELEASE]: {},
        [MOCK_PRERELEASE_OLDER]: {},
      },
      time: {
        '1.19.5': '2026-10-28T06:17:11.100Z',
        '1.19.4': '2026-10-27T10:00:00.000Z',
        [MOCK_PRERELEASE]: '2026-08-11T03:57:00.000Z',
      },
    },
    OPENCODE_CATALOG_POLICY,
  ),
  parsePackumentCatalog(
    {
      'dist-tags': { latest: MOCK_V2_VERSION },
      versions: { [MOCK_V2_VERSION]: {}, '2.0.0': {} },
      time: {
        [MOCK_V2_VERSION]: '2026-11-01T00:00:00.000Z',
        '2.0.0': '2026-10-20T00:00:00.000Z',
      },
    },
    OPENCODE_CATALOG_POLICY,
  ),
]);

const localState: { currentSelected: string | null; installed: string[] } = {
  currentSelected: MOCK_VERSION,
  installed: [MOCK_VERSION],
};

function currentStatus(localOnly: boolean): DshVersionStatus {
  if (localOnly) {
    return localVersionStatus(localState.currentSelected, localState.installed);
  }
  return (
    resolveVersionStatus({
      currentSelected: localState.currentSelected,
      installed: localState.installed,
      catalog: MOCK_CATALOG,
      catalogComplete: true,
    }) ?? localVersionStatus(localState.currentSelected, localState.installed)
  );
}

function cloneCatalog(catalog: DshVersionCatalog): DshVersionCatalog {
  return {
    ...catalog,
    stable: catalog.stable.map((hit) => ({ ...hit })),
    prerelease: catalog.prerelease.map((hit) => ({ ...hit })),
  };
}

const sourceStatus: OpencodeSourceStatus = {
  system: null,
  versionSource: {
    mode: 'auto',
    effective: 'host',
    resolvedByMode: { auto: 'host', host: 'host', system: 'none' },
    hostVersion: MOCK_VERSION,
  },
  config: { version_source: 'auto', source_mode: 'auto', npm_registry: 'https://registry.npmjs.org' },
  isolatedSessionDb: false,
};

function syncEffective(): void {
  sourceStatus.versionSource = resolveVersionSource({
    mode: sourceStatus.config.version_source,
    currentSelected: localState.currentSelected,
    installed: localState.installed,
    hasRunning: false,
    hasSystem: sourceStatus.system !== null,
  });
}

function cloneSourceStatus(): OpencodeSourceStatus {
  return {
    ...sourceStatus,
    system: sourceStatus.system ? { ...sourceStatus.system } : null,
    versionSource: {
      ...sourceStatus.versionSource,
      resolvedByMode: { ...sourceStatus.versionSource.resolvedByMode },
    },
    config: { ...sourceStatus.config },
  };
}

const ok = <T>(data: T) => Promise.resolve({ ok: true as const, data });
const fail = (message: string) =>
  Promise.resolve({ ok: false as const, error: { code: 'INVALID_INPUT', message } });

export const mockOpencode: OpencodeBridge = {
  getVersionTask: () => ok<DshVersionTaskResult>({ task: null }),
  cancelVersionTask: () => ok(true),
  getVersionStatus: async (options?: { localOnly?: boolean }) =>
    ok(currentStatus(options?.localOnly === true)),
  getVersionCatalog: async () => ok(cloneCatalog(MOCK_CATALOG)),
  installVersion: async (version: string, _select?: boolean) => {
    const trimmed = version.trim();
    if (!trimmed) {
      return fail('version is empty');
    }
    const known =
      MOCK_CATALOG.stable.some((v) => v.version === trimmed) ||
      MOCK_CATALOG.prerelease.some((v) => v.version === trimmed) ||
      localState.installed.includes(trimmed);
    if (!known) {
      return fail(`version ${trimmed} is not published upstream`);
    }
    if (!localState.installed.includes(trimmed)) {
      localState.installed = [trimmed, ...localState.installed];
    }
    localState.currentSelected = trimmed;
    syncEffective();
    return ok(trimmed);
  },
  update: () => ok(currentStatus(false).latestAvailable ?? MOCK_V2_VERSION),
  revert: (version: string) => {
    if (!localState.installed.includes(version)) {
      return fail(`version ${version} not installed`);
    }
    localState.currentSelected = version;
    syncEffective();
    return ok(version);
  },
  uninstall: (version: string) => {
    localState.installed = localState.installed.filter((v) => v !== version);
    if (localState.currentSelected === version) {
      localState.currentSelected = localState.installed[0] ?? null;
    }
    syncEffective();
    return ok(true);
  },
  reinstall: () => ok(localState.currentSelected ?? MOCK_VERSION),
  getSourceStatus: () => ok(cloneSourceStatus()),
  saveVersionSource: (mode) => {
    sourceStatus.config.version_source = mode;
    syncEffective();
    return ok(true);
  },
  setIsolatedSessionDb: (enabled) => {
    sourceStatus.isolatedSessionDb = enabled;
    return ok(true);
  },
};
