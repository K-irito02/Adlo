import type { DshOpenResult, DshPortOccupiedInfo, DshSourceStatus } from '../shared/ipc/dsh';

/**
 * `/dsh/open` 就绪夹具：与 `DshOpenResult` 同步，避免已删除字段
 * （如 freedPort / authenticated）在测试夹具里回潮；字段变化会在此处编译失败。
 */
export function dshOpened(url: string | null): DshOpenResult {
  return { status: 'opened', url };
}

/** `/dsh/open` 端口占用夹具。 */
export function dshPortOccupied(occupant: DshPortOccupiedInfo): DshOpenResult {
  return { status: 'port_occupied', url: null, occupant };
}

interface DshSourceStatusPatch
  extends Partial<Omit<DshSourceStatus, 'versionSource' | 'config'>> {
  versionSource?: Partial<Omit<DshSourceStatus['versionSource'], 'resolvedByMode'>> & {
    resolvedByMode?: Partial<DshSourceStatus['versionSource']['resolvedByMode']>;
  };
  config?: Partial<Omit<DshSourceStatus['config'], 'proxy'>> & {
    proxy?: Partial<DshSourceStatus['config']['proxy']>;
  };
}

const DSH_SOURCE_STATUS_BASE: DshSourceStatus = {
  system: null,
  running: null,
  versionSource: {
    mode: 'auto',
    effective: 'none',
    resolvedByMode: { auto: 'none', host: 'none', system: 'none' },
    hostVersion: null,
  },
  config: {
    npm_registry: 'https://registry.npmjs.org',
    dsh_mirror: null,
    source_mode: 'manual',
    version_source: 'auto',
    proxy: { mode: 'auto', http_proxy: null, https_proxy: null, no_proxy: null },
  },
};

/**
 * `/dsh/source-status` 完整夹具：返回新对象并支持局部覆盖，避免测试内联
 * 缺字段（如 `versionSource`）绕过类型检查、在运行态轮询时才抛错。
 */
export function dshSourceStatus(patch: DshSourceStatusPatch = {}): DshSourceStatus {
  const { versionSource, config, ...rest } = patch;
  const base = DSH_SOURCE_STATUS_BASE;
  return {
    ...base,
    ...rest,
    versionSource: {
      ...base.versionSource,
      ...versionSource,
      resolvedByMode: {
        ...base.versionSource.resolvedByMode,
        ...versionSource?.resolvedByMode,
      },
    },
    config: {
      ...base.config,
      ...config,
      proxy: { ...base.config.proxy, ...config?.proxy },
    },
  };
}
