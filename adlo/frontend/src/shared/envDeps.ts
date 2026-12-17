import type { EnvSourceMode, EnvStatus } from './ipc/env';
import rawManifest from './env-deps.json';

/**
 * Canonical environment dependency descriptors.
 *
 * `env-deps.json` is shared with the Rust backend (`adl-env` includes it at
 * compile time), so adding or changing a dependency capability is a one-file
 * data edit; providers still own their own detection/install implementations.
 */

export type EnvBackendDepKey = Exclude<
  keyof EnvStatus,
  'netprobe' | 'task' | 'dataDir' | 'dshReady'
>;
export type EnvDescriptorRowKey = EnvBackendDepKey | 'net';
type WireShape = 'dependency' | 'probe';
type DepBlock = 'runtime' | 'system';

interface HostedInstall {
  name: string;
  marker: string;
}

export interface EnvDepDescriptor {
  key: string;
  uiKey: string;
  wireShape: WireShape;
  block: DepBlock | null;
  labelKey: string;
  descKey: string;
  hintKey: string;
  missingStatusKey: string;
  officialUrl: string | null;
  officialLinkKey: string | null;
  sourceModes: readonly EnvSourceMode[];
  installable: boolean;
  versionless: boolean;
  baselineField: string | null;
  hosted: HostedInstall | null;
  runbook: string;
  detectable: boolean;
  recheckable: boolean;
}

interface EnvDepIndices {
  dependencyKeys: string[];
  detectableRowKeys: string[];
  installableKeys: string[];
  operableKeys: string[];
  versionlessKeys: string[];
  blockKeys: Record<DepBlock, string[]>;
}

const SOURCE_MODES: readonly EnvSourceMode[] = ['auto', 'system', 'host', 'custom'];
const WIRE_SHAPES: readonly WireShape[] = ['dependency', 'probe'];
const BLOCKS: readonly DepBlock[] = ['runtime', 'system'];

function asRecord(value: unknown, path: string): Record<string, unknown> {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    throw new Error(`${path}: expected object`);
  }
  return value as Record<string, unknown>;
}

function requiredField(record: Record<string, unknown>, field: string, path: string): unknown {
  if (!Object.hasOwn(record, field)) {
    throw new Error(`${path}.${field}: missing field`);
  }
  return record[field];
}

function readString(record: Record<string, unknown>, field: string, path: string): string {
  const value = requiredField(record, field, path);
  if (typeof value !== 'string' || value.length === 0) {
    throw new Error(`${path}.${field}: expected non-empty string`);
  }
  return value;
}

function readNullableString(
  record: Record<string, unknown>,
  field: string,
  path: string,
): string | null {
  const value = requiredField(record, field, path);
  if (value === null) {
    return null;
  }
  if (typeof value !== 'string' || value.length === 0) {
    throw new Error(`${path}.${field}: expected string or null`);
  }
  return value;
}

function readBoolean(record: Record<string, unknown>, field: string, path: string): boolean {
  const value = requiredField(record, field, path);
  if (typeof value !== 'boolean') {
    throw new Error(`${path}.${field}: expected boolean`);
  }
  return value;
}

function readEnum<T extends string>(value: unknown, allowed: readonly T[], path: string): T {
  if (typeof value !== 'string' || !(allowed as readonly string[]).includes(value)) {
    throw new Error(`${path}: expected one of ${allowed.join(', ')}`);
  }
  return value as T;
}

function readSourceModes(record: Record<string, unknown>, path: string): EnvSourceMode[] {
  const value = requiredField(record, 'sourceModes', path);
  if (!Array.isArray(value) || value.length === 0) {
    throw new Error(`${path}.sourceModes: expected non-empty array`);
  }
  const modes = value.map((mode, index) =>
    readEnum(mode, SOURCE_MODES, `${path}.sourceModes[${index}]`),
  );
  if (new Set(modes).size !== modes.length) {
    throw new Error(`${path}.sourceModes: duplicate mode`);
  }
  return modes;
}

