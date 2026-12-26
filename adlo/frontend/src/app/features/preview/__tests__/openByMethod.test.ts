import { beforeEach, describe, expect, it, vi } from 'vitest';

const openBrowserUrl = vi.fn(() => 't1');
const openFileForWorkspace = vi.fn();
let config: { linkOpenMethod?: string };
let recentWorkspaces: { id: string; path: string; rootPath: string }[] = [];
let trees: Record<string, { name: string; path: string; kind: string; children: unknown[] }[]> = {};
const setFileTreeClickedNode = vi.fn();
const requestFileTreeReveal = vi.fn();
const setFileTreePathExpanded = vi.fn();
const openFileOutsideWorkspaces = vi.fn(async () => true);
const navigateRightTool = vi.fn();
const showToast = vi.fn();
const ensureWorkspacePathLoaded = vi.fn();
let externalFileRoots: Record<string, string> = {};

vi.mock('@stores/slicedStore', () => ({
  useAppStore: {
    getState: () => ({
      appInfo: { config, currentWorkspace: { id: 'ws1', path: 'C:/ws', rootPath: 'C:/ws' } },
      recentWorkspaces,
      externalFileRoots,
      workspaceTrees: trees,
      setFileTreeClickedNode,
      requestFileTreeReveal,
      setFileTreePathExpanded,
      openBrowserUrl,
      openFileForWorkspace,
      openFileOutsideWorkspaces,
      navigateRightTool,
      showToast,
      ensureWorkspacePathLoaded,
    }),
  },
}));

import {
  openFileByMethod,
  openMarkdownFileLink,
  openUrlByMethod,
  resolveMarkdownAssetRelative,
  resolveLinkWorkspace,
  resolveMarkdownFileLink,
  resolveOwningWorkspace,
} from '../openByMethod';

beforeEach(() => {
  vi.clearAllMocks();
  openFileOutsideWorkspaces.mockResolvedValue(true);
  recentWorkspaces = [];
  externalFileRoots = {};
  trees = {};
  ensureWorkspacePathLoaded.mockImplementation(
    async (wsId: string, _workspacePath: string, rel: string, kind = 'any') => {
      const roots = trees[wsId] as
        | { name: string; path: string; kind: string; children: unknown[] }[]
        | undefined;
      if (!roots) {
        return null;
      }
      const segments = rel.split('/').filter(Boolean);
      let nodes = roots;
      let node: { name: string; kind: string; children: unknown[] } | undefined;
      const canonical: string[] = [];
      for (const segment of segments) {
        node = nodes.find((candidate) => candidate.name.toLowerCase() === segment.toLowerCase()) as
          | { name: string; kind: string; children: unknown[] }
          | undefined;
        if (!node) {
          return null;
        }
        canonical.push(node.name);
        nodes = node.children as typeof roots;
      }
      if (!node) {
        return null;
      }
      if (kind === 'directory' && node.kind !== 'directory') {
        return null;
      }
      if (kind === 'file' && node.kind !== 'file') {
        return null;
      }
      return canonical.join('/');
    },
  );
});

describe('openUrlByMethod', () => {
  it('opens in center', () => {
    config = { linkOpenMethod: 'middle' };
    openUrlByMethod('https://a.com');
    expect(openBrowserUrl).toHaveBeenCalledWith({
      url: 'https://a.com',
      location: 'center',
    });
    expect(navigateRightTool).not.toHaveBeenCalled();
  });
  it('opens in the right panel as a new tab', () => {
    config = { linkOpenMethod: 'panel' };
    openUrlByMethod('https://a.com');
    expect(openBrowserUrl).toHaveBeenCalledWith({
      url: 'https://a.com',
      location: 'panel',
    });
    expect(navigateRightTool).not.toHaveBeenCalled();
  });
  it('defaults to center when linkOpenMethod is unset', () => {
    config = {};
    openUrlByMethod('https://b.com');
    expect(openBrowserUrl).toHaveBeenCalledWith({
      url: 'https://b.com',
      location: 'center',
    });
  });
});

