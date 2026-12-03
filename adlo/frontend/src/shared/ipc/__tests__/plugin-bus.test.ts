import { describe, expect, it, vi } from 'vitest';
import type { PluginBusHost } from '../plugin-bus';
import { handlePluginBusRequest, requiredCapability } from '../plugin-bus';

const context = { pluginId: 'dev.example.demo', version: '1.0.0', grants: ['plugin.storage'] };

/** 内存版宿主：模拟内核命名空间与配额，只为断言总线的转发/校验行为。 */
function memoryHost(): PluginBusHost & { rows: Map<string, string> } {
  const rows = new Map<string, string>();
  const scoped = (pluginId: string, key: string) => `${pluginId}\u0000${key}`;
  return {
    rows,
    readStorage: vi.fn(async (pluginId: string, key: string) => ({
      ok: true as const,
      data: rows.get(scoped(pluginId, key)) ?? null,
    })),
    writeStorage: vi.fn(async (pluginId: string, key: string, value: string) => {
      rows.set(scoped(pluginId, key), value);
      return { ok: true as const, data: undefined };
    }),
    deleteStorage: vi.fn(async (pluginId: string, key: string) => ({
      ok: true as const,
      data: rows.delete(scoped(pluginId, key)),
    })),
  };
}

describe('plugin bus authorization', () => {
  it('answers host.info without any grant', async () => {
    const response = await handlePluginBusRequest(
      { ...context, grants: [] },
      { kind: 'request', id: '1', method: 'host.info' },
      memoryHost(),
    );

    expect(response).toEqual({
      kind: 'response',
      id: '1',
      ok: true,
      data: { busVersion: 1, pluginId: 'dev.example.demo', version: '1.0.0', grants: [] },
    });
  });

  it('rejects a capability call that was not granted', async () => {
    const host = memoryHost();
    const response = await handlePluginBusRequest(
      context,
      {
        kind: 'request',
        id: '2',
        method: 'browser.inject',
        params: { code: 'document.title = 1' },
      },
      host,
    );

    expect(response?.ok).toBe(false);
    expect(response?.error?.code).toBe('PLUGIN_CAPABILITY_DENIED');
    expect(host.readStorage).not.toHaveBeenCalled();
  });

  it('rejects storage calls when plugin.storage was revoked', async () => {
    const host = memoryHost();
    const response = await handlePluginBusRequest(
      { ...context, grants: [] },
      { kind: 'request', id: '3', method: 'plugin.storage.set', params: { key: 'k', value: 'v' } },
      host,
    );

    expect(response?.error?.code).toBe('PLUGIN_CAPABILITY_DENIED');
    expect(host.rows.size).toBe(0);
  });

  it('forwards storage writes and reads to the host', async () => {
    const host = memoryHost();
    const write = await handlePluginBusRequest(
      context,
      { kind: 'request', id: '4', method: 'plugin.storage.set', params: { key: 'k', value: 'v' } },
      host,
    );
    expect(write?.ok).toBe(true);
    expect(host.writeStorage).toHaveBeenCalledWith('dev.example.demo', 'k', 'v');

    const read = await handlePluginBusRequest(
      context,
      { kind: 'request', id: '5', method: 'plugin.storage.get', params: { key: 'k' } },
      host,
    );
    expect(read).toEqual({ kind: 'response', id: '5', ok: true, data: { value: 'v' } });
  });

  it('returns null for an absent key and reports deletes', async () => {
    const host = memoryHost();
    const missing = await handlePluginBusRequest(
      context,
      { kind: 'request', id: '6', method: 'plugin.storage.get', params: { key: 'nope' } },
      host,
    );
    expect(missing).toEqual({ kind: 'response', id: '6', ok: true, data: { value: null } });

    const deleted = await handlePluginBusRequest(
      context,
      { kind: 'request', id: '7', method: 'plugin.storage.delete', params: { key: 'nope' } },
      host,
    );
    expect(deleted).toEqual({ kind: 'response', id: '7', ok: true, data: { deleted: false } });
  });

  it('rejects malformed storage params before touching the host', async () => {
    const host = memoryHost();
    for (const params of [{}, { key: '' }, { key: '   ' }, { key: 'k'.repeat(257) }, null]) {
      const response = await handlePluginBusRequest(
        context,
        { kind: 'request', id: '8', method: 'plugin.storage.get', params },
        host,
      );
      expect(response?.error?.code).toBe('PLUGIN_BAD_PARAMS');
    }
    const noValue = await handlePluginBusRequest(
      context,
      { kind: 'request', id: '9', method: 'plugin.storage.set', params: { key: 'k' } },
      host,
    );
    expect(noValue?.error?.code).toBe('PLUGIN_BAD_PARAMS');

    expect(host.readStorage).not.toHaveBeenCalled();
    expect(host.writeStorage).not.toHaveBeenCalled();
  });

  it('maps a host authorization error to PLUGIN_CAPABILITY_DENIED', async () => {
    const host = memoryHost();
    host.writeStorage = vi.fn(async () => ({
      ok: false as const,
      error: { code: 'APPROVAL_REQUIRED' as const, message: '未授权能力 plugin.storage' },
    }));

    const response = await handlePluginBusRequest(
      context,
      { kind: 'request', id: '10', method: 'plugin.storage.set', params: { key: 'k', value: 'v' } },
      host,
    );

    expect(response?.ok).toBe(false);
    expect(response?.error?.code).toBe('PLUGIN_CAPABILITY_DENIED');
  });

  it('reports NOT_SUPPORTED for browser.inject once granted', async () => {
    const response = await handlePluginBusRequest(
      { ...context, grants: ['browser.contentScript'] },
      { kind: 'request', id: '11', method: 'browser.inject', params: { code: 'x' } },
      memoryHost(),
    );

    expect(response?.error?.code).toBe('NOT_SUPPORTED');
  });

  it('rejects unknown methods and ignores non-protocol messages', async () => {
    const host = memoryHost();
    const unknown = await handlePluginBusRequest(
      context,
      { kind: 'request', id: '12', method: 'host.teleport' },
      host,
    );
    expect(unknown?.error?.code).toBe('PLUGIN_METHOD_UNKNOWN');

    expect(await handlePluginBusRequest(context, { kind: 'event', id: '13' }, host)).toBeNull();
    expect(await handlePluginBusRequest(context, 'hello', host)).toBeNull();
  });

  it('maps methods to their required capability', () => {
    expect(requiredCapability('browser.inject')).toBe('browser.contentScript');
    expect(requiredCapability('plugin.storage.set')).toBe('plugin.storage');
    expect(requiredCapability('plugin.storage.delete')).toBe('plugin.storage');
    expect(requiredCapability('host.info')).toBeNull();
  });
});
