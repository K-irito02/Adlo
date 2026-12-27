import { useAppStore } from '@stores/slicedStore';

/**
 * 启动期 DSH 遗留标签恢复的共享 promise。
 *
 * App 启动自检与恢复标签的 WebView 生命周期共用此入口：同一 promise 被缓存，
 * `/dsh/open` 在本次启动中由该缓存复用；WebView 在恢复完成前不先行创建。恢复成功
 * 时 store URL 更新为认证入口；失败或静默跳过时降级为 false，由原流程继续。
 */
let recoveryInFlight: Promise<boolean> | null = null;

export function ensureDshStartupRecovery(): Promise<boolean> {
  if (!recoveryInFlight) {
    recoveryInFlight = Promise.resolve()
      .then(() => useAppStore.getState().recoverDshTabsOnStartup())
      .catch((e) => {
        console.warn('[dsh] startup recovery failed:', e);
        return false;
      });
  }
  return recoveryInFlight;
}

/** 仅供测试重置模块级启动恢复 promise。 */
export function resetDshStartupRecoveryForTest(): void {
  recoveryInFlight = null;
}
