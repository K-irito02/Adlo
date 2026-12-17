import type {
  DshEffectiveSource,
  DshResolvedSource,
  DshVersionCatalog,
  DshVersionInfo,
  DshVersionSourceMode,
  DshVersionStatus,
} from '../shared/ipc/dsh';

/**
 * Pure harness-version rules shared by the browser mock bridges.
 *
 * These mirror `crates/harness-version/src/lib.rs` (`parse_catalog`,
 * `merge_catalog`, `get_version_status_for_lines`, `resolve_effective_source`)
 * and the semver crate ordering. Mock state mutation stays in `mock-*.ts`;
 * this module only evaluates immutable inputs. Shared fixtures in
 * `__fixtures__/harness-rules-parity.json` are also consumed by the Rust tests
 * so both sides fail together when rules drift (ADR-0042 decision 2).
 */

export interface CatalogPolicy {
  stableLimit: number | null;
  prereleaseLimit: number | null;
  prereleasePrefix: string | null;
}

export const DSH_CATALOG_POLICY: CatalogPolicy = {
  stableLimit: null,
  prereleaseLimit: null,
  prereleasePrefix: null,
};

export const OPENCODE_CATALOG_POLICY: CatalogPolicy = {
  stableLimit: 50,
  prereleaseLimit: 50,
  prereleasePrefix: 'beta-',
};

interface ParsedSemver {
  major: string;
  minor: string;
  patch: string;
  pre: string[];
  build: string[];
}