describe('openFileByMethod', () => {
  it('loads the target path chain then opens in the visible file panel within the workspace', async () => {
    config = { linkOpenMethod: 'panel' };
    trees = {
      ws1: [
        {
          name: 'src',
          path: 'src',
          kind: 'directory',
          children: [{ name: 'a.md', path: 'src/a.md', kind: 'file', children: [] }],
        },
      ],
    };
    await openFileByMethod('C:/ws/src/a.md');
    expect(ensureWorkspacePathLoaded).toHaveBeenCalledWith('ws1', 'C:/ws', 'src/a.md', 'any');
    expect(openFileForWorkspace).toHaveBeenCalledWith('ws1', 'C:/ws', 'src/a.md');
    expect(navigateRightTool).toHaveBeenCalledWith('files');
    expect(openFileOutsideWorkspaces).not.toHaveBeenCalled();
  });
  it('opens in the file-owning workspace instead of the current one', async () => {
    config = { linkOpenMethod: 'panel' };
    recentWorkspaces = [{ id: 'ws2', path: 'C:/ws2', rootPath: 'C:/ws2' }];
    trees = {
      ws2: [
        {
          name: 'src',
          path: 'src',
          kind: 'directory',
          children: [{ name: 'a.md', path: 'src/a.md', kind: 'file', children: [] }],
        },
      ],
    };
    await openFileByMethod('C:/ws2/src/a.md', 'ws2');
    expect(ensureWorkspacePathLoaded).toHaveBeenCalledWith('ws2', 'C:/ws2', 'src/a.md', 'any');
    expect(openFileForWorkspace).toHaveBeenCalledWith('ws2', 'C:/ws2', 'src/a.md');
    expect(navigateRightTool).toHaveBeenCalledWith('files');
    recentWorkspaces = [];
  });

  it('infers the owning recent workspace from an absolute agent-link path', async () => {
    config = { linkOpenMethod: 'panel' };
    recentWorkspaces = [
      { id: 'ws2', path: 'E:/Test-Workspace-1', rootPath: 'E:/Test-Workspace-1' },
      { id: 'ws3', path: 'E:/Test-Workspace-1/nested', rootPath: 'E:/Test-Workspace-1/nested' },
    ];
    await openFileByMethod('E:\\Test-Workspace-1\\current-time.md');
    expect(ensureWorkspacePathLoaded).toHaveBeenCalledWith(
      'ws2',
      'E:/Test-Workspace-1',
      'current-time.md',
      'any',
    );
    expect(openFileForWorkspace).toHaveBeenCalledWith(
      'ws2',
      'E:/Test-Workspace-1',
      'current-time.md',
    );
    recentWorkspaces = [];
  });

  it('opens a file outside every workspace through the hidden workspace', async () => {
    config = { linkOpenMethod: 'panel' };
    await openFileByMethod('E:\\Downloads\\photo.png');
    expect(openFileForWorkspace).not.toHaveBeenCalled();
    expect(openFileOutsideWorkspaces).toHaveBeenCalledWith('E:\\Downloads\\photo.png');
    expect(navigateRightTool).toHaveBeenCalledWith('files');
  });

  it('does not switch the panel and warns when the path cannot be parsed', async () => {
    openFileOutsideWorkspaces.mockResolvedValueOnce(false);
    config = { linkOpenMethod: 'panel' };
    await openFileByMethod('docs\\relative.md');
    expect(showToast).toHaveBeenCalledWith(expect.any(String), 'warning');
    expect(navigateRightTool).not.toHaveBeenCalled();
  });

  it('still opens the file when the path chain cannot be loaded (fallback read error)', async () => {
    config = { linkOpenMethod: 'panel' };
    trees = {};
    ensureWorkspacePathLoaded.mockResolvedValueOnce(null);
    await openFileByMethod('C:/ws/docs/missing.md');
    expect(openFileForWorkspace).toHaveBeenCalledWith('ws1', 'C:/ws', 'docs/missing.md');
    expect(navigateRightTool).toHaveBeenCalledWith('files');
  });
});

