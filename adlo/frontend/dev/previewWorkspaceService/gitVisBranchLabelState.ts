import fs from 'node:fs/promises';
import path from 'node:path';
import type {
  GitVisBranchLabelState,
  GitVisBranchLabelWorkspaceState,
} from '../../src/kernel/index';
import { sanitizeBranchLabelBucket } from '../../src/app/features/git-visualization/utils/branchLabelState';
import type { WorkspaceScopedAdapter } from '../../src/shared/workspaceScopedStore';
import { createWorkspaceScopedStore } from '../../src/shared/workspaceScopedStore';

const STATE_FILE = path.join('.adl-cache', 'git-vis-branch-label-state.json');

/** dev 预览的文件适配器：只读写原始文本，信封与剪枝交给共享 store。 */
function fileAdapter(baseDir: string): WorkspaceScopedAdapter {
  const target = path.join(baseDir, STATE_FILE);
  return {
    read: async () => {
      try {
        return await fs.readFile(target, 'utf8');
      } catch {
        return null;
      }
    },
    write: async (raw) => {
      const temp = `${target}.tmp`;
      await fs.mkdir(path.dirname(target), { recursive: true });
      await fs.writeFile(temp, raw, 'utf8');
      await fs.rename(temp, target);
    },
  };
}

function storeFor(baseDir: string) {
  return createWorkspaceScopedStore<GitVisBranchLabelWorkspaceState>({
    adapter: fileAdapter(baseDir),
    sanitizeBucket: sanitizeBranchLabelBucket,
  });
}

export async function readGitVisBranchLabelState(baseDir: string): Promise<GitVisBranchLabelState> {
  return storeFor(baseDir).load();
}

export async function writeGitVisBranchLabelState(
  baseDir: string,
  state: GitVisBranchLabelState,
): Promise<void> {
  await storeFor(baseDir).save(state);
}
