import { afterEach, describe, expect, it, vi } from 'vitest';
import type { AppInfo, RecentWorkspaceEntry } from '@shared/ipc';
import { useAppStore } from '@stores/slicedStore';
import type { StoreState } from '@stores/StoreState';
import { mediaKindFromSrc } from '../markdownPreviewUtils';
import { resolveMarkdownEmbedSrc } from '../markdownEmbed';

const WORKSPACE: RecentWorkspaceEntry = {
  id: 'ws-1',
  path: 'C:/ws/one',
  rootPath: 'C:/ws/one',
  name: 'one',
  lastOpenedAt: 1,
  isPinned: false,
  pinnedOrder: 0,
  unpinnedOrder: 0,
  removedFromSidebar: false,
  available: true,
};

function appInfoWith(rootPath?: string): AppInfo {
  return {
    appName: 'Adlo',
    version: '0.1.0',
    config: {} as AppInfo['config'],
    currentWorkspace: rootPath
      ? {
          id: 'current',
          path: rootPath,
          rootPath,
          name: 'current',
          type: 'unknown',
          status: 'ready',
          createdAt: 0,
          updatedAt: 0,
          lastOpenedAt: 0,
        }
      : undefined,
    recentLogs: [],
    runtime: {} as AppInfo['runtime'],
  };
}

function fakeState(
  patch: Partial<Pick<StoreState, 'appInfo' | 'recentWorkspaces' | 'externalFileRoots'>>,
): StoreState {
  return { ...useAppStore.getState(), ...patch };
}

function installBridge(mediaSource: ReturnType<typeof vi.fn>) {
  Object.defineProperty(window, 'digitalLife', {
    value: { workspace: { mediaSource } },
    configurable: true,
  });
}

function okMedia(url: string) {
  return Promise.resolve({
    ok: true as const,
    data: { url, path: 'x', mime: 'image/png', size: 1, lastModifiedAt: 1 },
  });
}

afterEach(() => {
  Reflect.deleteProperty(window, 'digitalLife');
});

describe('mediaKindFromSrc', () => {
  it('classifies images, audio, video and pdf by extension', () => {
    expect(mediaKindFromSrc('./a.png')).toBe('image');
    expect(mediaKindFromSrc('./a.JPG')).toBe('image');
    expect(mediaKindFromSrc('./a.mp3')).toBe('audio');
    expect(mediaKindFromSrc('./a.wav')).toBe('audio');
    expect(mediaKindFromSrc('./a.mp4')).toBe('video');
    expect(mediaKindFromSrc('./a.webm')).toBe('video');
    expect(mediaKindFromSrc('./a.pdf')).toBe('pdf');
  });

  it('ignores query strings and fragments and defaults to image', () => {
    expect(mediaKindFromSrc('./a.MP4?raw=1#t=2')).toBe('video');
    expect(mediaKindFromSrc('./no-extension')).toBe('image');
    expect(mediaKindFromSrc('./a.png?v=1')).toBe('image');
  });
});

describe('resolveMarkdownEmbedSrc', () => {
  it('passes remote and inline sources through without probing the bridge', async () => {
    const mediaSource = vi.fn();
    installBridge(mediaSource);
    const state = fakeState({ appInfo: appInfoWith('C:/ws/one'), recentWorkspaces: [WORKSPACE] });

    await expect(
      resolveMarkdownEmbedSrc(state, 'ws-1', 'docs/a.md', 'https://example.com/a.png'),
    ).resolves.toBe('https://example.com/a.png');
    await expect(
      resolveMarkdownEmbedSrc(state, 'ws-1', 'docs/a.md', 'data:image/png;base64,AAAA'),
    ).resolves.toBe('data:image/png;base64,AAAA');
    await expect(
      resolveMarkdownEmbedSrc(state, 'ws-1', 'docs/a.md', '//cdn.example.com/a.png'),
    ).resolves.toBe('//cdn.example.com/a.png');
    expect(mediaSource).not.toHaveBeenCalled();
  });

  it('resolves relative paths against the markdown file directory', async () => {
    const mediaSource = vi.fn(() => okMedia('http://127.0.0.1:1/workspace/media?path=a'));
    installBridge(mediaSource);
    const state = fakeState({ appInfo: appInfoWith('C:/ws/one'), recentWorkspaces: [WORKSPACE] });

    await expect(
      resolveMarkdownEmbedSrc(state, 'ws-1', 'docs/guide/intro.md', '../assets/a.png'),
    ).resolves.toBe('http://127.0.0.1:1/workspace/media?path=a');
    expect(mediaSource).toHaveBeenCalledWith('C:/ws/one', 'docs/assets/a.png');
  });

  it('resolves workspace-root, absolute and file:// paths inside the workspace', async () => {
    const mediaSource = vi.fn(() => okMedia('http://media'));
    installBridge(mediaSource);
    const state = fakeState({ appInfo: appInfoWith('C:/ws/one'), recentWorkspaces: [WORKSPACE] });

    await resolveMarkdownEmbedSrc(state, 'ws-1', 'docs/a.md', '/docs/assets/a.png');
    await resolveMarkdownEmbedSrc(state, 'ws-1', 'docs/a.md', 'C:/ws/one/docs/assets/a.png');
    await resolveMarkdownEmbedSrc(
      state,
      'ws-1',
      'docs/a.md',
      'file:///C:/ws/one/docs/assets/a.png',
    );

    expect(mediaSource).toHaveBeenNthCalledWith(1, 'C:/ws/one', 'docs/assets/a.png');
    expect(mediaSource).toHaveBeenNthCalledWith(2, 'C:/ws/one', 'docs/assets/a.png');
    expect(mediaSource).toHaveBeenNthCalledWith(3, 'C:/ws/one', 'docs/assets/a.png');
  });

  it('rejects paths outside the workspace', async () => {
    const mediaSource = vi.fn(() => okMedia('http://media'));
    installBridge(mediaSource);
    const state = fakeState({ appInfo: appInfoWith('C:/ws/one'), recentWorkspaces: [WORKSPACE] });

    await expect(
      resolveMarkdownEmbedSrc(state, 'ws-1', 'docs/a.md', '../../../outside.png'),
    ).resolves.toBeNull();
    await expect(
      resolveMarkdownEmbedSrc(state, 'ws-1', 'docs/a.md', 'D:/other/a.png'),
    ).resolves.toBeNull();
    expect(mediaSource).not.toHaveBeenCalled();
  });

  it('returns null when the current file path is unknown', async () => {
    const mediaSource = vi.fn();
    installBridge(mediaSource);
    const state = fakeState({ appInfo: appInfoWith('C:/ws/one'), recentWorkspaces: [WORKSPACE] });

    await expect(resolveMarkdownEmbedSrc(state, 'ws-1', undefined, './a.png')).resolves.toBeNull();
    expect(mediaSource).not.toHaveBeenCalled();
  });

  it('returns null when the media probe fails', async () => {
    installBridge(
      vi.fn(() =>
        Promise.resolve({ ok: false as const, error: { code: 'NOT_FOUND', message: 'missing' } }),
      ),
    );
    const state = fakeState({ appInfo: appInfoWith('C:/ws/one'), recentWorkspaces: [WORKSPACE] });

    await expect(
      resolveMarkdownEmbedSrc(state, 'ws-1', 'docs/a.md', './a.png'),
    ).resolves.toBeNull();
  });
});
