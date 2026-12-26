// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import type { IncomingMessage, ServerResponse } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { sanitizeGitEnvForTest } from './testing/cleanGitEnv';
import { handleFirstCommitYear, parseFirstCommitYear } from './gitVisualization';
import { handlePreviewWorkspaceApi } from './index';

sanitizeGitEnvForTest();

function fakeRequest(method: string, url: string): IncomingMessage {
  return { method, url } as unknown as IncomingMessage;
}

function fakeResponse(): {
  res: ServerResponse;
  read: () => { statusCode: number; body: string };
} {
  let body = '';
  const res = {
    statusCode: 0,
    setHeader() {},
    end(chunk?: string) {
      body = chunk ?? '';
    },
  } as unknown as ServerResponse;
  return { res, read: () => ({ statusCode: res.statusCode, body }) };
}

function git(dir: string, args: string[], date?: string): void {
  execFileSync('git', args, {
    cwd: dir,
    env: date ? { ...process.env, GIT_AUTHOR_DATE: date, GIT_COMMITTER_DATE: date } : process.env,
    stdio: 'ignore',
  });
}

function initRepo(dir: string): void {
  git(dir, ['init']);
  git(dir, ['config', 'user.email', 'adl-tests@example.com']);
  git(dir, ['config', 'user.name', 'ADL Tests']);
}

function commit(dir: string, file: string, message: string, date: string): void {
  writeFileSync(join(dir, file), `${message}\n`);
  git(dir, ['add', file]);
  git(dir, ['commit', '-m', message], date);
}

describe('parseFirstCommitYear', () => {
  it('returns the earliest year among root commits', () => {
    expect(parseFirstCommitYear('2020-03-04T05:06:07+00:00\n2019-01-02T00:00:00+00:00')).toBe(2019);
  });

  it('parses a single ISO line and ignores malformed lines', () => {
    expect(parseFirstCommitYear('2020-03-04T05:06:07+00:00')).toBe(2020);
    expect(parseFirstCommitYear('nonsense\n2020-03-04T05:06:07+00:00\n\n')).toBe(2020);
  });

  it('returns null for empty, undefined or non-digit input', () => {
    expect(parseFirstCommitYear(undefined)).toBeNull();
    expect(parseFirstCommitYear('')).toBeNull();
    expect(parseFirstCommitYear('abcd-03-04T05:06:07+00:00')).toBeNull();
    expect(parseFirstCommitYear('20')).toBeNull();
  });
});

describe('handleFirstCommitYear', () => {
  it('returns the root commit year, not the latest commit year', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'adl-vis-root-year-'));
    try {
      initRepo(dir);
      commit(dir, 'a.txt', 'root', '2020-03-04T05:06:07+00:00');
      commit(dir, 'b.txt', 'head', '2026-06-07T08:09:10+00:00');
      expect(await handleFirstCommitYear(dir)).toBe(2020);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }, 120_000);

  it('returns the only commit year for a single-commit repository', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'adl-vis-single-year-'));
    try {
      initRepo(dir);
      commit(dir, 'only.txt', 'only', '2024-02-03T04:05:06+00:00');
      expect(await handleFirstCommitYear(dir)).toBe(2024);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }, 120_000);

  it('returns null for an empty repository and a non-repository directory', async () => {
    const empty = mkdtempSync(join(tmpdir(), 'adl-vis-empty-year-'));
    const plain = mkdtempSync(join(tmpdir(), 'adl-vis-plain-year-'));
    try {
      initRepo(empty);
      expect(await handleFirstCommitYear(empty)).toBeNull();
      expect(await handleFirstCommitYear(plain)).toBeNull();
    } finally {
      rmSync(empty, { recursive: true, force: true });
      rmSync(plain, { recursive: true, force: true });
    }
  }, 120_000);
});

describe('preview route /workspace/git-vis-first-commit-year', () => {
  it('serves the root commit year through the preview route table', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'adl-vis-route-year-'));
    try {
      initRepo(dir);
      commit(dir, 'a.txt', 'root', '2020-03-04T05:06:07+00:00');
      commit(dir, 'b.txt', 'head', '2026-06-07T08:09:10+00:00');
      const { res, read } = fakeResponse();
      const handled = await handlePreviewWorkspaceApi(
        fakeRequest(
          'GET',
          `/__adl_preview_api__/workspace/git-vis-first-commit-year?rootPath=${encodeURIComponent(dir)}`,
        ),
        res,
      );
      expect(handled).toBe(true);
      const { statusCode, body } = read();
      expect(statusCode).toBe(200);
      expect(JSON.parse(body)).toEqual({ ok: true, data: 2020 });
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }, 120_000);

  it('rejects a missing rootPath with INVALID_INPUT', async () => {
    const { res, read } = fakeResponse();
    const handled = await handlePreviewWorkspaceApi(
      fakeRequest('GET', '/__adl_preview_api__/workspace/git-vis-first-commit-year'),
      res,
    );
    expect(handled).toBe(true);
    const { statusCode, body } = read();
    expect(statusCode).toBe(400);
    expect(JSON.parse(body)).toMatchObject({
      ok: false,
      error: { code: 'INVALID_INPUT' },
    });
  });
});
