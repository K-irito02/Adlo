// @vitest-environment node
import { mkdirSync, mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { searchFileNames, searchInFiles, searchText } from './search';

describe('preview searchFileNames (parity with desktop backend)', () => {
  it('matches file names across nested filters with case and paging options', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-filename-search-'));
    try {
      mkdirSync(join(root, 'src'));
      writeFileSync(join(root, 'src', 'app.ts'), 'x');
      writeFileSync(join(root, 'src', 'other.ts'), 'x');
      writeFileSync(join(root, 'APP-two.md'), 'x');
      writeFileSync(join(root, 'app-one.md'), 'x');
      mkdirSync(join(root, 'ignored'));
      writeFileSync(join(root, 'ignored', 'app-hidden.ts'), 'x');
      writeFileSync(join(root, '.gitignore'), 'ignored/\n');
      mkdirSync(join(root, 'manual'));
      writeFileSync(join(root, 'manual', 'app-manual.ts'), 'x');
      mkdirSync(join(root, '.git'));
      writeFileSync(join(root, '.git', 'app-git.ts'), 'x');

      const filter = { excludedPaths: ['manual'], useGitignore: true };
      const page = await searchFileNames(root, 'app', undefined, filter);
      const paths = page.hits.map((hit) => hit.path);
      expect(paths).toEqual(expect.arrayContaining(['src/app.ts', 'APP-two.md', 'app-one.md']));
      expect(paths).not.toContain('ignored/app-hidden.ts');
      expect(paths).not.toContain('manual/app-manual.ts');
      expect(paths).not.toContain('.git/app-git.ts');
      expect(paths).not.toContain('src/other.ts');
      expect(page.hasMore).toBe(false);

      const sensitive = await searchFileNames(root, 'APP', undefined, filter, true);
      expect(sensitive.hits.map((hit) => hit.name)).toEqual(['APP-two.md']);

      const first = await searchFileNames(root, 'app', { offset: 0, limit: 1 }, filter);
      expect(first.hits).toHaveLength(1);
      expect(first.hasMore).toBe(true);
      const second = await searchFileNames(root, 'app', { offset: 1, limit: 10 }, filter);
      expect(second.hits).toHaveLength(2);
      expect(second.hasMore).toBe(false);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});

describe('preview searchInFiles', () => {
  it('pages with precise hasMore like the Rust backend', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-search-page-'));
    writeFileSync(join(root, 'a.md'), 'needle 1\nneedle 2\nneedle 3');
    const page1 = await searchText(root, 'needle', { limit: 2 });
    expect(page1.hits.map((h) => h.line)).toEqual([1, 2]);
    expect(page1.hasMore).toBe(true);
    const page2 = await searchText(root, 'needle', { offset: 2, limit: 2 });
    expect(page2.hits.map((h) => h.line)).toEqual([3]);
    expect(page2.hasMore).toBe(false);
    rmSync(root, { recursive: true, force: true });
  });

  it('project dirs follow filter settings while builtin git/app logs stay excluded', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-search-filter-'));
    for (const dir of [
      'out',
      'target',
      'node_modules',
      'dist',
      'build',
      '.git/objects',
      '.adl-logs',
      '.adl-cache',
      'logs',
      'test-artifacts',
    ]) {
      mkdirSync(join(root, dir), { recursive: true });
      writeFileSync(join(root, dir, 'hit.txt'), 'needle here');
    }
    writeFileSync(join(root, 'keep.txt'), 'needle keep');
    writeFileSync(join(root, '.gitignore'), 'out/\n');
    try {
      const defaultPage = await searchText(root, 'needle');
      const defaultPaths = defaultPage.hits.map((hit) => hit.path);
      expect(defaultPaths).not.toContain('out/hit.txt');
      expect(defaultPaths).toEqual(
        expect.arrayContaining(['keep.txt', 'target/hit.txt', 'node_modules/hit.txt']),
      );
      for (const builtin of [
        '.git/objects/hit.txt',
        '.adl-logs/hit.txt',
        '.adl-cache/hit.txt',
        'logs/hit.txt',
        'test-artifacts/hit.txt',
      ]) {
        expect(defaultPaths).not.toContain(builtin);
      }

      const off = { excludedPaths: [], useGitignore: false };
      const offPaths = (await searchText(root, 'needle', undefined, off)).hits.map(
        (hit) => hit.path,
      );
      for (const dir of ['out', 'target', 'node_modules', 'dist', 'build']) {
        expect(offPaths).toContain(`${dir}/hit.txt`);
      }
      expect(offPaths).not.toContain('.git/objects/hit.txt');
      expect(offPaths).not.toContain('.adl-logs/hit.txt');

      const manual = { excludedPaths: ['target'], useGitignore: false };
      const manualPaths = (await searchText(root, 'needle', undefined, manual)).hits.map(
        (hit) => hit.path,
      );
      expect(manualPaths).not.toContain('target/hit.txt');
      expect(manualPaths).toContain('out/hit.txt');

      const inFiles = await searchInFiles(
        root,
        ['out/hit.txt', 'target/hit.txt', '.git/objects/hit.txt', '.adl-logs/hit.txt'],
        'needle',
        undefined,
        off,
      );
      expect(inFiles.hits.map((hit) => hit.path).sort()).toEqual(['out/hit.txt', 'target/hit.txt']);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('skips traversal escapes and missing files without failing the batch', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-search-'));
    writeFileSync(join(root, 'ok.md'), 'needle here');
    const page = await searchInFiles(root, ['ok.md', '../escape.md', 'gone.md', ''], 'needle');
    expect(page.hits.map((h) => h.path)).toEqual(['ok.md']);
    expect(page.hasMore).toBe(false);
    rmSync(root, { recursive: true, force: true });
  });

  it('returns an empty page for blank query like the other bridges', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-search-q-'));
    writeFileSync(join(root, 'a.md'), 'hello');
    expect(await searchInFiles(root, ['a.md'], '   ')).toEqual({ hits: [], hasMore: false });
    expect(await searchText(root, '   ')).toEqual({ hits: [], hasMore: false });
    rmSync(root, { recursive: true, force: true });
  });

  it('scans large text files like the Rust backend (ripgrep-style C)', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-search-large-'));
    const big = Buffer.alloc(2 * 1024 * 1024, 'x');
    big.write('needle', 1_000_000);
    writeFileSync(join(root, 'huge.txt'), big);
    const page = await searchText(root, 'needle');
    expect(page.hits.map((h) => h.path)).toEqual(['huge.txt']);
    rmSync(root, { recursive: true, force: true });
  });

  it('keeps pre-NUL hits but stops at NUL like the Rust backend', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-search-nul-'));
    writeFileSync(
      join(root, 'mixed.txt'),
      Buffer.concat([
        Buffer.from('needle first\n', 'utf8'),
        Buffer.from([0]),
        Buffer.from('needle second\n', 'utf8'),
      ]),
    );
    const page = await searchInFiles(root, ['mixed.txt'], 'needle');
    expect(page.hits.length).toBe(1);
    expect(page.hits[0].line).toBe(1);
    rmSync(root, { recursive: true, force: true });
  });

  it('matches non-UTF-8 files lossily like the Rust backend', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-search-lossy-'));
    writeFileSync(
      join(root, 'latin.txt'),
      Buffer.concat([
        Buffer.from('prefix needle ', 'utf8'),
        Buffer.from([0xff, 0xfe]),
        Buffer.from(' suffix\n', 'utf8'),
      ]),
    );
    const page = await searchInFiles(root, ['latin.txt'], 'needle');
    expect(page.hits.length).toBe(1);
    rmSync(root, { recursive: true, force: true });
  });

  it('numbers CRLF lines like LF lines', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-search-crlf-'));
    writeFileSync(join(root, 'dos.txt'), 'needle\r\nsecond\r\n');
    const page = await searchInFiles(root, ['dos.txt'], 'needle');
    expect(page.hits.length).toBe(1);
    expect(page.hits[0].line).toBe(1);
    const page2 = await searchInFiles(root, ['dos.txt'], 'second');
    expect(page2.hits[0].line).toBe(2);
    rmSync(root, { recursive: true, force: true });
  });

  it('truncates pathological single lines at 8MB like the Rust backend (P4-R1-R2)', async () => {
    const root = mkdtempSync(join(tmpdir(), 'adl-preview-search-guard-'));
    const before = Buffer.alloc(9 * 1024 * 1024, 'y');
    before.write('needle', 100);
    before.write('\n', before.length - 1);
    writeFileSync(join(root, 'wide.txt'), before);
    const page = await searchInFiles(root, ['wide.txt'], 'needle');
    expect(page.hits.length).toBe(1);
    expect(page.hits[0].line).toBe(1);

    const beyond = Buffer.alloc(9 * 1024 * 1024, 'y');
    beyond.write('needle', 8_500_000);
    beyond.write('\n', beyond.length - 1);
    writeFileSync(join(root, 'wide2.txt'), beyond);
    const page2 = await searchInFiles(root, ['wide2.txt'], 'needle');
    expect(page2.hits.length).toBe(0);
    rmSync(root, { recursive: true, force: true });
    // 该用例要写 18MB 临时文件；满负载（465 个测试文件并行）下 5s 默认超时会被调度挤爆，
    // 单独跑稳定在 ~110ms。放宽到 30s，断言的是行为而非耗时。
  }, 30_000);
});