describe('resolveOwningWorkspace', () => {
  it('ignores hidden external workspaces so real workspaces always win', () => {
    recentWorkspaces = [
      { id: 'workspace_real', path: 'E:/Downloads', rootPath: 'E:/Downloads' },
      { id: 'external-abc-123', path: 'E:/Downloads/sub', rootPath: 'E:/Downloads/sub' },
    ];
    expect(resolveOwningWorkspace('E:/Downloads/sub/photo.png')).toEqual({
      id: 'workspace_real',
      root: 'E:/Downloads',
    });
  });
});

describe('resolveLinkWorkspace', () => {
  it('prefers the file-owning workspace over the current one', () => {
    recentWorkspaces = [{ id: 'ws2', path: 'C:/ws2', rootPath: 'C:/ws2' }];
    expect(resolveLinkWorkspace('ws2')).toEqual({ id: 'ws2', root: 'C:/ws2' });
    recentWorkspaces = [];
  });
  it('falls back to the current workspace for unknown ids', () => {
    expect(resolveLinkWorkspace('nope')).toEqual({ id: 'ws1', root: 'C:/ws' });
    expect(resolveLinkWorkspace(undefined)).toEqual({ id: 'ws1', root: 'C:/ws' });
  });
});

describe('resolveMarkdownFileLink', () => {
  it('resolves a same-directory relative link', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'docs/readme.md', 'other.md')).toBe(
      'C:\\ws\\docs\\other.md',
    );
  });
  it('resolves a relative link for a workspace-root file', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'readme.md', 'other.md')).toBe('C:\\ws\\other.md');
  });
  it('resolves a parent-directory link with ..', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'docs/sub/a.md', '../b.md')).toBe(
      'C:\\ws\\docs\\b.md',
    );
  });
  it('returns null when a relative link escapes the workspace', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'a.md', '../../b.md')).toBeNull();
  });
  it('resolves an absolute path inside the workspace', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'a.md', 'C:/ws/src/x.md')).toBe('C:\\ws\\src\\x.md');
  });
  it('returns null for an absolute path outside the workspace', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'a.md', 'D:/other/x.md')).toBeNull();
  });
  it('returns null for an absolute path that escapes the workspace via ..', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'a.md', 'C:/ws/../x.md')).toBeNull();
  });
  it('resolves a file:// URL inside the workspace', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'a.md', 'file:///C:/ws/src/x.md')).toBe(
      'C:\\ws\\src\\x.md',
    );
  });
  it('returns null for a file:// URL that escapes the workspace via ..', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'a.md', 'file:///C:/ws/../x.md')).toBeNull();
  });
  it('treats a leading slash as workspace-root relative', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'docs/a.md', '/src/x.md')).toBe('C:\\ws\\src\\x.md');
  });
  it('strips hash fragments from relative file links', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'docs/a.md', 'other.md#sec')).toBe(
      'C:\\ws\\docs\\other.md',
    );
  });

  it('strips hash fragments from absolute file links', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'a.md', 'C:/ws/src/x.md#sec')).toBe(
      'C:\\ws\\src\\x.md',
    );
  });

  it('returns null for an empty href', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'a.md', '   ')).toBeNull();
  });
  it('decodes percent-encoded relative file links', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'docs/a.md', 'my%20file.md')).toBe(
      'C:\\ws\\docs\\my file.md',
    );
  });
  it('strips query strings from file links', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'docs/a.md', 'other.md?raw=true')).toBe(
      'C:\\ws\\docs\\other.md',
    );
  });
  it('rejects UNC network paths instead of rewriting them into the workspace', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'a.md', '\\\\server\\share\\x.md')).toBeNull();
  });
  it('rejects protocol-relative network URLs instead of resolving them as files', () => {
    expect(resolveMarkdownFileLink('C:\\ws', 'a.md', '//cdn.example.com/x.md')).toBeNull();
  });
});

