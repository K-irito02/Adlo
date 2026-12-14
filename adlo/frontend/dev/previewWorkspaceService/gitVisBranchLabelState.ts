import fs from 'node:fs/promises';
import path from 'node:path';
import type { GitVisBranchLabelState } from '../../src/kernel/index';
import { sanitizeBranchLabelState } from '../../src/app/features/git-visualization/utils/branchLabelState';
import { isPlainObject } from '../../src/shared/workspaceScopedState';

const STATE_FILE = path.join('.adl-cache', 'git-vis-branch-label-state.json');

export async function readGitVisBranchLabelState(
  baseDir: string,
): Promise<GitVisBranchLabelState | null> {
  try {
    const raw = await fs.readFile(path.join(baseDir, STATE_FILE), 'utf8');
    const parsed: unknown = JSON.parse(raw);
    // 损坏的顶层形状按「没有状态」处理；形状合法但单桶畸形时按共享 schema 丢弃该桶。
    if (!isPlainObject(parsed) || !isPlainObject(parsed.workspaces)) {
      return null;
    }
    return sanitizeBranchLabelState(parsed);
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
