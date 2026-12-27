import { describe, expect, it, vi, beforeEach } from 'vitest';

const recoverDshTabsOnStartup = vi.hoisted(() => vi.fn());

vi.mock('@stores/slicedStore', () => ({
  useAppStore: { getState: () => ({ recoverDshTabsOnStartup }) },
}));

import { ensureDshStartupRecovery, resetDshStartupRecoveryForTest } from '../dshStartupRecovery';

describe('ensureDshStartupRecovery', () => {
  beforeEach(() => {
    resetDshStartupRecoveryForTest();
    recoverDshTabsOnStartup.mockReset();
  });

  it('多次调用复用同一个启动恢复 promise，只触发一次 store action', async () => {
    recoverDshTabsOnStartup.mockResolvedValue(true);

    const first = ensureDshStartupRecovery();
    const second = ensureDshStartupRecovery();

    expect(second).toBe(first);
    await expect(first).resolves.toBe(true);
    expect(recoverDshTabsOnStartup).toHaveBeenCalledTimes(1);
  });

  it('action 抛异常时降级为 false 并记录 warn', async () => {
    recoverDshTabsOnStartup.mockRejectedValue(new Error('bridge missing'));
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});

    await expect(ensureDshStartupRecovery()).resolves.toBe(false);
    expect(warn).toHaveBeenCalledWith('[dsh] startup recovery failed:', expect.any(Error));
    warn.mockRestore();
  });
});