function readHosted(record: Record<string, unknown>, path: string): HostedInstall | null {
  const value = requiredField(record, 'hosted', path);
  if (value === null) {
    return null;
  }
  const hosted = asRecord(value, `${path}.hosted`);
  return {
    name: readString(hosted, 'name', `${path}.hosted`),
    marker: readString(hosted, 'marker', `${path}.hosted`),
  };
}

function parseDescriptor(raw: unknown, index: number): EnvDepDescriptor {
  const path = `descriptors[${index}]`;
  const record = asRecord(raw, path);
  const key = readString(record, 'key', path);
  const wireShape = readEnum(
    requiredField(record, 'wireShape', path),
    WIRE_SHAPES,
    `${path}.wireShape`,
  );
  const rawBlock = requiredField(record, 'block', path);
  const block = rawBlock === null ? null : readEnum(rawBlock, BLOCKS, `${path}.block`);
  const sourceModes = readSourceModes(record, path);
  const officialUrl = readNullableString(record, 'officialUrl', path);
  const officialLinkKey = readNullableString(record, 'officialLinkKey', path);
  const baselineField = readNullableString(record, 'baselineField', path);
  const hosted = readHosted(record, path);
  const installable = readBoolean(record, 'installable', path);
  const versionless = readBoolean(record, 'versionless', path);
  const detectable = readBoolean(record, 'detectable', path);
  const recheckable = readBoolean(record, 'recheckable', path);
  const descriptor: EnvDepDescriptor = {
    key,
    uiKey: readString(record, 'uiKey', path),
    wireShape,
    block,
    labelKey: readString(record, 'labelKey', path),
    descKey: readString(record, 'descKey', path),
    hintKey: readString(record, 'hintKey', path),
    missingStatusKey: readString(record, 'missingStatusKey', path),
    officialUrl,
    officialLinkKey,
    sourceModes,
    installable,
    versionless,
    baselineField,
    hosted,
    runbook: readString(record, 'runbook', path),
    detectable,
    recheckable,
  };
  // Capability invariants keep the manifest honest without hiding provider
  // detection behavior: hosted / official link / baseline declarations must
  // agree with the source-mode and wire-shape flags they qualify.
  if ((hosted !== null) !== sourceModes.includes('host')) {
    throw new Error(`${path}: hosted presence must match host source mode`);
  }
  if ((officialUrl !== null) !== (officialLinkKey !== null)) {
    throw new Error(`${path}: officialUrl and officialLinkKey must be paired`);
  }
  if (installable && (hosted === null || wireShape !== 'dependency')) {
    throw new Error(`${path}: installable requires a hosted dependency section`);
  }
  if ((wireShape === 'dependency') !== (block !== null)) {
    throw new Error(`${path}: dependency sections need a display block; probes do not`);
  }
  if (wireShape === 'dependency' && versionless !== (baselineField === null)) {
    throw new Error(`${path}: versionless must match a null baselineField`);
  }
  if (wireShape === 'probe' && (baselineField !== null || recheckable)) {
    throw new Error(`${path}: probes cannot carry a baseline or be rechecked`);
  }
  return descriptor;
}

export function parseEnvDepDescriptors(raw: unknown): EnvDepDescriptor[] {
  if (!Array.isArray(raw) || raw.length === 0) {
    throw new Error('env dependency manifest: expected a non-empty array');
  }
  const descriptors = raw.map((entry, index) => parseDescriptor(entry, index));
  const keys = new Set<string>();
  const uiKeys = new Set<string>();
  for (const descriptor of descriptors) {
    if (keys.has(descriptor.key)) {
      throw new Error(`env dependency manifest: duplicate key ${descriptor.key}`);
    }
    keys.add(descriptor.key);
    if (uiKeys.has(descriptor.uiKey)) {
      throw new Error(`env dependency manifest: duplicate uiKey ${descriptor.uiKey}`);
    }
    uiKeys.add(descriptor.uiKey);
  }
  return descriptors;
}

