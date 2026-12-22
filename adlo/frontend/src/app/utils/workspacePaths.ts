import type { DiagnosticSummary } from '@adlo/kernel';

export function normalizeWorkspaceRelativePath(filePath: string): string {
  return filePath.replace(/\\/g, '/').trim();
}

export function joinPathSegments(rootPath: string, relativePath: string): string {
  const separator = rootPath.includes('\\') ? '\\' : '/';
  const normalized = relativePath.split('/').join(separator);
  return rootPath.endsWith(separator)
    ? `${rootPath}${normalized}`
    : `${rootPath}${separator}${normalized}`;
}

/** 工作区作用域键：`工作区ID:归一化相对路径`，用于文件缓存、草稿缓冲与脏编辑标记。 */
export function scopedFileKey(workspaceId: string | undefined, relativePath: string): string {
  return `${workspaceId ?? 'global'}:${normalizeWorkspaceRelativePath(relativePath)}`;
}

function parseScopedFileKey(
  key: string,
): { workspaceId: string; relativePath: string } | undefined {
  const separator = key.indexOf(':');
  if (separator <= 0 || separator === key.length - 1) {
    return undefined;
  }
  return {
    workspaceId: key.slice(0, separator),
    relativePath: normalizeWorkspaceRelativePath(key.slice(separator + 1)),
  };
}

function normalizeDirtyEditorKey(entry: string): string {
  const parsed = parseScopedFileKey(entry);
  return parsed ? `${parsed.workspaceId}:${parsed.relativePath}` : entry;
}

/** 合并/移除单条脏编辑标记；键包含工作区作用域，按 `工作区ID:相对路径` 精确匹配。 */
export function mergeDirtyEditorPaths(
  current: string[],
  workspaceId: string | undefined,
  path: string,
  isDirty: boolean,
): string[] {
  const norm = normalizeWorkspaceRelativePath(path);
  if (!norm) {
    return current;
  }
  const key = `${workspaceId ?? 'global'}:${norm}`;
  const set = new Set(current.map(normalizeDirtyEditorKey));
  if (isDirty) {
    set.add(key);
  } else {
    set.delete(key);
  }
  return [...set];
}

export function removeDirtyEditorPath(
  current: string[],
  workspaceId: string | undefined,
  path: string,
): string[] {
  const target = `${workspaceId ?? 'global'}:${normalizeWorkspaceRelativePath(path)}`;
  return current.filter((entry) => normalizeDirtyEditorKey(entry) !== target);
}

/** 移除指定工作区内某路径及其后代的脏编辑标记（删除文件/文件夹）。 */
export function removeDirtyEditorPathTree(
  current: string[],
  workspaceId: string | undefined,
  path: string,
): string[] {
  const norm = normalizeWorkspaceRelativePath(path);
  if (!norm) {
    return current;
  }
  const scope = workspaceId ?? 'global';
  const prefix = `${norm}/`;
  return current.filter((entry) => {
    const parsed = parseScopedFileKey(normalizeDirtyEditorKey(entry));
    if (!parsed || parsed.workspaceId !== scope) {
      return true;
    }
    return parsed.relativePath !== norm && !parsed.relativePath.startsWith(prefix);
  });
}

/** 某工作区的树形视图应展示脏点的相对路径集合。 */
export function dirtyEditorPathsForWorkspace(
  current: string[],
  workspaceId: string | undefined,
): Set<string> {
  const scope = workspaceId ?? 'global';
  const paths = new Set<string>();
  for (const entry of current) {
    const parsed = parseScopedFileKey(normalizeDirtyEditorKey(entry));
    if (parsed?.workspaceId === scope) {
      paths.add(parsed.relativePath);
    }
  }
  return paths;
}

/** 按工作区分组脏编辑路径集合，供多工作区树一次渲染分发。 */
export function buildDirtyPathsByWorkspace(
  current: string[],
  workspaces: readonly { id: string }[],
): Map<string, Set<string>> {
  const byWorkspace = new Map<string, Set<string>>();
  for (const workspace of workspaces) {
    byWorkspace.set(workspace.id, new Set());
  }
  for (const entry of current) {
    const parsed = parseScopedFileKey(normalizeDirtyEditorKey(entry));
    if (!parsed) {
      continue;
    }
    byWorkspace.get(parsed.workspaceId)?.add(parsed.relativePath);
  }
  return byWorkspace;
}

/** 后端补丁安全校验只关心当前工作区的未保存路径，只上报该作用域。 */
export function dirtyEditorPathsForServer(
  current: string[],
  currentWorkspaceId: string | undefined,
): string[] {
  return [...dirtyEditorPathsForWorkspace(current, currentWorkspaceId)];
}

/** 按 path 或 rootPath 反查工作区 id（两套路径形态在预览/快照等多处共用）。 */
export function findWorkspaceIdByPathOrRoot(
  workspaces: readonly { id: string; path: string; rootPath?: string }[],
  workspacePath: string,
): string | undefined {
  return workspaces.find((w) => w.path === workspacePath || w.rootPath === workspacePath)?.id;
}

/** 移除某工作区的全部脏编辑标记（移除工作区时调用）。 */
export function filterDirtyEditorPathsForWorkspace(
  current: string[],
  workspaceId: string,
): string[] {
  return current.filter((entry) => {
    const parsed = parseScopedFileKey(normalizeDirtyEditorKey(entry));
    return parsed?.workspaceId !== workspaceId;
  });
}

export function filterDiagnosticsForPath(diagnostics: DiagnosticSummary[], filePath?: string) {
  const normalizedTarget = filePath?.replace(/\\/g, '/').toLowerCase();
  if (!normalizedTarget) {
    return diagnostics;
  }

  return diagnostics.filter((diagnostic) => {
    const normalizedDiagnosticPath = diagnostic.path?.replace(/\\/g, '/').toLowerCase();
    return normalizedDiagnosticPath ? normalizedDiagnosticPath.endsWith(normalizedTarget) : false;
  });
}

export function detectEditorLanguage(filePath?: string, fallbackLanguage?: string): string {
  if (fallbackLanguage) {
    return fallbackLanguage;
  }

  const extension = filePath?.split('.').pop()?.toLowerCase();
  switch (extension) {
    case 'ts':
    case 'tsx':
      return 'typescript';
    case 'js':
    case 'jsx':
    case 'mjs':
      return 'javascript';
    case 'c':
    case 'cc':
    case 'cpp':
    case 'cxx':
    case 'h':
    case 'hpp':
      return 'cpp';
    case 'cs':
      return 'csharp';
    case 'go':
      return 'go';
    case 'java':
      return 'java';
    case 'json':
      return 'json';
    case 'yaml':
    case 'yml':
      return 'yaml';
    case 'html':
    case 'htm':
      return 'html';
    case 'css':
    case 'scss':
    case 'less':
      return 'css';
    case 'vue':
      return 'vue';
    case 'md':
    case 'markdown':
      return 'markdown';
    case 'sql':
      return 'sql';
    case 'py':
      return 'python';
    case 'rs':
      return 'rust';
    case 'sh':
    case 'bash':
    case 'zsh':
    case 'fish':
      return 'shell';
    case 'ps1':
      return 'powershell';
    case 'toml':
    case 'ini':
    case 'cfg':
    case 'conf':
      return 'config';
    case 'xml':
    case 'svg':
      return 'xml';
    case 'txt':
    default:
      return 'plaintext';
  }
}

export function findFirstDiagnostic(diagnostics: DiagnosticSummary[]) {
  return diagnostics.find((diagnostic) => diagnostic.severity === 'error') ?? diagnostics[0];
}
