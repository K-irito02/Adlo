import { describe, expect, it } from 'vitest';
import {
  DSH_CATALOG_POLICY,
  localVersionStatus,
  OPENCODE_CATALOG_POLICY,
  parsePackumentCatalog,
  compareSemver,
} from '../harnessRules';

describe('parsePackumentCatalog', () => {
  it('keeps latest 50 stable and latest 50 beta and excludes legacy 0.1.0-beta3', () => {
    const versions: Record<string, unknown> = {};
    for (let i = 1; i <= 60; i += 1) {
      versions[`1.0.${i}`] = {};
    }
    for (let i = 1; i <= 55; i += 1) {
      versions[`0.0.0-beta-202608${String(i).padStart(4, '0')}`] = {};
    }
    versions['0.1.0-beta3'] = {};
    versions['0.0.0-dev-202610280534'] = {};
    const catalog = parsePackumentCatalog(
      {
        'dist-tags': { latest: '1.0.60', beta: '0.0.0-beta-2026080055' },
        versions,
        time: {},
      },
      OPENCODE_CATALOG_POLICY,
    );
    expect(catalog.stable).toHaveLength(50);
    expect(catalog.stable[0].version).toBe('1.0.60');
    expect(catalog.prerelease).toHaveLength(50);
    expect(catalog.prerelease[0].version).toBe('0.0.0-beta-2026080055');
    expect(catalog.prerelease.some((hit) => hit.version === '0.1.0-beta3')).toBe(false);
    expect(catalog.latestPrerelease).toBe('0.0.0-beta-2026080055');
  });

  it('uses dist-tags.latest only when it lands in the stable bucket', () => {
    const stable = parsePackumentCatalog(
      {
        'dist-tags': { latest: '1.0.1' },
        versions: { '1.0.1': {}, '1.0.2': {} },
        time: {},
      },
      OPENCODE_CATALOG_POLICY,
    );
    expect(stable.latestStable).toBe('1.0.1');
    const prereleaseTag = parsePackumentCatalog(
      {
        'dist-tags': { latest: '0.0.0-beta-202601010000' },
        versions: { '1.0.0': {}, '0.0.0-beta-202601010000': {} },
        time: {},
      },
      OPENCODE_CATALOG_POLICY,
    );
    expect(prereleaseTag.latestStable).toBe('1.0.0');
  });

  it('accepts malformed JSON values like Rust parse_catalog (empty catalog)', () => {
    expect(parsePackumentCatalog(null, DSH_CATALOG_POLICY)).toEqual({
      stable: [],
      prerelease: [],
      latestStable: null,
      latestPrerelease: null,
    });
    expect(parsePackumentCatalog({}, DSH_CATALOG_POLICY)).toEqual({
      stable: [],
      prerelease: [],
      latestStable: null,
      latestPrerelease: null,
    });
  });

  it('rejects invalid semver keys instead of silently normalizing them', () => {
    const catalog = parsePackumentCatalog(
      {
        versions: {
          '1.0.0': {},
          ' 1.2.3 ': {},
          '01.2.3': {},
          '1.0.0-beta.01': {},
          '1.0.0+build.01': {},
        },
        time: { '1.0.0+build.01': '2026-01-01T00:00:00.000Z' },
      },
      DSH_CATALOG_POLICY,
    );
    expect(catalog.stable.map((hit) => hit.version)).toEqual(['1.0.0+build.01', '1.0.0']);
    expect(catalog.stable[0].publishedAt).toBe('2026-01-01T00:00:00.000Z');
  });
});

describe('compareSemver', () => {
  it('rejects invalid semantics only through parsing while ordering valid pairs', () => {
    expect(compareSemver('1.19.5', '1.19.5')).toBe(0);
    expect(compareSemver('1.19.4', '1.19.5')).toBeLessThan(0);
    expect(compareSemver('0.0.0-beta-202608110326', '0.0.0-beta-202608110357')).toBeLessThan(0);
  });
});

describe('localVersionStatus', () => {
  it('marks prerelease channel unknown and clears remote fields like Rust local_version_status_for', () => {
    expect(localVersionStatus('1.19.5', ['1.19.5'])).toEqual({
      currentSelected: '1.19.5',
      installed: ['1.19.5'],
      latestAvailable: null,
      hasUpdate: false,
      prereleaseAvailable: null,
      hasPrereleaseUpdate: false,
      prereleaseUnknown: true,
    });
  });
});
