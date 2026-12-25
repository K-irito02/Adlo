import { describe, it, expect, vi } from 'vitest';

const { mockInvoke } = vi.hoisted(() => ({
  mockInvoke: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: mockInvoke,
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(),
}));

vi.mock('@tauri-apps/plugin-shell', () => ({
  open: vi.fn(),
}));

import { createHttpBridge } from '../../../httpBridge';
import { createTauriBridge } from '../../../tauri-bridge/index';
import { createMockEnv } from '../../../mock/mock-env';
import { ENV_DEP_DESCRIPTORS, ENV_DEPENDENCY_KEYS } from '../../envDeps';
import type { EnvBridge } from '../env';

const EXPECTED = [
  'getStatus',
  'install',
  'uninstall',
  'selectSource',
  'setCustomPath',
  'recheck',
  'detectWsl',
] as const;

describe('env bridge method parity', () => {
  const sortedKeys = (bridge: EnvBridge): string[] => Object.keys(bridge).sort();

  it('exposes the same method set on tauri / http / mock', () => {
    const tauri = createTauriBridge('http://127.0.0.1:9999');
    const http = createHttpBridge({ baseUrl: 'http://127.0.0.1:9999' });
    const mock = createMockEnv();
    expect(sortedKeys(http.env)).toEqual(sortedKeys(mock));
    expect(sortedKeys(tauri.env)).toEqual(sortedKeys(mock));
    expect(sortedKeys(mock)).toEqual([...EXPECTED].sort());
  });

  it('mock env covers every descriptor section and derived recheck keys', async () => {
    const mock = createMockEnv();
    const result = await mock.getStatus();
    expect(result.ok).toBe(true);
    if (!result.ok) {
      return;
    }
    const data = result.data as unknown as Record<string, unknown>;
    for (const descriptor of ENV_DEP_DESCRIPTORS) {
      const section = data[descriptor.key];
      expect(typeof section, `${descriptor.key} section`).toBe('object');
      expect(section, `${descriptor.key} section null`).not.toBeNull();
      if (descriptor.wireShape === 'dependency') {
        expect(typeof (section as { meetsBaseline?: unknown }).meetsBaseline).toBe('boolean');
      }
    }
    for (const dep of ENV_DEPENDENCY_KEYS) {
      const rechecked = await mock.recheck([dep]);
      expect(rechecked.ok, `${dep} recheck`).toBe(true);
      if (rechecked.ok) {
        expect(rechecked.data[dep].meetsBaseline).toBe(true);
      }
    }
  });
});
