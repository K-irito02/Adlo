import { describe, expect, it } from 'vitest';
import { handlePluginBusRequest, requiredCapability } from '../plugin-bus';

const context = { pluginId: 'dev.example.demo', version: '1.0.0', grants: ['plugin.storage'] };

describe('plugin bus authorization', () => {
  it('answers host.info without any grant', () => {
    const response = handlePluginBusRequest(
      { ...context, grants: [] },
      { kind: 'request', id: '1', method: 'host.info' },
    );

    expect(response).toEqual({
      kind: 'response',
      id: '1',
      ok: true,
      data: { busVersion: 1, pluginId: 'dev.example.demo', version: '1.0.0', grants: [] },
    });
  });

  it('rejects a capability call that was not granted', () => {
    const response = handlePluginBusRequest(context, {
      kind: 'request',
      id: '2',
      method: 'browser.inject',
      params: { code: 'document.title = 1' },
    });

    expect(response?.ok).toBe(false);
    expect(response?.error?.code).toBe('PLUGIN_CAPABILITY_DENIED');
  });

  it('reports NOT_SUPPORTED once the capability is granted', () => {
    const response = handlePluginBusRequest(context, {
      kind: 'request',
      id: '3',
      method: 'plugin.storage.get',
      params: { key: 'k' },
    });

    expect(response?.ok).toBe(false);
    expect(response?.error?.code).toBe('NOT_SUPPORTED');
  });

  it('rejects unknown methods and ignores non-protocol messages', () => {
    const unknown = handlePluginBusRequest(context, {
      kind: 'request',
      id: '4',
      method: 'host.teleport',
    });
    expect(unknown?.error?.code).toBe('PLUGIN_METHOD_UNKNOWN');

    expect(handlePluginBusRequest(context, { kind: 'event', id: '5' })).toBeNull();
    expect(handlePluginBusRequest(context, 'hello')).toBeNull();
  });

  it('maps methods to their required capability', () => {
    expect(requiredCapability('browser.inject')).toBe('browser.contentScript');
    expect(requiredCapability('plugin.storage.set')).toBe('plugin.storage');
    expect(requiredCapability('host.info')).toBeNull();
  });
});
