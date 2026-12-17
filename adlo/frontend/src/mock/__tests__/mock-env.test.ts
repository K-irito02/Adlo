import { describe, expect, it } from 'vitest';
import { createMockEnv } from '../mock-env';
import { ENV_DEP_DESCRIPTORS, envDepDescriptorForKey } from '../../shared/envDeps';

describe('mockEnv', () => {
  it('serves hosted paths under the real env-hosted/<dep>/installed/<version> layout', async () => {
    const mock = createMockEnv();
    const result = await mock.getStatus();
    expect(result.ok).toBe(true);
    if (!result.ok) {
      return;
    }
    const status = result.data;
    const node = envDepDescriptorForKey('node');
    const git = envDepDescriptorForKey('git');
    const bash = envDepDescriptorForKey('bash');
    expect(node?.hosted).not.toBeNull();
    expect(git?.hosted).not.toBeNull();
    expect(bash?.hosted).not.toBeNull();
    if (!node?.hosted || !git?.hosted || !bash?.hosted) {
      return;
    }
    expect(status.node.path).toBe(
      `${status.dataDir}/${node.hosted.name}/installed/${status.node.installedVersion}/${node.hosted.marker}`,
    );
    expect(status.node.path).toContain('/env-hosted/node/installed/');
    expect(status.node.path?.endsWith('/node.exe')).toBe(true);
    expect(status.node.effective).toBe('host');
    expect(status.node.origin).toBe('bundled');

    expect(status.git.path).toBe(
      `${status.dataDir}/${git.hosted.name}/installed/${status.git.installedVersion}/${git.hosted.marker}`,
    );
    expect(status.git.path).toContain('/env-hosted/git/installed/');
    expect(status.git.path?.endsWith('/cmd/git.exe')).toBe(true);
    expect(status.git.effective).toBe('host');
    expect(status.git.origin).toBe('bundled');
    expect(status.git.installedVersion).toBe('2.52.0');

    expect(status.bash.path).toBe(
      `${status.dataDir}/${bash.hosted.name}/installed/${status.git.installedVersion}/${bash.hosted.marker}`,
    );
    expect(status.bash.path).toContain('/env-hosted/git/installed/');
    expect(status.bash.path?.endsWith('/bin/bash.exe')).toBe(true);
    expect(status.bash.effective).toBe('host');
    expect(status.bash.origin).toBe('bundled');
  });

  it('covers every descriptor dependency section with a well-formed status', async () => {
    const mock = createMockEnv();
    const result = await mock.getStatus();
    expect(result.ok).toBe(true);
    if (!result.ok) {
      return;
    }
    for (const descriptor of ENV_DEP_DESCRIPTORS) {
      if (descriptor.wireShape === 'dependency') {
        expect(typeof result.data[descriptor.key as keyof typeof result.data]).toBe('object');
      }
      if (descriptor.hosted) {
        const section = envDepDescriptorForKey(descriptor.key);
        expect(section?.hosted?.name).toBe(descriptor.hosted.name);
      }
    }
  });

  it('rechecks only requested dependencies and keeps clone isolation', async () => {
    const mock = createMockEnv();
    const first = await mock.getStatus();
    expect(first.ok).toBe(true);
    if (!first.ok) {
      return;
    }
    first.data.node.path = 'mutated';
    const rechecked = await mock.recheck(['node']);
    expect(rechecked.ok).toBe(true);
    if (!rechecked.ok) {
      return;
    }
    expect(rechecked.data.node.path).not.toBe('mutated');
  });
});