export function deriveEnvDepIndices(descriptors: readonly EnvDepDescriptor[]): EnvDepIndices {
  return {
    dependencyKeys: descriptors
      .filter((descriptor) => descriptor.wireShape === 'dependency')
      .map((descriptor) => descriptor.key),
    detectableRowKeys: descriptors
      .filter((descriptor) => descriptor.detectable)
      .map((descriptor) => descriptor.uiKey),
    installableKeys: descriptors
      .filter((descriptor) => descriptor.installable)
      .map((descriptor) => descriptor.key),
    operableKeys: descriptors
      .filter(
        (descriptor) =>
          descriptor.sourceModes.includes('host') || descriptor.sourceModes.includes('custom'),
      )
      .map((descriptor) => descriptor.key),
    versionlessKeys: descriptors
      .filter((descriptor) => descriptor.versionless)
      .map((descriptor) => descriptor.key),
    blockKeys: {
      runtime: descriptors
        .filter((descriptor) => descriptor.block === 'runtime')
        .map((descriptor) => descriptor.key),
      system: descriptors
        .filter((descriptor) => descriptor.block === 'system')
        .map((descriptor) => descriptor.key),
    },
  };
}

export const ENV_DEP_DESCRIPTORS: readonly EnvDepDescriptor[] = parseEnvDepDescriptors(rawManifest);
const ENV_DEP_INDICES = deriveEnvDepIndices(ENV_DEP_DESCRIPTORS);

/** Backend dependency sections (wire shape `dependency`), settings/wizard order. */
export const ENV_DEPENDENCY_KEYS: readonly EnvBackendDepKey[] =
  ENV_DEP_INDICES.dependencyKeys as readonly EnvBackendDepKey[];
/** Diagnostic / row keys for detectable items (includes the network probe as `net`). */
export const ENV_DETECTABLE_ROW_KEYS: readonly EnvDescriptorRowKey[] =
  ENV_DEP_INDICES.detectableRowKeys as readonly EnvDescriptorRowKey[];
export const ENV_INSTALLABLE_KEYS: readonly EnvBackendDepKey[] =
  ENV_DEP_INDICES.installableKeys as readonly EnvBackendDepKey[];
export const ENV_OPERABLE_KEYS: readonly EnvBackendDepKey[] =
  ENV_DEP_INDICES.operableKeys as readonly EnvBackendDepKey[];
export const ENV_VERSIONLESS_KEYS: ReadonlySet<string> = new Set(ENV_DEP_INDICES.versionlessKeys);

const descriptorsByKey = new Map(
  ENV_DEP_DESCRIPTORS.map((descriptor) => [descriptor.key, descriptor]),
);
const descriptorsByRowKey = new Map(
  ENV_DEP_DESCRIPTORS.map((descriptor) => [descriptor.uiKey, descriptor]),
);

export function envDepDescriptorForKey(key: string): EnvDepDescriptor | undefined {
  return descriptorsByKey.get(key);
}

export function envDepDescriptorForRow(rowKey: string): EnvDepDescriptor | undefined {
  return descriptorsByRowKey.get(rowKey);
}

export function envDepKeysInBlock(block: DepBlock): EnvBackendDepKey[] {
  return ENV_DEP_INDICES.blockKeys[block] as EnvBackendDepKey[];
}

export function isEnvBackendDepKey(key: string): key is EnvBackendDepKey {
  return (ENV_DEPENDENCY_KEYS as readonly string[]).includes(key);
}

/** Wire-shape validation: dependency sections expose a boolean `meetsBaseline`; probes are objects. */
export function isWellFormedEnvDepSection(descriptor: EnvDepDescriptor, value: unknown): boolean {
  if (typeof value !== 'object' || value === null) {
    return false;
  }
  if (descriptor.wireShape === 'dependency') {
    return typeof (value as { meetsBaseline?: unknown }).meetsBaseline === 'boolean';
  }
  return true;
}
