import type { WorkspaceTreeNode } from '@adlo/kernel';

/** 规范化文件树相对目录路径：分隔符统一 `/`，去掉首尾斜杠。根目录用空串表示。 */
export function normalizeTreeDirPath(value: string): string {
  return value.replace(/\\/g, '/').replace(/^\/+|\/+$/g, '');
}

/** 在已加载的稀疏树中按相对路径查找节点（根目录不返回节点）。 */
export function findTreeNode(
  nodes: readonly WorkspaceTreeNode[],
  targetPath: string,
): WorkspaceTreeNode | undefined {
  const normalized = normalizeTreeDirPath(targetPath);
  if (!normalized) {
    return undefined;
  }
  for (const node of nodes) {
    if (node.path === normalized) {
      return node;
    }
    if (
      node.kind === 'directory' &&
      node.children.length > 0 &&
      normalized.startsWith(`${node.path}/`)
    ) {
      const hit = findTreeNode(node.children, normalized);
      if (hit) {
        return hit;
      }
    }
  }
  return undefined;
}

/**
 * 把 `dirPath` 对应目录节点的 `children` 不可变地替换为 `children`。
 * 空 `dirPath` 表示根目录（直接返回新的根数组）；未找到目标节点时返回原树引用。
 */
export function updateDirectoryChildren(
  nodes: WorkspaceTreeNode[],
  dirPath: string,
  children: WorkspaceTreeNode[],
): WorkspaceTreeNode[] {
  const normalized = normalizeTreeDirPath(dirPath);
  const mergeIncoming = (
    existingChildren: readonly WorkspaceTreeNode[],
    incomingChildren: WorkspaceTreeNode[],
  ): WorkspaceTreeNode[] => {
    const existingDirs = new Map(
      existingChildren
        .filter((node) => node.kind === 'directory' && node.children.length > 0)
        .map((node) => [node.path, node] as const),
    );
    return incomingChildren.map((node) => {
      if (node.kind !== 'directory') {
        return node;
      }
      const previous = existingDirs.get(node.path);
      if (previous) {
        return { ...node, children: previous.children };
      }
      return node;
    });
  };
  if (!normalized) {
    return mergeIncoming(nodes, children);
  }
  const visit = (list: WorkspaceTreeNode[]): WorkspaceTreeNode[] => {
    let changed = false;
    const next = list.map((node) => {
      if (node.path === normalized && node.kind === 'directory') {
        changed = true;
        return { ...node, children: mergeIncoming(node.children, children) };
      }
      if (
        node.kind === 'directory' &&
        node.children.length > 0 &&
        normalized.startsWith(`${node.path}/`)
      ) {
        const nextChildren = visit(node.children);
        if (nextChildren !== node.children) {
          changed = true;
          return { ...node, children: nextChildren };
        }
      }
      return node;
    });
    return changed ? next : list;
  };
  return visit(nodes);
}

/**
 * 目录 `dirPath` 的子项被新列表替换后，清理已加载目录表中的失效后代：
 * 仍存在的直接子目录保留其已加载后代；已消失的直接子目录连同后代条目一并剔除。
 */
export function pruneLoadedDirMap(
  loaded: Readonly<Record<string, true>>,
  dirPath: string,
  children: readonly WorkspaceTreeNode[],
): Record<string, true> {
  const childDirs = new Set(
    children.filter((node) => node.kind === 'directory').map((node) => node.path),
  );
  const next: Record<string, true> = {};
  for (const [path, value] of Object.entries(loaded)) {
    if (path === '' || path === dirPath) {
      next[path] = value;
      continue;
    }
    if (dirPath === '') {
      if (childDirs.has(path.split('/')[0])) {
        next[path] = value;
      }
      continue;
    }
    if (path.startsWith(`${dirPath}/`)) {
      const firstSegment = path.slice(dirPath.length + 1).split('/')[0];
      if (childDirs.has(`${dirPath}/${firstSegment}`)) {
        next[path] = value;
      }
      continue;
    }
    next[path] = value;
  }
  return next;
}

/** 相对目录路径深度（根 `''` 为 0）。 */
export function treeDirDepth(path: string): number {
  return path === '' ? 0 : path.split('/').filter(Boolean).length;
}
