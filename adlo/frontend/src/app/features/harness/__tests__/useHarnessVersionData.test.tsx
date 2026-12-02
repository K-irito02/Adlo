import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, renderHook, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import type { CopyDict } from '@i18n';
import { TCopyProvider } from '@i18n/TCopyContext';
import { useHarnessVersionData } from '../hooks/useHarnessVersionData';
import type {
  HarnessVersionBridge,
  HarnessVersionSnapshot,
  HarnessVersionStatus,
} from '../harnessVersionBridge';

const mockT = new Proxy({} as Record<string, string>, {
  get: (_, key) => (typeof key === 'string' ? key : ''),
}) as unknown as CopyDict;

function wrapper({ children }: { children: ReactNode }) {
  return (
    <TCopyProvider t={mockT} locale="en-US">
      {children}
    </TCopyProvider>
  );
}

function status(currentSelected: string): HarnessVersionStatus {
  return {
    currentSelected,
    installed: [currentSelected],
    latestAvailable: null,
    hasUpdate: false,
    prereleaseAvailable: null,
    hasPrereleaseUpdate: false,
    prereleaseUnknown: false,
  };
}

function snapshot(currentSelected: string): HarnessVersionSnapshot {
  return {
    status: status(currentSelected),
    catalog: null,
    source: { mode: 'auto', ready: true },
    sourceExtra: null,
  };
}

function makeBridge(overrides: Partial<HarnessVersionBridge> = {}): HarnessVersionBridge {
  return {
    toolName: 'test',
    opsKey: `test-${Math.random().toString(36).slice(2)}`,
    available: true,
    load: async () => snapshot('1.0.0'),
    getTask: async () => null,
    install: async () => ({ ok: true }),
    update: async () => ({ ok: true }),
    revert: async () => ({ ok: true }),
    uninstall: async () => ({ ok: true }),
    reinstall: async () => ({ ok: true }),
    cancel: async () => ({ ok: true }),
    saveSourceMode: async () => ({ ok: true }),
    resetSourceMode: async () => ({ ok: true }),
    notify: () => {},
    ...overrides,
  };
}

afterEach(() => {
  cleanup();
});

describe('useHarnessVersionData progressive loading', () => {
  it('applies the fast local snapshot before the full load resolves', async () => {
    let resolveFull: (value: HarnessVersionSnapshot) => void = () => {};
    const full = new Promise<HarnessVersionSnapshot>((resolve) => {
      resolveFull = resolve;
    });
    const bridge = makeBridge({
      load: () => full,
      loadFast: async () => snapshot('2.4.3'),
    });

    const { result } = renderHook(() => useHarnessVersionData(bridge), { wrapper });

    // 完整 load 尚未返回：状态必须已由快速腿写回（否则设置卡会等 registry 才更新）。
    await waitFor(() => expect(result.current.status?.currentSelected).toBe('2.4.3'));

    resolveFull(snapshot('2.4.2'));
    await waitFor(() => expect(result.current.status?.currentSelected).toBe('2.4.2'));
  });
});
