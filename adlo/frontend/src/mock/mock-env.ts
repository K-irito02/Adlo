import { envDepDescriptorForKey, ENV_DEPENDENCY_KEYS, isEnvBackendDepKey } from '../shared/envDeps';
import type { EnvBackendDepKey } from '../shared/envDeps';
import type { EnvBridge, EnvDependencyState, EnvStatus } from '../shared/ipc/env';

const DATA_DIR = 'C:/ProgramData/AI-Digital-Life';
const GIT_VERSION = '2.52.0';

/** 与 Rust providers 同布局：`<dataDir>/<hosted.name>/installed/<version>/<hosted.marker>`。 */
function hostedPath(dep: EnvBackendDepKey, version: string): string {
  const hosted = envDepDescriptorForKey(dep)?.hosted;
  if (!hosted) {
    throw new Error(`env descriptor ${dep} has no hosted layout`);
  }
  return `${DATA_DIR}/${hosted.name}/installed/${version}/${hosted.marker}`;
}

function hostedDep(version: string, path: string): EnvDependencyState {
  return {
    mode: 'auto',
    effective: 'host',
    origin: 'bundled',
    installedVersion: version,
    baselineVersion: version,
    meetsBaseline: true,
    path,
  };
}

const DEP_FIXTURES: Record<EnvBackendDepKey, EnvDependencyState> = {
  node: hostedDep('24.22.1', hostedPath('node', '24.22.1')),
  git: hostedDep(GIT_VERSION, hostedPath('git', GIT_VERSION)),
  bash: {
    mode: 'auto',
    effective: 'host',
    origin: 'bundled',
    installedVersion: null,
    baselineVersion: '',
    meetsBaseline: true,
    path: hostedPath('bash', GIT_VERSION),
  },
  cef: hostedDep('158.0.7.77', hostedPath('cef', '158.0.7.77')),
  webview2: {
    mode: 'auto',
    effective: 'system',
    origin: 'registry',
    installedVersion: '140.0.3485.94',
    baselineVersion: '140.0.0.0',
    meetsBaseline: true,
    path: null,
  },
  adlserver: {
    mode: 'auto',
    effective: 'system',
    origin: 'bundled',
    installedVersion: null,
    baselineVersion: '',
    meetsBaseline: true,
    path: 'C:/ProgramData/AI-Digital-Life/hosted/adlserver/adl-server.exe',
  },
};

const status: EnvStatus = {
  ...DEP_FIXTURES,
  netprobe: {
    registryOk: true,
    registryLatencyMs: 12,
    // presence-only：mock 无真实 token，不虚构已配置。
    ciTokenConfigured: false,
  },
  task: null,
  dataDir: DATA_DIR,
  dshReady: true,
};

function cloneOf(source: EnvStatus): EnvStatus {
  const next: EnvStatus = {
    ...source,
    netprobe: { ...source.netprobe },
    task: source.task ? { ...source.task } : null,
  };
  for (const key of ENV_DEPENDENCY_KEYS) {
    next[key] = { ...source[key] };
  }
  return next;
}

/** mock 的当前状态：recheck 只替换请求的依赖，其余保持原值（块互不联动）。 */
let current = cloneOf(status);

function cloneStatus(): EnvStatus {
  return cloneOf(current);
}

/**
 * Mock env bridge：`EnvStatus` 代表态（各依赖段 + netprobe + task null + dataDir +
 * dshReady true；`install` 返回 accepted，不置演示 task）。
 */
export function createMockEnv(): EnvBridge {
  return {
    getStatus: async () => ({ ok: true, data: cloneStatus() }),
    install: async (_dep: string, _version?: string) => ({ ok: true, data: { started: true } }),
    uninstall: async (_dep: string, _version?: string) => ({ ok: true, data: { started: true } }),
    selectSource: async (_dep: string, _mode) => ({ ok: true, data: true }),
    setCustomPath: async (_dep: string, _path: string) => ({ ok: true, data: true }),
    recheck: async (deps?: string[]) => {
      if (!deps || deps.length === 0) {
        current = cloneOf(status);
      } else {
        const next = cloneOf(current);
        for (const dep of deps) {
          if (isEnvBackendDepKey(dep)) {
            next[dep] = { ...status[dep] };
          }
        }
        current = next;
      }
      return { ok: true, data: cloneStatus() };
    },
    // Pure browser mock has no host WSL access; the real desktop/browser-preview
    // server route decides support from the host platform.
    detectWsl: async () => ({ ok: true, data: { supported: false, distros: [] } }),
  };
}
