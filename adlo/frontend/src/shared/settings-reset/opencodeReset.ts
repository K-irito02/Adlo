import type { GroupResetResult } from './types';

/**
 * OpenCode CLI 组恢复默认的目标配置：版本来源=自动检测 + 不使用独立会话数据库（默认关）。
 * 与 OpencodeSettings 组级恢复（侧边栏「恢复 OpenCode CLI 全部默认」）同源；
 * 本模块不 import stores，桥调用由调用方经 deps 注入。
 */
export interface OpencodeResetDeps {
  saveVersionSource: (mode: 'auto') => Promise<boolean>;
  setIsolatedSessionDb: (enabled: boolean) => Promise<boolean>;
}

export async function executeOpencodeResetPlan(deps: OpencodeResetDeps): Promise<GroupResetResult> {
  const sourceOk = await deps.saveVersionSource('auto');
  if (!sourceOk) {
    return { ok: false, failedStep: 'saveSourceConfig' };
  }
  const sessionDbOk = await deps.setIsolatedSessionDb(false);
  if (!sessionDbOk) {
    return { ok: false, failedStep: 'isolatedSessionDb' };
  }
  return { ok: true };
}