const SEMVER_RE =
  /^([0-9]+)\.([0-9]+)\.([0-9]+)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?(?:\+([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/;
const U64_MAX = '18446744073709551615';
const ZERO_SEMVER: ParsedSemver = { major: '0', minor: '0', patch: '0', pre: [], build: [] };
const NUMERIC_RE = /^[0-9]+$/;

function stripLeadingZeros(raw: string): string {
  return raw.replace(/^0+/, '');
}

function compareUnsignedDecimal(a: string, b: string): number {
  if (a.length !== b.length) {
    return a.length < b.length ? -1 : 1;
  }
  if (a === b) {
    return 0;
  }
  return a < b ? -1 : 1;
}

/** Strip leading zeros and reject values outside Rust `u64` range. */
function normalizeU64(raw: string): string | null {
  if (!NUMERIC_RE.test(raw)) {
    return null;
  }
  const normalized = stripLeadingZeros(raw) || '0';
  if (normalized.length > U64_MAX.length) {
    return null;
  }
  if (normalized.length === U64_MAX.length && normalized > U64_MAX) {
    return null;
  }
  return normalized;
}

function parseCoreNumeric(raw: string): string | null {
  if (raw.length > 1 && raw.startsWith('0')) {
    return null;
  }
  return normalizeU64(raw);
}

function parseSemver(version: string): ParsedSemver | null {
  const match = SEMVER_RE.exec(version);
  if (!match) {
    return null;
  }
  const major = parseCoreNumeric(match[1]);
  const minor = parseCoreNumeric(match[2]);
  const patch = parseCoreNumeric(match[3]);
  if (major === null || minor === null || patch === null) {
    return null;
  }
  const pre = match[4] ? match[4].split('.') : [];
  const preValid = pre.every(
    (identifier) =>
      !NUMERIC_RE.test(identifier) ||
      identifier === '0' ||
      !identifier.startsWith('0'),
  );
  if (!preValid) {
    return null;
  }
  return {
    major,
    minor,
    patch,
    pre,
    build: match[5] ? match[5].split('.') : [],
  };
}

function comparePreIdentifier(a: string, b: string): number {
  const aNumeric = NUMERIC_RE.test(a);
  const bNumeric = NUMERIC_RE.test(b);
  if (aNumeric && bNumeric) {
    return compareUnsignedDecimal(stripLeadingZeros(a) || '0', stripLeadingZeros(b) || '0');
  }
  if (aNumeric) {
    return -1;
  }
  if (bNumeric) {
    return 1;
  }
  if (a === b) {
    return 0;
  }
  return a < b ? -1 : 1;
}

function comparePreAt(a: string[], b: string[], index: number): number {
  const left = a[index];
  const right = b[index];
  if (left === undefined && right === undefined) {
    return 0;
  }
  if (left === undefined) {
    return -1;
  }
  if (right === undefined) {
    return 1;
  }
  const diff = comparePreIdentifier(left, right);
  return diff !== 0 ? diff : comparePreAt(a, b, index + 1);
}

/** Mirrors `semver::Prerelease::cmp`: empty (stable) sorts above any prerelease. */
function comparePrerelease(a: string[], b: string[]): number {
  if (a.length === 0 && b.length === 0) {
    return 0;
  }
  if (a.length === 0) {
    return 1;
  }
  if (b.length === 0) {
    return -1;
  }
  return comparePreAt(a, b, 0);
}

function compareBuildIdentifier(a: string, b: string): number {
  const aNumeric = NUMERIC_RE.test(a);
  const bNumeric = NUMERIC_RE.test(b);
  if (aNumeric && bNumeric) {
    const numeric = compareUnsignedDecimal(stripLeadingZeros(a), stripLeadingZeros(b));
    if (numeric !== 0) {
      return numeric;
    }
    if (a.length === b.length) {
      return 0;
    }
    return a.length < b.length ? -1 : 1;
  }
  if (aNumeric) {
    return -1;
  }
  if (bNumeric) {
    return 1;
  }
  if (a === b) {
    return 0;
  }
  return a < b ? -1 : 1;
}

function compareBuildAt(a: string[], b: string[], index: number): number {
  const left = a[index];
  const right = b[index];
  if (left === undefined && right === undefined) {
    return 0;
  }
  if (left === undefined) {
    return -1;
  }
  if (right === undefined) {
    return 1;
  }
  const diff = compareBuildIdentifier(left, right);
  return diff !== 0 ? diff : compareBuildAt(a, b, index + 1);
}

function compareBuildMetadata(a: string[], b: string[]): number {
  if (a.length === 0 && b.length === 0) {
    return 0;
  }
  if (a.length === 0) {
    return -1;
  }
  if (b.length === 0) {
    return 1;
  }
  return compareBuildAt(a, b, 0);
}

/** `semver::Version::cmp` field order: major/minor/patch, pre, build. */
function compareParsedSemver(a: ParsedSemver, b: ParsedSemver): number {
  const core =
    compareUnsignedDecimal(a.major, b.major) ||
    compareUnsignedDecimal(a.minor, b.minor) ||
    compareUnsignedDecimal(a.patch, b.patch);
  if (core !== 0) {
    return core;
  }
  const pre = comparePrerelease(a.pre, b.pre);
  if (pre !== 0) {
    return pre;
  }
  return compareBuildMetadata(a.build, b.build);
}

/** Unparsable values compare as `0.0.0` (Rust `semver_key`/`by_version` fallback). */
export function compareSemver(a: string, b: string): number {
  const parsedA = parseSemver(a) ?? ZERO_SEMVER;
  const parsedB = parseSemver(b) ?? ZERO_SEMVER;
  return compareParsedSemver(parsedA, parsedB);
}

function semverIsNewer(current: string | null, latest: string | null): boolean {
  if (latest === null) {
    return false;
  }
  if (current === null) {
    return true;
  }
  const parsedCurrent = parseSemver(current);
  const parsedLatest = parseSemver(latest);
  if (!parsedCurrent || !parsedLatest) {
    return false;
  }
  return compareParsedSemver(parsedLatest, parsedCurrent) > 0;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function readPublishedAt(times: Record<string, unknown> | null, version: string): string | null {
  const value = times?.[version];
  return typeof value === 'string' ? value : null;
}

function limitBucket<T>(items: T[], limit: number | null): T[] {
  return limit === null ? items : items.slice(0, limit);
}

interface VersionEntry {
  version: string;
  parsed: ParsedSemver;
  bucket: 'stable' | 'prerelease';
}

/**
 * `adl_harness_version::lib.rs::parse_catalog`: stable = empty `pre`;
 * prerelease filtered by policy prefix; each bucket semver-desc and limited.
 * `latestStable` prefers `dist-tags.latest` only when it lands in the stable
 * bucket; `latestPrerelease` is the prerelease bucket head per ADR-0042.
 */
export function parsePackumentCatalog(json: unknown, policy: CatalogPolicy): DshVersionCatalog {
  const record = isRecord(json) ? json : {};
  const versions = isRecord(record.versions) ? record.versions : {};
  const times = isRecord(record.time) ? record.time : null;
  const tags = isRecord(record['dist-tags']) ? record['dist-tags'] : null;
  const entries = Object.keys(versions).flatMap<VersionEntry>((version) => {
    const parsed = parseSemver(version);
    if (!parsed) {
      return [];
    }
    if (parsed.pre.length === 0) {
      return [{ version, parsed, bucket: 'stable' }];
    }
    const prereleaseText = parsed.pre.join('.');
    if (policy.prereleasePrefix !== null && !prereleaseText.startsWith(policy.prereleasePrefix)) {
      return [];
    }
    return [{ version, parsed, bucket: 'prerelease' }];
  });
  const byDesc = (a: VersionEntry, b: VersionEntry) =>
    compareParsedSemver(b.parsed, a.parsed);
  const toInfo = (entry: VersionEntry): DshVersionInfo => ({
    version: entry.version,
    publishedAt: readPublishedAt(times, entry.version),
  });
  const stableInfos = limitBucket(
    entries.filter((entry) => entry.bucket === 'stable').sort(byDesc),
    policy.stableLimit,
  ).map(toInfo);
  const prereleaseInfos = limitBucket(
    entries.filter((entry) => entry.bucket === 'prerelease').sort(byDesc),
    policy.prereleaseLimit,
  ).map(toInfo);
  const tagLatest = typeof tags?.['latest'] === 'string' ? tags['latest'] : null;
  const latestStable =
    tagLatest !== null && stableInfos.some((info) => info.version === tagLatest)
      ? tagLatest
      : (stableInfos[0]?.version ?? null);
  return {
    stable: stableInfos,
    prerelease: prereleaseInfos,
    latestStable,
    latestPrerelease: prereleaseInfos[0]?.version ?? null,
  };
}

function maxSemver(a: string | null, b: string | null): string | null {
  if (a === null) {
    return b;
  }
  if (b === null) {
    return a;
  }
  const parsedA = parseSemver(a);
  const parsedB = parseSemver(b);
  if (!parsedA || !parsedB) {
    return a;
  }
  return compareParsedSemver(parsedB, parsedA) > 0 ? b : a;
}

/**
 * `merge_catalog`: concatenate buckets, semver-desc sort + dedupe by version
 * (first entry wins), and take the newer per-leg `latestStable` /
 * `latestPrerelease` with `max_semver` semantics (does not recompute bucket head).
 */
export function mergeCatalogs(catalogs: readonly DshVersionCatalog[]): DshVersionCatalog {
  const dedupe = <T extends { version: string }>(items: T[]): T[] => {
    const seen = new Set<string>();
    return items.filter((item) => {
      if (seen.has(item.version)) {
        return false;
      }
      seen.add(item.version);
      return true;
    });
  };
  const stable = dedupe(
    catalogs.flatMap((catalog) => catalog.stable).sort((a, b) => compareSemver(b.version, a.version)),
  );
  const prerelease = dedupe(
    catalogs
      .flatMap((catalog) => catalog.prerelease)
      .sort((a, b) => compareSemver(b.version, a.version)),
  );
  return {
    stable,
    prerelease,
    latestStable: catalogs.reduce<string | null>(
      (latest, catalog) => maxSemver(latest, catalog.latestStable),
      null,
    ),
    latestPrerelease: catalogs.reduce<string | null>(
      (latest, catalog) => maxSemver(latest, catalog.latestPrerelease),
      null,
    ),
  };
}

function resolveStableLatest(catalog: DshVersionCatalog, distTagLatest: string | null): string | null {
  if (catalog.latestStable !== null) {
    return catalog.latestStable;
  }
  if (distTagLatest === null) {
    return null;
  }
  const parsed = parseSemver(distTagLatest);
  return parsed && parsed.pre.length === 0 ? distTagLatest : null;
}

function verTokens(version: string): string[] {
  const core = version.split('-')[0] ?? version;
  return core.split('.').flatMap((token) => {
    const numeric = normalizeU64(token);
    return numeric === null ? [] : [numeric];
  });
}

function compareTokenAt(current: string[], latest: string[], index: number, len: number): number {
  if (index === len) {
    return 0;
  }
  const diff = compareUnsignedDecimal(current[index] ?? '0', latest[index] ?? '0');
  return diff !== 0 ? diff : compareTokenAt(current, latest, index + 1, len);
}

function latestIsNewerTokens(current: string, latest: string): boolean {
  const currentTokens = verTokens(current);
  const latestTokens = verTokens(latest);
  return (
    compareTokenAt(latestTokens, currentTokens, 0, Math.max(currentTokens.length, latestTokens.length)) >
    0
  );
}

interface VersionStatusInput {
  currentSelected: string | null;
  installed: readonly string[];
  /** `null` models a failed catalog fetch; callers surface `prereleaseUnknown`. */
  catalog: DshVersionCatalog | null;
  /** All package lines succeeded; default true. Partial failure sets false. */
  catalogComplete?: boolean;
  /** Max dist-tag `latest` across package lines (may point at a prerelease). */
  distLatest?: string | null;
}

/**
 * `get_version_status_for_lines` pure status resolution:
 * - catalog available: stable channel uses catalog bucket (or stable dist-tag
 *   fallback); partial line failure merges dist-tag latest and marks prerelease
 *   unknown; prerelease update requires a complete catalog.
 * - catalog unavailable: stable channel falls back to dist-tag latest with
 *   numeric-token comparison; prerelease channel is unknown
 *   (`prereleaseAvailable: null`, `prereleaseUnknown: true`). Both missing
 *   yields `null` (Rust `Err(Network)`).
 */
export function resolveVersionStatus(input: VersionStatusInput): DshVersionStatus | null {
  const installed = [...input.installed];
  if (input.catalog === null) {
    const distLatest = input.distLatest ?? null;
    if (distLatest === null) {
      return null;
    }
    const hasUpdate =
      input.currentSelected === null
        ? true
        : latestIsNewerTokens(input.currentSelected, distLatest);
    return {
      currentSelected: input.currentSelected,
      installed,
      latestAvailable: distLatest,
      hasUpdate,
      prereleaseAvailable: null,
      hasPrereleaseUpdate: false,
      prereleaseUnknown: true,
    };
  }
  const complete = input.catalogComplete ?? true;
  const distLatest = input.distLatest ?? null;
  const catalogLatest = resolveStableLatest(input.catalog, distLatest);
  const distStable =
    distLatest !== null && parseSemver(distLatest)?.pre.length === 0 ? distLatest : null;
  const latest = complete ? catalogLatest : maxSemver(catalogLatest, distStable);
  const prerelease = input.catalog.latestPrerelease;
  return {
    currentSelected: input.currentSelected,
    installed,
    latestAvailable: latest,
    hasUpdate: semverIsNewer(input.currentSelected, latest),
    prereleaseAvailable: prerelease,
    hasPrereleaseUpdate: complete && semverIsNewer(input.currentSelected, prerelease),
    prereleaseUnknown: !complete,
  };
}

/** `local_version_status_for`: local-only status marks the remote channels unknown. */
export function localVersionStatus(
  currentSelected: string | null,
  installed: readonly string[],
): DshVersionStatus {
  return {
    currentSelected,
    installed: [...installed],
    latestAvailable: null,
    hasUpdate: false,
    prereleaseAvailable: null,
    hasPrereleaseUpdate: false,
    prereleaseUnknown: true,
  };
}

interface SourceAvailability {
  hasRunning: boolean;
  hasHost: boolean;
  hasSystem: boolean;
}

/**
 * `resolve_effective_source`: running has highest priority; auto prefers host then
 * system; forced host/system missing yields none (no silent downgrade).
 */
export function resolveEffectiveSource(
  mode: DshVersionSourceMode,
  availability: SourceAvailability,
): DshEffectiveSource {
  if (availability.hasRunning) {
    return 'running';
  }
  if (mode === 'host') {
    return availability.hasHost ? 'host' : 'none';
  }
  if (mode === 'system') {
    return availability.hasSystem ? 'system' : 'none';
  }
  if (availability.hasHost) {
    return 'host';
  }
  return availability.hasSystem ? 'system' : 'none';
}

interface VersionSourceInput {
  mode: DshVersionSourceMode;
  currentSelected: string | null;
  installed: readonly string[];
  hasRunning?: boolean;
  hasSystem: boolean;
}

interface ResolvedVersionSource<TEffective extends DshEffectiveSource = DshEffectiveSource> {
  mode: DshVersionSourceMode;
  effective: TEffective;
  resolvedByMode: Record<DshVersionSourceMode, DshResolvedSource>;
  hostVersion: string | null;
}

/**
 * Builds the `versionSource` wire block from local snapshot availability.
 * `resolvedByMode` ignores running (preference resolution for UI visibility);
 * `effective` includes running priority like Rust source resolution.
 */
export function resolveVersionSource(
  input: VersionSourceInput & { hasRunning: true },
): ResolvedVersionSource<'running'>;
export function resolveVersionSource(
  input: VersionSourceInput & { hasRunning?: false },
): ResolvedVersionSource<DshResolvedSource>;
export function resolveVersionSource(input: VersionSourceInput): ResolvedVersionSource;
export function resolveVersionSource(input: VersionSourceInput): ResolvedVersionSource {
  const hasHost = input.currentSelected !== null && input.installed.includes(input.currentSelected);
  const resolveMode = (mode: DshVersionSourceMode): DshResolvedSource => {
    const resolved = resolveEffectiveSource(mode, {
      hasRunning: false,
      hasHost,
      hasSystem: input.hasSystem,
    });
    return resolved === 'running' ? 'none' : resolved;
  };
  return {
    mode: input.mode,
    effective: input.hasRunning === true ? 'running' : resolveMode(input.mode),
    resolvedByMode: {
      auto: resolveMode('auto'),
      host: resolveMode('host'),
      system: resolveMode('system'),
    },
    hostVersion: hasHost ? input.currentSelected : null,
  };
}
