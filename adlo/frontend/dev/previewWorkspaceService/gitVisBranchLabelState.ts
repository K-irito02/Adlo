import fs from 'node:fs/promises';
import path from 'node:path';
import type { GitVisBranchLabelState } from '../../src/kernel/index';

const STATE_FILE = path.join('.adl-cache', 'git-vis-branch-label-state.json');

function isState(value: unknown): value is GitVisBranchLabelState {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    return false;
  }
  const workspaces = (value as { workspaces?: unknown }).workspaces;
  return typeof workspaces === 'object' && workspaces !== null && !Array.isArray(workspaces);
}

export async function readGitVisBranchLabelState(
  baseDir: string,
): Promise<GitVisBranchLabelState | null> {
  try {
    const raw = await fs.readFile(path.join(baseDir, STATE_FILE), 'utf8');
    const parsed: unknown = JSON.parse(raw);
    return isState(parsed) ? parsed : null;
  } catch {
    return null;
  }
}

export async function writeGitVisBranchLabelState(
  baseDir: string,
  state: GitVisBranchLabelState,
): Promise<void> {
  const target = path.join(baseDir, STATE_FILE);
  const temp = `${target}.tmp`;
  await fs.mkdir(path.dirname(target), { recursive: true });
  await fs.writeFile(temp, JSON.stringify(state), 'utf8');
  await fs.rename(temp, target);
}
