// @vitest-environment node
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { buildRetrievalSnapshot, listTree, listTreeChildren } from './files';

interface TreeNode {
  path: string;
  name: string;
  kind: 'directory' | 'file';
  children: TreeNode[];
}

function countNodes(nodes: TreeNode[]): number {
  return nodes.reduce((sum, node) => sum + 1 + countNodes(node.children), 0);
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

describe('preview listTreeChildren (lazy directory parity with desktop)', () => {
  it('returns every direct child sorted', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-children-all-'));
    try {
      mkdirSync(join(root, 'b'));
      mkdirSync(join(root, 'a'));
      for (let index = 0; index < 300; index += 1) {
        writeFileSync(join(root, `f-${String(index).padStart(3, '0')}.txt`), 'x');
      }
      const children = (await listTreeChildren(root, '')) as unknown as TreeNode[];
      expect(children).toHaveLength(302);
      expect(children.slice(0, 3).map((node) => node.name)).toEqual(['a', 'b', 'f-000.txt']);
      expect(children.every((node) => node.children.length === 0)).toBe(true);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('reads nested directories and rejects escapes, missing paths and files', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-children-nested-'));
    try {
      mkdirSync(join(root, 'nested', 'deep'), { recursive: true });
      writeFileSync(join(root, 'nested', 'deep', 'a.txt'), 'a');
      writeFileSync(join(root, 'file.txt'), 'f');
      const children = (await listTreeChildren(root, 'nested/deep')) as unknown as TreeNode[];
      expect(children.map((node) => node.path)).toEqual(['nested/deep/a.txt']);
      await expect(listTreeChildren(root, '../outside')).rejects.toThrow(/escapes workspace/);
      await expect(listTreeChildren(root, 'nested/missing')).rejects.toThrow();
      await expect(listTreeChildren(root, 'file.txt')).rejects.toThrow(/not a directory/);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('keeps symlink/junction cycle and node_modules link rules', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-children-links-'));
    try {
      mkdirSync(join(root, 'real'));
      writeFileSync(join(root, 'real', 'a.txt'), 'a');
      const linkType = process.platform === 'win32' ? 'junction' : 'dir';
      symlinkSync(join(root, 'real'), join(root, 'link'), linkType);
      symlinkSync(root, join(root, 'loop'), linkType);
      mkdirSync(join(root, 'node_modules'));
      symlinkSync(join(root, 'real'), join(root, 'node_modules', 'linked'), linkType);

      const linkChildren = (await listTreeChildren(root, 'link')) as unknown as TreeNode[];
      expect(linkChildren.map((node) => node.name)).toEqual(['a.txt']);
      const loopChildren = (await listTreeChildren(root, 'loop')) as unknown as TreeNode[];
      expect(loopChildren).toEqual([]);
      const nodeModules = (await listTreeChildren(root, 'node_modules')) as unknown as TreeNode[];
      expect(nodeModules.map((node) => node.name)).toContain('linked');
      const linkedChildren = (await listTreeChildren(
        root,
        'node_modules/linked',
      )) as unknown as TreeNode[];
      expect(linkedChildren).toEqual([]);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});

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

  it('returns the complete tree for a multi-level fixture', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-tree-complete-'));
    try {
      for (const [dir, topFile, deepDir] of [
        ['a', 'top.txt', 'deep'],
        ['b', 'child.txt', 'deep2'],
      ]) {
        mkdirSync(join(root, dir, deepDir), { recursive: true });
        writeFileSync(join(root, dir, topFile), 'x');
        for (let index = 0; index < 10; index += 1) {
          writeFileSync(join(root, dir, deepDir, `${index}.txt`), 'x');
        }
      }

      const tree = (await listTree(root)) as unknown as TreeNode[];
      expect(tree.map((node) => node.name)).toEqual(['a', 'b']);
      for (const [dir, topFile, deepDir] of [
        ['a', 'top.txt', 'deep'],
        ['b', 'child.txt', 'deep2'],
      ]) {
        const node = tree.find((entry) => entry.name === dir);
        expect(node?.children.map((child) => child.name)).toEqual([deepDir, topFile]);
        const deep = node?.children.find((child) => child.name === deepDir);
        expect(deep?.children).toHaveLength(10);
      }
      expect(countNodes(tree)).toBe(26);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('sorts siblings in Rust backend code-point order (case, CJK and supplementary names)', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-tree-order-'));
    try {
      const directories = [
        '.agents',
        '.opencode',
        'perf-3',
        '新建文件夹',
        '演示',
        '\uFFFD',
        '\u{1F600}',
      ];
      const files = [
        'README.md',
        'no-upstream-2-change.txt',
        'remote-pull-check.txt',
        '测试文件.txt',
        '\uFFFD.txt',
        '\u{1F600}.txt',
      ];
      for (const dir of directories) {
        mkdirSync(join(root, dir));
      }
      for (const file of files) {
        writeFileSync(join(root, file), 'x');
      }
      const nestedDirectories = ['设计稿', '素材', '\uFFFD', '\u{1F600}'];
      const nestedFiles = [
        'README.md',
        'no-upstream-2-change.txt',
        '测试草稿.txt',
        '\u{1F600}.txt',
      ];
      for (const dir of nestedDirectories) {
        mkdirSync(join(root, '演示', dir));
      }
      for (const file of nestedFiles) {
        writeFileSync(join(root, '演示', file), 'x');
      }
      const expected = [
        '.agents',
        '.opencode',
        'perf-3',
        '新建文件夹',
        '演示',
        '\uFFFD',
        '\u{1F600}',
        'README.md',
        'no-upstream-2-change.txt',
        'remote-pull-check.txt',
        '测试文件.txt',
        '\uFFFD.txt',
        '\u{1F600}.txt',
      ];

      const nestedExpected = [
        '素材',
        '设计稿',
        '\uFFFD',
        '\u{1F600}',
        'README.md',
        'no-upstream-2-change.txt',
        '测试草稿.txt',
        '\u{1F600}.txt',
      ];
      const expectedRepoMap = [
        '.agents',
        '.opencode',
        'perf-3',
        '新建文件夹',
        '演示',
        '演示/素材',
        '演示/设计稿',
        '演示/\uFFFD',
        '演示/\u{1F600}',
        '演示/README.md',
        '演示/no-upstream-2-change.txt',
        '演示/测试草稿.txt',
        '演示/\u{1F600}.txt',
        '\uFFFD',
        '\u{1F600}',
        'README.md',
        'no-upstream-2-change.txt',
        'remote-pull-check.txt',
        '测试文件.txt',
        '\uFFFD.txt',
        '\u{1F600}.txt',
      ];

      const tree = (await listTree(root)) as unknown as TreeNode[];
      expect(tree.map((node) => node.name)).toEqual(expected);
      expect(findByPath(tree, '演示')?.children.map((node) => node.name)).toEqual(nestedExpected);

      const snapshot = await buildRetrievalSnapshot('ws-code-point-order-test', root);
      expect(snapshot.repoMap.map((entry) => entry.path)).toEqual(expectedRepoMap);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});
