import { describe, expect, it } from 'vitest';
import {
  normalizeWorkspaceRelativePath,
  scopedFileKey,
  mergeDirtyEditorPaths,
  removeDirtyEditorPath,
  removeDirtyEditorPathTree,
  dirtyEditorPathsForWorkspace,
  buildDirtyPathsByWorkspace,
  dirtyEditorPathsForServer,
  filterDirtyEditorPathsForWorkspace,
  findWorkspaceIdByPathOrRoot,
  filterDiagnosticsForPath,
  detectEditorLanguage,
  findFirstDiagnostic,
} from './workspacePaths';

describe('workspacePaths', () => {
  describe('normalizeWorkspaceRelativePath', () => {
    it('normalizes Windows backslashes to forward slashes', () => {
      expect(normalizeWorkspaceRelativePath('src\\components\\Button.tsx')).toBe(
        'src/components/Button.tsx',
      );
    });

    it('keeps Unix paths unchanged', () => {
      expect(normalizeWorkspaceRelativePath('src/components/Button.tsx')).toBe(
        'src/components/Button.tsx',
      );
    });

    it('trims whitespace', () => {
      expect(normalizeWorkspaceRelativePath('  src/file.tsx  ')).toBe('src/file.tsx');
    });

    it('handles empty string', () => {
      expect(normalizeWorkspaceRelativePath('')).toBe('');
    });
  });

  describe('dirty editor path scope helpers', () => {
    it('keys dirty marks by workspace and relative path', () => {
      expect(scopedFileKey('ws-1', 'src\\a.ts')).toBe('ws-1:src/a.ts');
      const result = mergeDirtyEditorPaths([], 'ws-1', 'src\\a.ts', true);
      expect(result).toEqual(['ws-1:src/a.ts']);
    });

    it('keeps the same relative path in two workspaces as separate dirty entries', () => {
      const wt = mergeDirtyEditorPaths([], 'ws-wt', 'README.md', true);
      expect(dirtyEditorPathsForWorkspace(wt, 'ws-wt')).toEqual(new Set(['README.md']));
      expect(dirtyEditorPathsForWorkspace(wt, 'ws-main')).toEqual(new Set());
      const both = mergeDirtyEditorPaths(wt, 'ws-main', 'README.md', true);
      expect(both).toHaveLength(2);
    });

    it('removes only the matching workspace entry', () => {
      const current = ['ws-wt:README.md', 'ws-main:README.md'];
      expect(removeDirtyEditorPath(current, 'ws-wt', 'README.md')).toEqual(['ws-main:README.md']);
    });

    it('removes exact path and descendants only in the target workspace', () => {
      const current = ['ws-1:src', 'ws-1:src/a.ts', 'ws-1:src2/a.ts', 'ws-2:src/a.ts'];
      expect(removeDirtyEditorPathTree(current, 'ws-1', 'src')).toEqual([
        'ws-1:src2/a.ts',
        'ws-2:src/a.ts',
      ]);
    });

    it('builds per-workspace dirty sets from scoped keys', () => {
      const byWorkspace = buildDirtyPathsByWorkspace(
        ['ws-1:README.md', 'ws-2:README.md', 'ws-2:src/a.ts'],
        [{ id: 'ws-1' }, { id: 'ws-2' }, { id: 'ws-3' }],
      );
      expect(byWorkspace.get('ws-1')).toEqual(new Set(['README.md']));
      expect(byWorkspace.get('ws-2')).toEqual(new Set(['README.md', 'src/a.ts']));
      expect(byWorkspace.get('ws-3')).toEqual(new Set());
    });

    it('sends only the current workspace relative paths to the server', () => {
      expect(
        dirtyEditorPathsForServer(
          ['ws-main:README.md', 'ws-wt:README.md', 'ws-wt:src/a.ts'],
          'ws-main',
        ),
      ).toEqual(['README.md']);
    });

    it('filters out a removed workspace without touching other workspaces', () => {
      expect(
        filterDirtyEditorPathsForWorkspace(['ws-1:README.md', 'ws-2:README.md'], 'ws-1'),
      ).toEqual(['ws-2:README.md']);
    });

    it('removes a dirty mark when isDirty is false only in the target workspace', () => {
      expect(mergeDirtyEditorPaths(['ws-1:a.ts', 'ws-2:a.ts'], 'ws-1', 'a.ts', false)).toEqual([
        'ws-2:a.ts',
      ]);
    });

    it('dedupes repeated dirty marks for the same workspace and path', () => {
      const once = mergeDirtyEditorPaths([], 'ws-1', 'a.ts', true);
      expect(mergeDirtyEditorPaths(once, 'ws-1', 'a.ts', true)).toEqual(['ws-1:a.ts']);
    });

    it('finds workspace ids by path or rootPath', () => {
      const workspaces = [
        { id: 'ws-1', path: '/repo', rootPath: '/repo-root' },
        { id: 'ws-2', path: '/other' },
      ];
      expect(findWorkspaceIdByPathOrRoot(workspaces, '/repo')).toBe('ws-1');
      expect(findWorkspaceIdByPathOrRoot(workspaces, '/repo-root')).toBe('ws-1');
      expect(findWorkspaceIdByPathOrRoot(workspaces, '/missing')).toBeUndefined();
    });

    it('handles empty path without changing current marks', () => {
      const current = ['ws-1:file.ts'];
      expect(mergeDirtyEditorPaths(current, 'ws-1', '', true)).toEqual(current);
    });
  });

  describe('detectEditorLanguage', () => {
    it('detects TypeScript', () => {
      expect(detectEditorLanguage('file.ts')).toBe('typescript');
      expect(detectEditorLanguage('file.tsx')).toBe('typescript');
    });

    it('detects JavaScript', () => {
      expect(detectEditorLanguage('file.js')).toBe('javascript');
      expect(detectEditorLanguage('file.jsx')).toBe('javascript');
      expect(detectEditorLanguage('file.mjs')).toBe('javascript');
    });

    it('detects Rust', () => {
      expect(detectEditorLanguage('file.rs')).toBe('rust');
    });

    it('detects Python', () => {
      expect(detectEditorLanguage('file.py')).toBe('python');
    });

    it('detects JSON', () => {
      expect(detectEditorLanguage('file.json')).toBe('json');
    });

    it('detects YAML', () => {
      expect(detectEditorLanguage('file.yaml')).toBe('yaml');
      expect(detectEditorLanguage('file.yml')).toBe('yaml');
    });

    it('detects Markdown', () => {
      expect(detectEditorLanguage('file.md')).toBe('markdown');
      expect(detectEditorLanguage('file.markdown')).toBe('markdown');
    });

    it('returns fallback when provided', () => {
      expect(detectEditorLanguage('file.unknown', 'custom')).toBe('custom');
    });

    it('returns plaintext for unknown extension', () => {
      expect(detectEditorLanguage('file.xyz')).toBe('plaintext');
    });

    it('returns plaintext for no extension', () => {
      expect(detectEditorLanguage('Makefile')).toBe('plaintext');
    });

    it('is case insensitive', () => {
      expect(detectEditorLanguage('file.TS')).toBe('typescript');
      expect(detectEditorLanguage('file.PY')).toBe('python');
    });

    it('detects shell', () => {
      expect(detectEditorLanguage('file.sh')).toBe('shell');
      expect(detectEditorLanguage('file.bash')).toBe('shell');
      expect(detectEditorLanguage('file.zsh')).toBe('shell');
    });

    it('detects C++', () => {
      expect(detectEditorLanguage('file.cpp')).toBe('cpp');
      expect(detectEditorLanguage('file.h')).toBe('cpp');
      expect(detectEditorLanguage('file.hpp')).toBe('cpp');
    });
  });

  describe('filterDiagnosticsForPath', () => {
    const mockDiagnostics = [
      {
        id: 'd1',
        source: 'typescript' as const,
        path: 'src/file1.ts',
        severity: 'error' as const,
        message: 'Error 1',
      },
      {
        id: 'd2',
        source: 'typescript' as const,
        path: 'src/file2.ts',
        severity: 'warning' as const,
        message: 'Warning 1',
      },
      {
        id: 'd3',
        source: 'typescript' as const,
        path: 'other/file.ts',
        severity: 'error' as const,
        message: 'Error 2',
      },
    ];

    it('filters diagnostics for exact path match', () => {
      const result = filterDiagnosticsForPath(mockDiagnostics, 'src/file1.ts');
      expect(result).toHaveLength(1);
      expect(result[0].path).toBe('src/file1.ts');
    });

    it('handles Windows path separators', () => {
      const result = filterDiagnosticsForPath(mockDiagnostics, 'src\\file1.ts');
      expect(result).toHaveLength(1);
    });

    it('returns all diagnostics when no path provided', () => {
      const result = filterDiagnosticsForPath(mockDiagnostics);
      expect(result).toHaveLength(3);
    });

    it('is case insensitive', () => {
      const result = filterDiagnosticsForPath(mockDiagnostics, 'SRC/file1.ts');
      expect(result).toHaveLength(1);
    });

    it('returns empty array for non-matching path', () => {
      const result = filterDiagnosticsForPath(mockDiagnostics, 'nonexistent.ts');
      expect(result).toHaveLength(0);
    });
  });

  describe('findFirstDiagnostic', () => {
    it('returns first error when present', () => {
      const diagnostics = [
        {
          id: 'd1',
          source: 'typescript' as const,
          path: 'file1.ts',
          severity: 'warning' as const,
          message: 'Warning',
        },
        {
          id: 'd2',
          source: 'typescript' as const,
          path: 'file2.ts',
          severity: 'error' as const,
          message: 'Error',
        },
      ];
      const result = findFirstDiagnostic(diagnostics);
      expect(result?.severity).toBe('error');
    });

    it('returns first diagnostic when no errors', () => {
      const diagnostics = [
        {
          id: 'd1',
          source: 'typescript' as const,
          path: 'file1.ts',
          severity: 'warning' as const,
          message: 'Warning',
        },
        {
          id: 'd2',
          source: 'typescript' as const,
          path: 'file2.ts',
          severity: 'info' as const,
          message: 'Info',
        },
      ];
      const result = findFirstDiagnostic(diagnostics);
      expect(result?.path).toBe('file1.ts');
    });

    it('returns undefined for empty array', () => {
      const result = findFirstDiagnostic([]);
      expect(result).toBeUndefined();
    });
  });
});
