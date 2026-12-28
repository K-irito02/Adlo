import { describe, expect, it } from 'vitest';
import { mockDsh } from '../mock-dsh';

describe('mockDsh', () => {
  it('derives version status from the catalog with bucket-head prerelease', async () => {
    const status = await mockDsh.getVersionStatus();
    expect(status.ok && status.data).toMatchObject({
      currentSelected: '0.1.0-rc.8',
      installed: ['0.1.0-rc.8', '0.1.0-rc.7'],
      latestAvailable: '0.2.0',
      hasUpdate: true,
      prereleaseAvailable: '0.2.1-rc.2',
      hasPrereleaseUpdate: true,
      prereleaseUnknown: false,
    });
    const catalog = await mockDsh.getVersionCatalog();
    expect(catalog.ok).toBe(true);
    if (!catalog.ok) {
      return;
    }
    expect(catalog.data.stable.map((hit) => hit.version)).toEqual(['0.2.0', '0.1.0']);
    expect(catalog.data.prerelease.map((hit) => hit.version)).toEqual([
      '0.2.1-rc.2',
      '0.2.1-rc.1',
    ]);
    expect(catalog.data.latestStable).toBe('0.2.0');
    expect(catalog.data.latestPrerelease).toBe('0.2.1-rc.2');
    expect(catalog.data.prerelease[0].publishedAt).toBe('2026-10-17T08:36:31.000Z');
  });

  it('recomputes update flags after installing a different version', async () => {
    const installed = await mockDsh.installVersion('0.2.0');
    expect(installed).toEqual({ ok: true, data: '0.2.0' });
    const status = await mockDsh.getVersionStatus();
    expect(status.ok && status.data).toMatchObject({
      currentSelected: '0.2.0',
      latestAvailable: '0.2.0',
      hasUpdate: false,
      prereleaseAvailable: '0.2.1-rc.2',
      hasPrereleaseUpdate: true,
      prereleaseUnknown: false,
    });
    await mockDsh.uninstall('0.2.0');
    const restored = await mockDsh.getVersionStatus();
    expect(restored.ok && restored.data.currentSelected).toBe('0.1.0-rc.8');
  });

  it('resolves source priority with forced modes never silently downgrading', async () => {
    const snapshot = await mockDsh.getSettingsSnapshot();
    expect(snapshot.ok && snapshot.data.sourceStatus?.versionSource).toMatchObject({
      mode: 'auto',
      effective: 'host',
      resolvedByMode: { auto: 'host', host: 'host', system: 'system' },
      hostVersion: '0.1.0-rc.8',
    });

    await mockDsh.saveSourceConfig({ version_source: 'host' });
    const hostMode = await mockDsh.getSourceStatus();
    expect(hostMode.ok && hostMode.data.versionSource.effective).toBe('host');

    await mockDsh.uninstall('0.1.0-rc.8');
    await mockDsh.uninstall('0.1.0-rc.7');
    const noHost = await mockDsh.getSourceStatus();
    expect(noHost.ok && noHost.data.versionSource).toMatchObject({
      mode: 'host',
      effective: 'none',
      resolvedByMode: { auto: 'system', host: 'none', system: 'system' },
      hostVersion: null,
    });

    await mockDsh.saveSourceConfig({ version_source: 'auto' });
    const auto = await mockDsh.getSourceStatus();
    expect(auto.ok && auto.data.versionSource.effective).toBe('system');

    await mockDsh.saveSourceConfig({ version_source: 'system' });
    const system = await mockDsh.getSourceStatus();
    expect(system.ok && system.data.versionSource.effective).toBe('system');

    await mockDsh.installVersion('0.1.0-rc.8');
    await mockDsh.installVersion('0.1.0-rc.7', false);
    await mockDsh.saveSourceConfig({ version_source: 'auto' });
  });

  it('open/restart 后 mock 运行状态变为运行中（预览模式状态可变化）', async () => {
    const opened = await mockDsh.open();
    expect(opened.ok).toBe(true);
    const running = await mockDsh.getRunning();
    expect(running.ok && running.data.running).toMatchObject({
      port: 3080,
      managed: true,
    });
    expect(running.ok && running.data.starting).toBe(false);

    const snapshot = await mockDsh.getSettingsSnapshot();
    expect(snapshot.ok && snapshot.data.sourceStatus?.running).not.toBeNull();
    expect(snapshot.ok && snapshot.data.sourceStatus?.versionSource.effective).toBe('running');
  });
});