describe('resolveMarkdownAssetRelative', () => {
  it('resolves a relative asset against the markdown file directory', () => {
    expect(resolveMarkdownAssetRelative('C:\\ws', 'docs/guide/intro.md', '../assets/a.png')).toBe(
      'docs/assets/a.png',
    );
  });

  it('treats a leading slash as workspace-root relative', () => {
    expect(resolveMarkdownAssetRelative('C:\\ws', 'docs/a.md', '/docs/assets/a.png')).toBe(
      'docs/assets/a.png',
    );
  });

  it('accepts absolute and file:// paths inside the workspace', () => {
    expect(resolveMarkdownAssetRelative('C:\\ws', 'a.md', 'C:\\ws\\docs\\a.png')).toBe(
      'docs/a.png',
    );
    expect(resolveMarkdownAssetRelative('C:\\ws', 'a.md', 'file:///C:/ws/docs/a.png')).toBe(
      'docs/a.png',
    );
  });

  it('returns null for paths outside the workspace', () => {
    expect(resolveMarkdownAssetRelative('C:\\ws', 'a.md', '../../outside.png')).toBeNull();
    expect(resolveMarkdownAssetRelative('C:\\ws', 'a.md', 'D:/other/a.png')).toBeNull();
  });
});

describe('openMarkdownFileLink', () => {
  it('reveals a known directory link instead of reading it as a file', async () => {
    config = { linkOpenMethod: 'panel' };
    trees = {
      ws1: [
        {
          name: 'docs',
          path: 'docs',
          kind: 'directory',
          children: [],
        },
      ],
    };
    await openMarkdownFileLink('ws1', 'a.md', 'docs/');
    expect(ensureWorkspacePathLoaded).toHaveBeenCalledWith('ws1', 'C:/ws', 'docs', 'any');
    expect(setFileTreeClickedNode).toHaveBeenCalledWith('ws1', 'docs', 'directory');
    expect(requestFileTreeReveal).toHaveBeenCalledWith('ws1', 'docs');
    expect(openFileForWorkspace).not.toHaveBeenCalled();
  });

  it('loads the path chain once and opens a file link through the owning workspace', async () => {
    config = { linkOpenMethod: 'panel' };
    trees = {
      ws1: [
        {
          name: 'docs',
          path: 'docs',
          kind: 'directory',
          children: [{ name: 'other.md', path: 'docs/other.md', kind: 'file', children: [] }],
        },
      ],
    };
    await openMarkdownFileLink('ws1', 'docs/a.md', 'other.md');
    expect(ensureWorkspacePathLoaded).toHaveBeenCalledTimes(1);
    expect(ensureWorkspacePathLoaded).toHaveBeenCalledWith('ws1', 'C:/ws', 'docs/other.md', 'any');
    expect(openFileForWorkspace).toHaveBeenCalledWith('ws1', 'C:/ws', 'docs/other.md');
    expect(setFileTreeClickedNode).toHaveBeenCalledWith('ws1', 'docs/other.md', 'file');
    expect(requestFileTreeReveal).toHaveBeenCalledWith('ws1', 'docs/other.md');
  });

  it('reveals an unloaded directory-shaped link without reading it as a file', async () => {
    config = { linkOpenMethod: 'panel' };
    trees = {};
    await openMarkdownFileLink('ws1', 'a.md', 'newdir/');
    // 路径链加载失败 → 尾部分隔符表明是目录：只做目录揭示，不调文件读取。
    expect(setFileTreeClickedNode).toHaveBeenCalledWith('ws1', 'newdir', 'directory');
    expect(openFileForWorkspace).not.toHaveBeenCalled();
  });

  it('still reveals as directory when the link carries a query string', async () => {
    config = { linkOpenMethod: 'panel' };
    trees = {};
    await openMarkdownFileLink('ws1', 'a.md', 'newdir/?raw=true');
    expect(setFileTreeClickedNode).toHaveBeenCalledWith('ws1', 'newdir', 'directory');
    expect(openFileForWorkspace).not.toHaveBeenCalled();
  });

  it('falls back to opening a missing file link so the read error is surfaced', async () => {
    config = { linkOpenMethod: 'panel' };
    trees = {};
    await openMarkdownFileLink('ws1', 'a.md', 'missing.md');
    expect(setFileTreeClickedNode).toHaveBeenCalledWith('ws1', 'missing.md', 'file');
    expect(openFileForWorkspace).toHaveBeenCalledWith('ws1', 'C:/ws', 'missing.md');
  });
});
