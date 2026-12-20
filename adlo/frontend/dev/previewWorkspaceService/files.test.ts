// @vitest-environment node
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { listTree } from './files';

interface TreeNode {
  path: string;
  name: string;
  kind: 'directory' | 'file';
  children: TreeNode[];
}

function findByPath(nodes: TreeNode[], target: string): TreeNode | undefined {
  for (const node of nodes) {
    if (node.path === target) {
      return node;
    }
    if (node.kind === 'directory') {
      const hit = findByPath(node.children, target);
      if (hit) {
        return hit;
      }
    }
  }
  return undefined;
}

describe('preview listTree (file tree parity with desktop)', () => {
  it('shows .git/out/node_modules/target and symlinked dirs without looping', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-tree-'));
    try {
      for (const dir of ['.git', 'out', 'node_modules', 'target']) {
        mkdirSync(join(root, dir, 'pkg'), { recursive: true });
        writeFileSync(join(root, dir, 'child.txt'), 'x');
      }
      mkdirSync(join(root, 'real'));
      writeFileSync(join(root, 'real', 'a.txt'), 'a');
      const linkType = process.platform === 'win32' ? 'junction' : 'dir';
      symlinkSync(join(root, 'real'), join(root, 'link'), linkType);
      symlinkSync(root, join(root, 'loop'), linkType);
      mkdirSync(join(root, 'node_modules'), { recursive: true });
      symlinkSync(join(root, 'real'), join(root, 'node_modules', 'linked'), linkType);

      const tree = (await listTree(root)) as unknown as TreeNode[];
      for (const dir of ['.git', 'out', 'node_modules', 'target']) {
        const node = findByPath(tree, dir);
        expect(node, `${dir} must be listed`).toBeDefined();
        expect(node?.kind).toBe('directory');
        expect(node?.children.some((child) => child.name === 'child.txt')).toBe(true);
      }
      const link = findByPath(tree, 'link');
      expect(link?.kind).toBe('directory');
      expect(link?.children.some((child) => child.name === 'a.txt')).toBe(true);
      const loop = findByPath(tree, 'loop');
      expect(loop?.kind).toBe('directory');
      expect(loop?.children).toEqual([]);
      const nmLink = findByPath(tree, 'node_modules/linked');
      expect(nmLink?.kind).toBe('directory');
      expect(nmLink?.children).toEqual([]);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});
