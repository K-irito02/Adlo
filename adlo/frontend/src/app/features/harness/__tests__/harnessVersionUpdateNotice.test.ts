import { describe, expect, it } from 'vitest';
import type { HarnessVersionCatalog, HarnessVersionStatus } from '../harnessVersionBridge';
import { compareHarnessVersions, pickHarnessUpdateCandidate } from '../harnessVersionUpdateNotice';

function status(overrides: Partial<HarnessVersionStatus> = {}): HarnessVersionStatus {
  return {
    currentSelected: '1.0.0',
    installed: ['1.0.0'],
    latestAvailable: '1.2.0',
    hasUpdate: true,
    prereleaseAvailable: '1.3.0-rc.1',
    hasPrereleaseUpdate: true,
    prereleaseUnknown: false,
    ...overrides,
  };
}

function catalog(stableAt: string | null, prereleaseAt: string | null): HarnessVersionCatalog {
  return {
    stable: [{ version: '1.2.0', publishedAt: stableAt }],
    prerelease: [{ version: '1.3.0-rc.1', publishedAt: prereleaseAt }],
    latestStable: '1.2.0',
    latestPrerelease: '1.3.0-rc.1',
  };
}

describe('compareHarnessVersions', () => {
  it('orders releases, prereleases and numeric identifiers', () => {
    expect(compareHarnessVersions('1.2.0', '1.10.0')).toBeLessThan(0);
    expect(compareHarnessVersions('2.0.0', '2.0.0-rc.1')).toBeGreaterThan(0);
    expect(compareHarnessVersions('2.0.0-rc.2', '2.0.0-rc.10')).toBeLessThan(0);
    expect(compareHarnessVersions('2.0.0-alpha.1', '2.0.0-beta.1')).toBeLessThan(0);
    expect(compareHarnessVersions('bogus', '1.0.0')).toBeNull();
    // 空段/空串不是合法版本，不能被 Number('') === 0 当成 0。
    expect(compareHarnessVersions('1..2', '1.0.0')).toBeNull();
    expect(compareHarnessVersions('', '1.0.0')).toBeNull();
  });
});

describe('pickHarnessUpdateCandidate', () => {
  it('returns the only channel that has an update', () => {
    expect(
      pickHarnessUpdateCandidate(
        status({ hasPrereleaseUpdate: false, prereleaseAvailable: null }),
        null,
      ),
    ).toEqual({ channel: 'stable', version: '1.2.0' });
    expect(
      pickHarnessUpdateCandidate(status({ hasUpdate: false, latestAvailable: null }), null),
    ).toEqual({ channel: 'prerelease', version: '1.3.0-rc.1' });
    expect(
      pickHarnessUpdateCandidate(
        status({ hasUpdate: false, latestAvailable: null, hasPrereleaseUpdate: false }),
        null,
      ),
    ).toBeNull();
  });

  it('keeps only the later channel by publish time', () => {
    expect(
      pickHarnessUpdateCandidate(status(), catalog('2026-03-01T00:00:00Z', '2026-02-01T00:00:00Z')),
    ).toEqual({ channel: 'stable', version: '1.2.0' });
    expect(
      pickHarnessUpdateCandidate(status(), catalog('2026-02-01T00:00:00Z', '2026-03-01T00:00:00Z')),
    ).toEqual({ channel: 'prerelease', version: '1.3.0-rc.1' });
  });

  it('falls back to version order when publish times are missing on either side', () => {
    // 预发布版本号更高 → 提示预发布（避免把更旧的正式版说成最新）。
    expect(pickHarnessUpdateCandidate(status(), catalog(null, null))).toEqual({
      channel: 'prerelease',
      version: '1.3.0-rc.1',
    });
    expect(
      pickHarnessUpdateCandidate(
        status({ latestAvailable: '2.0.0', prereleaseAvailable: '1.3.0-rc.1' }),
        catalog(null, null),
      ),
    ).toEqual({ channel: 'stable', version: '2.0.0' });
    // 只有单侧有时间时不能直接选有时间的一侧：仍按版本序兜底。
    expect(pickHarnessUpdateCandidate(status(), catalog('2026-03-01T00:00:00Z', null))).toEqual({
      channel: 'prerelease',
      version: '1.3.0-rc.1',
    });
    expect(
      pickHarnessUpdateCandidate(
        status({ latestAvailable: '2.0.0', prereleaseAvailable: '1.3.0-rc.1' }),
        catalog(null, '2026-03-01T00:00:00Z'),
      ),
    ).toEqual({ channel: 'stable', version: '2.0.0' });
  });

  it('treats equal publish times as stable-first', () => {
    const at = '2026-03-01T00:00:00Z';
    expect(pickHarnessUpdateCandidate(status(), catalog(at, at))).toEqual({
      channel: 'stable',
      version: '1.2.0',
    });
  });
});
