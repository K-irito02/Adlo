import type { RecentWorkspaceEntry } from '@adlo/kernel';

export interface FileNameHit {
  workspaceId: string;
  path: string;
  name: string;
}

export interface FileNameSearchFailure {
  workspaceId: string;
  message: string;
}

interface FileNameSearchResult {
  hits: FileNameHit[];
  truncated: boolean;
  failures: FileNameSearchFailure[];
}

interface FileNameSearchAcrossInput {
  targets: RecentWorkspaceEntry[];
  query: string;
  matchCase: boolean;
  excludedPathsByWorkspace: Record<string, string[] | undefined>;
  useGitignoreByWorkspace: Record<string, boolean | undefined>;
  limit: number;
}

/**
 * 文件名范围检索：按目标工作区调用后端完整遍历（不依赖已加载树），
 * 结果按目标顺序合并到全局上限；任一工作区 `hasMore` 或合并截断即标记 `truncated`。
 */
export async function searchFileNamesAcrossWorkspaces(
  input: FileNameSearchAcrossInput,
): Promise<FileNameSearchResult> {
  if (!input.query.trim() || input.targets.length === 0) {
    return { hits: [], truncated: false, failures: [] };
  }
  const pages = await Promise.all(
    input.targets.map(async (workspace) => {
      try {
        const result = await window.digitalLife.workspace.searchFileNames(
          input.query,
          { offset: 0, limit: input.limit },
          {
            excludedPaths: input.excludedPathsByWorkspace[workspace.id] ?? [],
            useGitignore: input.useGitignoreByWorkspace[workspace.id] ?? true,
          },
          workspace.path,
          { matchCase: input.matchCase },
        );
        if (!result.ok) {
          return {
            hits: [] as FileNameHit[],
            hasMore: false,
            failure: { workspaceId: workspace.id, message: result.error.message },
          };
        }
        return {
          hits: result.data.hits.map((hit) => ({
            workspaceId: workspace.id,
            path: hit.path,
            name: hit.name,
          })),
          hasMore: result.data.hasMore,
          failure: undefined,
        };
      } catch (error) {
        return {
          hits: [] as FileNameHit[],
          hasMore: false,
          failure: {
            workspaceId: workspace.id,
            message: error instanceof Error ? error.message : String(error),
          },
        };
      }
    }),
  );
  const hits: FileNameHit[] = [];
  const failures: FileNameSearchFailure[] = [];
  let truncated = false;
  for (const page of pages) {
    if (page.failure) {
      failures.push(page.failure);
    }
    if (page.hasMore) {
      truncated = true;
    }
    for (const hit of page.hits) {
      if (hits.length >= input.limit) {
        truncated = true;
        break;
      }
      hits.push(hit);
    }
  }
  return { hits, truncated, failures };
}
