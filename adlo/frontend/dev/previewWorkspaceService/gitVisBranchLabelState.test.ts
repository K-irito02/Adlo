import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { readGitVisBranchLabelState, writeGitVisBranchLabelState } from './gitVisBranchLabelState';

describe('preview git vis branch label state', () => {
  it('writes and reads state under the supplied base directory', async () => {
    const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'adl-git-vis-state-'));
    const state = {
      workspaces: { 'ws-1': { colorSlots: { main: 5 }, labelOrder: ['main'] } },
    };
    await writeGitVisBranchLabelState(dir, state);
    await expect(readGitVisBranchLabelState(dir)).resolves.toEqual(state);
  });

  it('missing or corrupt files resolve to the empty workspace state', async () => {
    const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'adl-git-vis-state-bad-'));
    await expect(readGitVisBranchLabelState(dir)).resolves.toEqual({ workspaces: {} });
    await fs.mkdir(path.join(dir, '.adl-cache'), { recursive: true });
    await fs.writeFile(
      path.join(dir, '.adl-cache', 'git-vis-branch-label-state.json'),
      '{bad',
      'utf8',
    );
    await expect(readGitVisBranchLabelState(dir)).resolves.toEqual({ workspaces: {} });
  });

  it('形状合法但单桶畸形时按共享 schema 丢弃该桶', async () => {
    const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'adl-git-vis-state-bucket-'));
    await fs.mkdir(path.join(dir, '.adl-cache'), { recursive: true });
    await fs.writeFile(
      path.join(dir, '.adl-cache', 'git-vis-branch-label-state.json'),
      JSON.stringify({
        workspaces: {
          'ws-1': { colorSlots: { main: 5 }, labelOrder: ['main'] },
          'ws-2': { colorSlots: {}, labelOrder: 'main' },
        },
      }),
      'utf8',
    );
    await expect(readGitVisBranchLabelState(dir)).resolves.toEqual({
      workspaces: { 'ws-1': { colorSlots: { main: 5 }, labelOrder: ['main'] } },
    });
  });
});
