// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';

vi.mock('../../../tauri-bridge', () => ({ isTauriShell: () => false }));

describe('appPerfMetrics telemetry persistence failures', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
    vi.resetModules();
  });

  it('浏览器预览写入失败只告警一次，后续采样仍可继续', async () => {
    const fetchMock = vi.fn(async (input: unknown) => {
      const url = String(input);
      if (url.includes('/workspace/app-directory')) {
        return { ok: true, json: async () => ({ data: '/tmp/adl-app' }) };
      }
      return { ok: false, status: 400, statusText: 'Bad Request' };
    });
    vi.stubGlobal('fetch', fetchMock);
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    vi.resetModules();
    const mod = await import('../appPerfMetrics');
    const sample = mod.snapshotPerf();
    mod.persistPerfSample(sample);
    await vi.waitFor(() => expect(warn).toHaveBeenCalledTimes(1));
    mod.persistPerfSample(sample);
    await vi.waitFor(() =>
      expect(fetchMock.mock.calls.some((call) => String(call[0]).includes('write-perf-log'))).toBe(
        true,
      ),
    );
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(warn).toHaveBeenCalledTimes(1);
    expect(mod.snapshotPerf().at).toBeGreaterThan(0);
  });
});
