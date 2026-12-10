import { describe, it, expect, vi } from 'vitest';
import { executeOpencodeResetPlan } from './opencodeReset';
import type { OpencodeResetDeps } from './opencodeReset';

function deps(overrides: Partial<OpencodeResetDeps> = {}): OpencodeResetDeps {
  return {
    saveVersionSource: vi.fn(async () => true),
    setIsolatedSessionDb: vi.fn(async () => true),
    ...overrides,
  };
}

describe('executeOpencodeResetPlan', () => {
  it('写回版本来源自动 + 不使用独立会话库（顺序：先来源后会话库）', async () => {
    const d = deps();
    const order: string[] = [];
    d.saveVersionSource = vi.fn(async () => {
      order.push('source');
      return true;
    });
    d.setIsolatedSessionDb = vi.fn(async () => {
      order.push('session-db');
      return true;
    });
    expect((await executeOpencodeResetPlan(d)).ok).toBe(true);
    expect(d.saveVersionSource).toHaveBeenCalledWith('auto');
    expect(d.setIsolatedSessionDb).toHaveBeenCalledWith(false);
    expect(order).toEqual(['source', 'session-db']);
  });

  it('来源落盘失败时返回 failedStep=saveSourceConfig 且不再写会话库', async () => {
    const d = deps({ saveVersionSource: vi.fn(async () => false) });
    expect(await executeOpencodeResetPlan(d)).toEqual({
      ok: false,
      failedStep: 'saveSourceConfig',
    });
    expect(d.setIsolatedSessionDb).not.toHaveBeenCalled();
  });

  it('会话库落盘失败时返回 failedStep=isolatedSessionDb', async () => {
    const d = deps({ setIsolatedSessionDb: vi.fn(async () => false) });
    expect(await executeOpencodeResetPlan(d)).toEqual({
      ok: false,
      failedStep: 'isolatedSessionDb',
    });
  });
});
