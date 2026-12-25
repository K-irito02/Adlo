import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useAppStore } from '@stores/slicedStore';
import { ensureWslProfileUsable } from '../wslProfileGuard';

let detectWsl: ReturnType<typeof vi.fn>;

function setBridge(env: unknown) {
  (window as unknown as { digitalLife?: unknown }).digitalLife = { env };
}

beforeEach(() => {
  detectWsl = vi.fn();
  setBridge({ detectWsl });
  useAppStore.setState({
    injectedWslProfiles: [],
    errorToasts: [],
    toasts: [],
    activeSettingsGroup: 'general',
    appInfo: { config: { language: 'zh-CN' } } as never,
  });
});

afterEach(() => {
  delete (window as unknown as { digitalLife?: unknown }).digitalLife;
  useAppStore.setState({ injectedWslProfiles: [], errorToasts: [], toasts: [] });
});

describe('ensureWslProfileUsable', () => {
  it('accepts built-in profiles without touching the WSL bridge', async () => {
    expect(await ensureWslProfileUsable('powershell', 'open')).toBe(true);
    expect(detectWsl).not.toHaveBeenCalled();
  });

  it('accepts an injected WSL profile that still exists', async () => {
    useAppStore.setState({
      injectedWslProfiles: [{ name: 'Ubuntu 24.04', version: 2, status: 'active', inMenus: true }],
    });
    detectWsl.mockResolvedValue({
      ok: true,
      data: {
        supported: true,
        distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: true, duplicateCount: 1 }],
      },
    });
    expect(await ensureWslProfileUsable('wsl:Ubuntu 24.04', 'open')).toBe(true);
    expect(detectWsl).toHaveBeenCalledTimes(1);
    expect(useAppStore.getState().errorToasts).toHaveLength(0);
  });

  it('reports a bottom-right card and removes the option from menus when missing on open', async () => {
    useAppStore.setState({
      injectedWslProfiles: [{ name: 'CentOS 7', version: 2, status: 'active', inMenus: true }],
    });
    detectWsl.mockResolvedValue({ ok: true, data: { supported: true, distros: [] } });
    expect(await ensureWslProfileUsable('wsl:CentOS 7', 'open')).toBe(false);

    expect(useAppStore.getState().injectedWslProfiles).toEqual([
      { name: 'CentOS 7', version: 2, status: 'invalid', inMenus: false },
    ]);
    const toasts = useAppStore.getState().errorToasts;
    expect(toasts).toHaveLength(1);
    expect(toasts[0].level).toBe('warning');
    expect(toasts[0].title).toContain('CentOS 7');
    expect(toasts[0].detail).toContain('右侧终端工具栏');
    expect(toasts[0].detail).toContain('新建终端选择器');
    expect(toasts[0].detail).toContain('未回退到 PowerShell');
    expect(toasts[0].detail).not.toContain('\n');
    expect(toasts[0].actions?.[0]?.label).toBe('前往「终端」设置');
    toasts[0].actions?.[0]?.run();
    expect(useAppStore.getState().activeSettingsGroup).toBe('terminal');
  });

  it('uses the already-known stale state without re-probing and reports the select copy', async () => {
    useAppStore.setState({
      injectedWslProfiles: [{ name: 'Ubuntu 20.04', version: 2, status: 'deleted', inMenus: true }],
    });
    expect(await ensureWslProfileUsable('wsl:Ubuntu 20.04', 'select')).toBe(false);
    expect(detectWsl).not.toHaveBeenCalled();
    expect(useAppStore.getState().injectedWslProfiles[0]).toMatchObject({
      status: 'deleted',
      inMenus: false,
    });
    const toast = useAppStore.getState().errorToasts[0];
    expect(toast.title).toContain('已从终端菜单移出');
    expect(toast.title).toContain('Ubuntu 20.04');
    expect(toast.detail).toContain('它仍保留在「终端」设置中');
    expect(toast.detail).not.toContain('\n');
  });

  it('keeps the entry untouched and shows a toast when the probe itself fails', async () => {
    useAppStore.setState({
      injectedWslProfiles: [{ name: 'Ubuntu 24.04', version: 2, status: 'active', inMenus: true }],
    });
    detectWsl.mockResolvedValue({ ok: false, error: { code: 'INTERNAL_ERROR', message: 'boom' } });
    expect(await ensureWslProfileUsable('wsl:Ubuntu 24.04', 'select')).toBe(false);
    expect(useAppStore.getState().injectedWslProfiles).toEqual([
      { name: 'Ubuntu 24.04', version: 2, status: 'active', inMenus: true },
    ]);
    expect(useAppStore.getState().errorToasts).toHaveLength(0);
    expect(useAppStore.getState().toasts.length).toBeGreaterThan(0);
  });

  it('handles unsupported hosts and thrown bridge calls as probe failures', async () => {
    useAppStore.setState({
      injectedWslProfiles: [{ name: 'Ubuntu 24.04', version: 2, status: 'active', inMenus: true }],
    });
    detectWsl.mockResolvedValueOnce({ ok: true, data: { supported: false, distros: [] } });
    expect(await ensureWslProfileUsable('wsl:Ubuntu 24.04', 'open')).toBe(false);
    detectWsl.mockRejectedValueOnce(new Error('boom'));
    expect(await ensureWslProfileUsable('wsl:Ubuntu 24.04', 'open')).toBe(false);
    expect(useAppStore.getState().errorToasts).toHaveLength(0);
  });

  it('rejects an un-injected WSL profile without probing', async () => {
    useAppStore.setState({ injectedWslProfiles: [] });
    expect(await ensureWslProfileUsable('wsl:Ghost', 'select')).toBe(false);
    expect(detectWsl).not.toHaveBeenCalled();
    expect(useAppStore.getState().errorToasts).toHaveLength(1);
    expect(useAppStore.getState().injectedWslProfiles).toEqual([
      { name: 'Ghost', version: null, status: 'deleted', inMenus: false },
    ]);
  });

  it('rejects a pending probe that resolves after un-inject or group reset', async () => {
    const activeEntry = {
      name: 'Ubuntu 24.04',
      version: 2,
      status: 'active' as const,
      inMenus: true,
    };
    for (const action of ['uninject', 'reset'] as const) {
      useAppStore.setState({
        injectedWslProfiles: [activeEntry],
        errorToasts: [],
        toasts: [],
      });
      let resolveDetect!: (value: unknown) => void;
      detectWsl.mockReturnValueOnce(
        new Promise((resolve) => {
          resolveDetect = resolve;
        }),
      );
      const pending = ensureWslProfileUsable('wsl:Ubuntu 24.04', 'select');
      if (action === 'uninject') {
        useAppStore.getState().setWslProfileInjected('Ubuntu 24.04', 2, false);
      } else {
        useAppStore.getState().resetTerminalGroup();
      }
      resolveDetect({
        ok: true,
        data: {
          supported: true,
          distros: [{ name: 'Ubuntu 24.04', version: 2, isDefault: false, duplicateCount: 1 }],
        },
      });
      expect(await pending).toBe(false);
      expect(useAppStore.getState().injectedWslProfiles).toEqual([]);
      expect(useAppStore.getState().errorToasts).toEqual([]);
    }
  });
});
