import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { mockOpencode } from '../mock-opencode';

describe('mockOpencode', () => {
  beforeEach(() => {
    // Mock serves a deterministic static catalog without touching the network.
    // The throwing stub fails loudly if a regression reintroduces a live fetch.
    vi.stubGlobal('fetch', async () => {
      throw new Error('mockOpencode must not fetch');
    });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it(
    'installs, switches and uninstalls versions with fallback selection',
    { timeout: 30000 },
    async () => {
      const before = await mockOpencode.getVersionStatus();
      expect(before.ok && before.data.currentSelected).toBe('1.19.5');

      const unknown = await mockOpencode.installVersion('9.9.9');
      expect(unknown.ok).toBe(false);

      const installed = await mockOpencode.installVersion('1.19.4');
      expect(installed.ok && installed.data).toBe('1.19.4');

      const afterInstall = await mockOpencode.getVersionStatus();
      expect(afterInstall.ok && afterInstall.data.currentSelected).toBe('1.19.4');
      expect(afterInstall.ok && afterInstall.data.installed).toContain('1.19.5');

      const revertUnknown = await mockOpencode.revert('0.0.1');
      expect(revertUnknown.ok).toBe(false);

      const uninstalled = await mockOpencode.uninstall('1.19.4');
      expect(uninstalled.ok && uninstalled.data).toBe(true);
      const afterUninstall = await mockOpencode.getVersionStatus();
      expect(afterUninstall.ok && afterUninstall.data.currentSelected).toBe('1.19.5');
    },
  );

  it('derives status channels from the static catalog with bucket-head prerelease', async () => {
    const status = await mockOpencode.getVersionStatus();
    expect(status.ok && status.data).toMatchObject({
      currentSelected: '1.19.5',
      installed: ['1.19.5'],
      latestAvailable: '2.2.5',
      hasUpdate: true,
      prereleaseAvailable: '0.0.0-beta-202608110357',
      hasPrereleaseUpdate: false,
      prereleaseUnknown: false,
    });
    const catalog = await mockOpencode.getVersionCatalog();
    expect(catalog.ok).toBe(true);
    if (!catalog.ok) {
      return;
    }
    expect(catalog.data.stable.map((hit) => hit.version)).toEqual([
      '2.2.5',
      '2.0.0',
      '1.19.5',
      '1.19.4',
    ]);
    expect(catalog.data.prerelease.map((hit) => hit.version)).toEqual([
      '0.0.0-beta-202608110357',
      '0.0.0-beta-202608110326',
    ]);
    expect(catalog.data.latestStable).toBe('2.2.5');
    expect(catalog.data.latestPrerelease).toBe('0.0.0-beta-202608110357');
  });

  it('serves local status without catalog fields and marks prerelease unknown when localOnly is set', async () => {
    const fetchSpy = vi.fn();
    vi.stubGlobal('fetch', fetchSpy);
    const local = await mockOpencode.getVersionStatus({ localOnly: true });
    expect(local).toMatchObject({
      ok: true,
      data: {
        currentSelected: '1.19.5',
        installed: ['1.19.5'],
        latestAvailable: null,
        hasUpdate: false,
        prereleaseAvailable: null,
        hasPrereleaseUpdate: false,
        prereleaseUnknown: true,
      },
    });
    expect(fetchSpy).not.toHaveBeenCalled();
  });

  it('never calls fetch for status or catalog', async () => {
    const fetchSpy = vi.fn();
    vi.stubGlobal('fetch', fetchSpy);
    await mockOpencode.getVersionStatus();
    await mockOpencode.getVersionCatalog();
    expect(fetchSpy).not.toHaveBeenCalled();
  });

  it('persists the chosen version source, resolves priorities and isolates returned status', async () => {
    const saved = await mockOpencode.saveVersionSource('system');
    expect(saved.ok).toBe(true);
    const source = await mockOpencode.getSourceStatus();
    expect(source.ok && source.data.versionSource.mode).toBe('system');
    expect(source.ok && source.data.versionSource.effective).toBe('none');
    expect(source.ok && source.data.versionSource.resolvedByMode).toEqual({
      auto: 'host',
      host: 'host',
      system: 'none',
    });

    if (source.ok) {
      source.data.versionSource.mode = 'host';
      source.data.versionSource.resolvedByMode.auto = 'none';
    }
    const fresh = await mockOpencode.getSourceStatus();
    expect(fresh.ok && fresh.data.versionSource.mode).toBe('system');
    expect(fresh.ok && fresh.data.versionSource.resolvedByMode.auto).toBe('host');

    await mockOpencode.saveVersionSource('host');
    const host = await mockOpencode.getSourceStatus();
    expect(host.ok && host.data.versionSource.effective).toBe('host');

    await mockOpencode.saveVersionSource('auto');
    const auto = await mockOpencode.getSourceStatus();
    expect(auto.ok && auto.data.versionSource.effective).toBe('host');
  });
});
