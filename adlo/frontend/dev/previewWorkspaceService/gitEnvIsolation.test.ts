// @vitest-environment node
import { afterEach, describe, expect, it } from 'vitest';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { captureGitSnapshot, readChangePreview } from './git';
import { sanitizeGitEnvForTest } from './testing/cleanGitEnv';

sanitizeGitEnvForTest();

const INJECTED_ENV_KEYS = ['GIT_DIR', 'GIT_WORK_TREE'] as const;
const savedEnv = new Map<string, string | undefined>();

afterEach(() => {
  for (const [key, value] of savedEnv) {
    if (value === undefined) delete process.env[key];
    else process.env[key] = value;
  }
  savedEnv.clear();
});

function git(dir: string, args: string[]): void {
  execFileSync('git', args, { cwd: dir, env: process.env, stdio: 'ignore' });
}

function initRepo(dir: string): void {
  mkdirSync(dir, { recursive: true });
  git(dir, ['init']);
  git(dir, ['config', 'user.email', 'adl-tests@example.com']);
  git(dir, ['config', 'user.name', 'ADL Tests']);
}

function injectGitEnv(repoDir: string): void {
  for (const key of INJECTED_ENV_KEYS) {
    if (!savedEnv.has(key)) savedEnv.set(key, process.env[key]);
  }
  process.env.GIT_DIR = join(repoDir, '.git');
  process.env.GIT_WORK_TREE = repoDir;
}

describe('preview git subprocess environment isolation', () => {
  it('ignores injected GIT_DIR/GIT_WORK_TREE for snapshot and change preview', async () => {
    const base = mkdtempSync(join(tmpdir(), 'adl-vis-env-iso-'));
    const real = join(base, 'real');
    const other = join(base, 'other');
    try {
      initRepo(real);
      writeFileSync(join(real, 'tracked.txt'), 'v1\n');
      git(real, ['add', 'tracked.txt']);
      git(real, ['commit', '-m', 'base']);
      writeFileSync(join(real, 'tracked.txt'), 'v2\n');
      writeFileSync(join(real, 'real-only.txt'), 'real untracked\n');
      writeFileSync(join(real, 'new.txt'), 'new in real\n');

      initRepo(other);
      writeFileSync(join(other, 'tracked.txt'), 'other-base\n');
      writeFileSync(join(other, 'new.txt'), 'other-new\n');
      git(other, ['add', '.']);
      git(other, ['commit', '-m', 'other']);
      writeFileSync(join(other, 'other-only.txt'), 'other untracked\n');

      injectGitEnv(other);

      const snapshot = await captureGitSnapshot(real);
      expect(snapshot.isRepo).toBe(true);
      expect(snapshot.staged).not.toContain('tracked.txt');
      expect(snapshot.unstaged).toContain('tracked.txt');
      expect(snapshot.untracked).toContain('real-only.txt');
      expect(snapshot.untracked).toContain('new.txt');
      expect(snapshot.untracked).not.toContain('other-only.txt');

      const modified = await readChangePreview(real, 'tracked.txt');
      expect(modified.changeKind).toBe('modified');
      expect(modified.baseExists).toBe(true);
      expect(modified.baseContent).toBe('v1\n');
      expect(modified.currentContent).toBe('v2\n');

      const added = await readChangePreview(real, 'new.txt');
      expect(added.changeKind).toBe('added');
      expect(added.baseExists).toBe(false);
      expect(added.baseContent).toBe('');
      expect(added.currentContent).toBe('new in real\n');
    } finally {
      rmSync(base, { recursive: true, force: true });
    }
  }, 120_000);
});
