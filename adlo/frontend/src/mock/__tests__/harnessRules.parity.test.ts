import { describe, expect, it } from 'vitest';
import rawFixture from '../__fixtures__/harness-rules-parity.json';
import {
  compareSemver,
  DSH_CATALOG_POLICY,
  mergeCatalogs,
  OPENCODE_CATALOG_POLICY,
  parsePackumentCatalog,
  resolveEffectiveSource,
  resolveVersionStatus,
  type CatalogPolicy,
} from '../harnessRules';
import type { DshVersionSourceMode } from '../../shared/ipc/dsh';

function policyFor(name: string): CatalogPolicy {
  if (name === 'opencode') {
    return OPENCODE_CATALOG_POLICY;
  }
  if (name === 'dsh') {
    return DSH_CATALOG_POLICY;
  }
  throw new Error(`unknown catalog policy: ${name}`);
}

function sourceMode(value: string): DshVersionSourceMode {
  if (value === 'auto' || value === 'host' || value === 'system') {
    return value;
  }
  throw new Error(`unknown version source mode: ${value}`);
}

describe('harness rules fixture parity (Rust adl-harness-version)', () => {
  it('parses every fixed npm packument fixture like Rust parse_catalog', () => {
    for (const entry of rawFixture.catalogCases) {
      const actual = parsePackumentCatalog(entry.packument, policyFor(entry.policy));
      expect(actual, entry.name).toEqual(entry.expected);
    }
  });

  it('merges package-line catalogs like Rust merge_catalog', () => {
    for (const entry of rawFixture.mergeCases) {
      const policy = policyFor(entry.policy);
      const catalogs = entry.packuments.map((packument) =>
        parsePackumentCatalog(packument, policy),
      );
      const actual = mergeCatalogs(catalogs);
      expect(actual, entry.name).toEqual(entry.expected);
    }
  });

  it('resolves version status including catalog-unavailable fallback', () => {
    for (const entry of rawFixture.statusCases) {
      const input = entry.input;
      const actual = resolveVersionStatus({
        currentSelected: input.currentSelected,
        installed: input.installed,
        catalog: input.catalog,
        catalogComplete: 'catalogComplete' in input ? input.catalogComplete : undefined,
        distLatest: input.distLatest,
      });
      expect(actual, entry.name).toEqual(entry.expected);
    }
  });

  it('resolves effective source modes like Rust resolve_effective_source', () => {
    for (const entry of rawFixture.sourceModes) {
      const actual = resolveEffectiveSource(sourceMode(entry.mode), {
        hasRunning: entry.hasRunning,
        hasHost: entry.hasHost,
        hasSystem: entry.hasSystem,
      });
      expect(actual, `${entry.mode} r=${entry.hasRunning} h=${entry.hasHost} s=${entry.hasSystem}`).toBe(
        entry.expected,
      );
    }
  });

  it('orders semver values like the Rust semver crate', () => {
    for (const entry of rawFixture.semverCases) {
      const actual = Math.sign(compareSemver(entry.a, entry.b));
      expect(actual, `${entry.a} vs ${entry.b}`).toBe(entry.expected);
    }
  });
});
