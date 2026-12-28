import { describe, expect, it } from 'vitest';
import {
  ENV_DEP_DESCRIPTORS,
  ENV_DEPENDENCY_KEYS,
  ENV_DETECTABLE_ROW_KEYS,
  ENV_INSTALLABLE_KEYS,
  ENV_OPERABLE_KEYS,
  deriveEnvDepIndices,
  envDepDescriptorForRow,
  envDepKeysInBlock,
  isEnvBackendDepKey,
  isWellFormedEnvDepSection,
  parseEnvDepDescriptors,
  type EnvDepDescriptor,
} from './envDeps';

function cloneDescriptor(descriptor: EnvDepDescriptor): Record<string, unknown> {
  return JSON.parse(JSON.stringify(descriptor)) as Record<string, unknown>;
}

describe('env dependency descriptors', () => {
  it('covers the seven wire dependencies in canonical order with declared capabilities', () => {
    expect(ENV_DEP_DESCRIPTORS.map((descriptor) => descriptor.key)).toEqual([
      'node',
      'git',
      'bash',
      'cef',
      'webview2',
      'adlserver',
      'netprobe',
    ]);
    expect(ENV_DEP_DESCRIPTORS).toMatchObject([
      {
        key: 'node',
        uiKey: 'node',
        wireShape: 'dependency',
        block: 'runtime',
        labelKey: 'environmentDepNode',
        descKey: 'environmentDepNodeDesc',
        hintKey: 'environmentDepNodeHint',
        missingStatusKey: 'environmentStatusNeedInstall',
        officialUrl: 'https://nodejs.org/',
        officialLinkKey: 'environmentOfficialSite',
        sourceModes: ['auto', 'system', 'host', 'custom'],
        installable: true,
        versionless: false,
        baselineField: 'node.stable',
        hosted: { name: 'env-hosted/node', marker: 'node.exe' },
        runbook: 'env-node',
        detectable: true,
        recheckable: true,
      },
      {
        key: 'git',
        uiKey: 'git',
        wireShape: 'dependency',
        block: 'runtime',
        labelKey: 'environmentDepGit',
        descKey: 'environmentDepGitDesc',
        hintKey: 'environmentDepGitHint',
        missingStatusKey: 'environmentStatusNeedInstall',
        officialUrl: 'https://git-scm.com/',
        officialLinkKey: 'environmentOfficialSite',
        sourceModes: ['auto', 'system', 'host', 'custom'],
        installable: true,
        versionless: false,
        baselineField: 'git.stable',
        hosted: { name: 'env-hosted/git', marker: 'cmd/git.exe' },
        runbook: 'env-git-bash',
        detectable: true,
        recheckable: true,
      },
      {
        key: 'bash',
        uiKey: 'bash',
        wireShape: 'dependency',
        block: 'runtime',
        labelKey: 'environmentDepBash',
        descKey: 'environmentDepBashDesc',
        hintKey: 'environmentDepBashHint',
        missingStatusKey: 'environmentStatusNeedManual',
        officialUrl: 'https://git-scm.com/',
        officialLinkKey: 'environmentOfficialSite',
        sourceModes: ['auto', 'system', 'host', 'custom'],
        installable: false,
        versionless: true,
        baselineField: null,
        hosted: { name: 'env-hosted/git', marker: 'bin/bash.exe' },
        runbook: 'env-git-bash',
        detectable: true,
        recheckable: true,
      },
      {
        key: 'cef',
        uiKey: 'cef',
        wireShape: 'dependency',
        block: 'runtime',
        labelKey: 'environmentDepCef',
        descKey: 'environmentDepCefDesc',
        hintKey: 'environmentDepCefHint',
        missingStatusKey: 'environmentStatusNeedInstall',
        officialUrl: 'https://github.com/anomalyco/cef-builds',
        officialLinkKey: 'environmentOfficialSite',
        sourceModes: ['host'],
        installable: true,
        versionless: false,
        baselineField: 'cef.version',
        hosted: { name: 'env-hosted/cef', marker: 'Adlo Browser Engine/adlo-browser-engine.exe' },
        runbook: 'env-cef',
        detectable: true,
        recheckable: true,
      },
      {
        key: 'webview2',
        uiKey: 'webview2',
        wireShape: 'dependency',
        block: 'system',
        labelKey: 'environmentDepWebview2',
        descKey: 'environmentDepWebview2Desc',
        hintKey: 'environmentDepWebview2Hint',
        missingStatusKey: 'environmentStatusNeedManual',
        officialUrl: 'https://developer.microsoft.com/microsoft-edge/webview2/',
        officialLinkKey: 'environmentWebview2DownloadPage',
        sourceModes: ['auto', 'system'],
        installable: false,
        versionless: false,
        baselineField: 'webview2.minimum',
        hosted: null,
        runbook: 'env-webview2',
        detectable: true,
        recheckable: true,
      },
      {
        key: 'adlserver',
        uiKey: 'adlserver',
        wireShape: 'dependency',
        block: 'system',
        labelKey: 'environmentDepAdlserver',
        descKey: 'environmentDepAdlserverDesc',
        hintKey: 'environmentDepAdlserverHint',
        missingStatusKey: 'environmentStatusMissing',
        officialUrl: null,
        officialLinkKey: null,
        sourceModes: ['auto', 'system'],
        installable: false,
        versionless: true,
        baselineField: null,
        hosted: null,
        runbook: 'env-adlserver',
        detectable: true,
        recheckable: true,
      },
      {
        key: 'netprobe',
        uiKey: 'net',
        wireShape: 'probe',
        block: null,
        labelKey: 'environmentDepNet',
        descKey: 'environmentDepNetDesc',
        hintKey: 'environmentDepNetHint',
        missingStatusKey: 'environmentStatusMissing',
        officialUrl: null,
        officialLinkKey: null,
        sourceModes: ['auto', 'system'],
        installable: false,
        versionless: true,
        baselineField: null,
        hosted: null,
        runbook: 'env-net-download',
        detectable: true,
        recheckable: false,
      },
    ]);
  });

  it('derives consumer indices from descriptor capabilities', () => {
    expect(ENV_DEPENDENCY_KEYS).toEqual(['node', 'git', 'bash', 'cef', 'webview2', 'adlserver']);
    expect(ENV_INSTALLABLE_KEYS).toEqual(['node', 'git', 'cef']);
    expect(ENV_OPERABLE_KEYS).toEqual(['node', 'git', 'bash', 'cef']);
    expect(
      ENV_DEP_DESCRIPTORS.filter((descriptor) => descriptor.versionless).map(
        (descriptor) => descriptor.key,
      ),
    ).toEqual(['bash', 'adlserver', 'netprobe']);
    expect(ENV_DETECTABLE_ROW_KEYS).toEqual([
      'node',
      'git',
      'bash',
      'cef',
      'webview2',
      'adlserver',
      'net',
    ]);
    expect(envDepKeysInBlock('runtime')).toEqual(['node', 'git', 'bash', 'cef']);
    expect(envDepKeysInBlock('system')).toEqual(['webview2', 'adlserver']);
    expect(isEnvBackendDepKey('node')).toBe(true);
    expect(isEnvBackendDepKey('netprobe')).toBe(false);
    expect(isEnvBackendDepKey('bogus')).toBe(false);
    expect(envDepDescriptorForRow('net')?.key).toBe('netprobe');
    expect(envDepDescriptorForRow('model')).toBeUndefined();
  });

  it('derives indices for a hypothetical new dependency fixture', () => {
    const node = ENV_DEP_DESCRIPTORS[0];
    const extra: EnvDepDescriptor = {
      ...node,
      key: 'deno',
      uiKey: 'deno',
      labelKey: 'environmentDepDeno',
      descKey: 'environmentDepDenoDesc',
      hintKey: 'environmentDepDenoHint',
      officialUrl: 'https://deno.land/',
      baselineField: 'deno.stable',
      hosted: { name: 'env-hosted/deno', marker: 'deno.exe' },
      runbook: 'env-deno',
    };
    const parsed = parseEnvDepDescriptors([...ENV_DEP_DESCRIPTORS, extra]);
    expect(parsed).toHaveLength(ENV_DEP_DESCRIPTORS.length + 1);
    const indices = deriveEnvDepIndices(parsed);
    expect(indices.dependencyKeys).toContain('deno');
    expect(indices.installableKeys).toContain('deno');
    expect(indices.operableKeys).toContain('deno');
    expect(
      parsed.filter((descriptor) => descriptor.versionless).map((descriptor) => descriptor.key),
    ).not.toContain('deno');
    expect(indices.blockKeys.runtime).toContain('deno');
    expect(isWellFormedEnvDepSection(extra, { meetsBaseline: true })).toBe(true);
    expect(isWellFormedEnvDepSection(extra, { meetsBaseline: 'yes' })).toBe(false);
  });

  it('rejects missing fields, duplicates, malformed capabilities and empty manifests', () => {
    const node = cloneDescriptor(ENV_DEP_DESCRIPTORS[0]);
    delete node.hosted;
    expect(() => parseEnvDepDescriptors([node])).toThrow(/hosted/);

    const duplicate = [
      cloneDescriptor(ENV_DEP_DESCRIPTORS[0]),
      cloneDescriptor(ENV_DEP_DESCRIPTORS[0]),
    ];
    expect(() => parseEnvDepDescriptors(duplicate)).toThrow(/duplicate/);

    const badMode = { ...cloneDescriptor(ENV_DEP_DESCRIPTORS[0]), sourceModes: ['auto', 'magic'] };
    expect(() => parseEnvDepDescriptors([badMode])).toThrow(/sourceModes/);

    const writeWithHost = {
      ...cloneDescriptor(ENV_DEP_DESCRIPTORS[4]),
      sourceModes: ['auto', 'system', 'host'],
    };
    expect(() => parseEnvDepDescriptors([writeWithHost])).toThrow(/host/);

    expect(() => parseEnvDepDescriptors([])).toThrow(/empty/);
    expect(() => parseEnvDepDescriptors(null)).toThrow();
  });

  it('validates wire-shaped sections from descriptor declarations', () => {
    const dependency = ENV_DEP_DESCRIPTORS[0];
    const probe = ENV_DEP_DESCRIPTORS[6];
    expect(isWellFormedEnvDepSection(dependency, { meetsBaseline: false })).toBe(true);
    expect(isWellFormedEnvDepSection(dependency, { meetsBaseline: undefined })).toBe(false);
    expect(isWellFormedEnvDepSection(dependency, null)).toBe(false);
    expect(isWellFormedEnvDepSection(probe, { registryOk: true })).toBe(true);
    expect(isWellFormedEnvDepSection(probe, null)).toBe(false);
  });
});
