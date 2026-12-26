import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(),
}));

vi.mock('@tauri-apps/plugin-shell', () => ({
  open: vi.fn(),
}));

import { createTauriBridge } from '../../../tauri-bridge/index';
import { createHttpBridge } from '../../../httpBridge';
import { mockDigitalLifeBridge } from '../../../mock-bridge';
import { createPreviewSearchBridge } from '../../../preview-bridge/preview-search';
import { createPreviewEventsBridge } from '../../../preview-bridge/preview-events';

const TEST_BASE_URL = 'http://127.0.0.1:9999';

describe('workspace freshness IPC parity', () => {
  it('every bridge exposes searchInFiles, searchFileNames and onFilesChanged', () => {
    const previewWorkspace = {
      ...createPreviewSearchBridge({
        currentWorkspace: undefined,
      }),
      ...createPreviewEventsBridge(),
    };
    const bridges = [
      createTauriBridge(TEST_BASE_URL).workspace,
      createHttpBridge({ baseUrl: TEST_BASE_URL }).workspace,
      mockDigitalLifeBridge.workspace,
      previewWorkspace,
    ];
    for (const bridge of bridges) {
      expect(typeof bridge.searchInFiles).toBe('function');
      expect(typeof bridge.searchFileNames).toBe('function');
      expect(typeof bridge.onFilesChanged).toBe('function');
      expect(typeof bridge.setFilesChangedRoots).toBe('function');
    }
  });

  it('onFilesChanged returns a synchronous unsubscribe', () => {
    const unsubscribe = mockDigitalLifeBridge.workspace.onFilesChanged(() => {});
    expect(typeof unsubscribe).toBe('function');
    expect(() => unsubscribe()).not.toThrow();
  });

  it('mock searchInFiles returns an empty page for empty query (aligned with other bridges)', async () => {
    const result = await mockDigitalLifeBridge.workspace.searchInFiles(['anything.md'], '   ');
    expect(result.ok).toBe(true);
    if (result.ok) {
      expect(result.data).toEqual({ hits: [], hasMore: false });
    }
  });

  it('mock searchInFiles skips unknown paths without throwing', async () => {
    const result = await mockDigitalLifeBridge.workspace.searchInFiles(['nope/missing.md'], 'x');
    expect(result.ok).toBe(true);
    if (result.ok) {
      expect(result.data).toEqual({ hits: [], hasMore: false });
    }
  });

  it('mock search returns an empty page for empty query (aligned with other bridges)', async () => {
    // 空查询若不短路，`''.includes` 恒真会把所有行当命中（与 Rust/dev 端行为分叉）。
    const result = await mockDigitalLifeBridge.workspace.search('   ');
    expect(result.ok).toBe(true);
    if (result.ok) {
      expect(result.data).toEqual({ hits: [], hasMore: false });
    }
  });

  it('every bridge accepts the paging window and answers with a result page', async () => {
    // 分页窗口是四端共享契约：`hasMore` 必须来自后端（不能靠“等于上限”推断），
    // 故窗口参数与页对象形状在四端保持一致。网络端签名一致由类型系统保证，
    // 此处对可直接调用的 mock 端做行为断言。
    const result = await mockDigitalLifeBridge.workspace.searchInFiles(['nope/missing.md'], 'x', {
      offset: 0,
      limit: 1,
    });
    expect(result.ok).toBe(true);
    if (result.ok) {
      expect(result.data).toEqual({ hits: [], hasMore: false });
      expect(Array.isArray(result.data.hits)).toBe(true);
    }
  });

  it('mock listTreeForWorkspace wraps the tree with fromCache:false (allowStale always misses)', async () => {
    const result = await mockDigitalLifeBridge.workspace.listTreeForWorkspace('/mock/ws', {
      allowStale: true,
    });
    expect(result.ok).toBe(true);
    if (result.ok) {
      expect(result.data.fromCache).toBe(false);
      expect(Array.isArray(result.data.tree)).toBe(true);
      expect(typeof result.data.capturedAt).toBe('number');
    }
  });

  it('mock listTree wraps the tree with fromCache:false (allowStale always misses)', async () => {
    const result = await mockDigitalLifeBridge.workspace.listTree({ allowStale: true });
    expect(result.ok).toBe(true);
    if (result.ok) {
      expect(result.data.fromCache).toBe(false);
      expect(Array.isArray(result.data.tree)).toBe(true);
      expect(typeof result.data.capturedAt).toBe('number');
    }
  });
  it('mock searchFileNames skips excluded paths and pages with precise hasMore', async () => {
    const { documents } = await import('../../../mock/mock-shared-workspace');
    documents.set('parity-dir/app-one.md', 'x');
    documents.set('parity-dir/app-two.md', 'x');
    documents.set('parity-dir/skip-app.md', 'x');
    try {
      const page = await mockDigitalLifeBridge.workspace.searchFileNames(
        'app',
        { offset: 0, limit: 1 },
        { excludedPaths: ['parity-dir/skip-app.md'] },
      );
      expect(page.ok).toBe(true);
      if (page.ok) {
        expect(page.data.hits).toHaveLength(1);
        expect(page.data.hasMore).toBe(true);
        expect(page.data.hits[0].name.startsWith('app-')).toBe(true);
      }
      const rest = await mockDigitalLifeBridge.workspace.searchFileNames(
        'app',
        { offset: 1, limit: 10 },
        { excludedPaths: ['parity-dir/skip-app.md'] },
      );
      expect(rest.ok).toBe(true);
      if (rest.ok) {
        expect(rest.data.hits).toHaveLength(1);
        expect(rest.data.hasMore).toBe(false);
      }
    } finally {
      documents.delete('parity-dir/app-one.md');
      documents.delete('parity-dir/app-two.md');
      documents.delete('parity-dir/skip-app.md');
    }
  });

  it('mock search applies excludedPaths (manual list only, no gitignore equivalent)', async () => {
    // mock 只实现手动名单（无内存 gitignore 对应物，注释已声明）：
    // 钉住"仅手动名单"语义，避免与后端分歧无声扩大。
    const { documents } = await import('../../../mock/mock-shared-workspace');
    documents.set('parity-keep.md', 'needle here');
    documents.set('parity-skip.md', 'needle here');
    try {
      const result = await mockDigitalLifeBridge.workspace.search('needle', undefined, {
        excludedPaths: ['parity-skip.md'],
      });
      expect(result.ok).toBe(true);
      if (result.ok) {
        expect(result.data.hits.map((h) => h.path)).toEqual(['parity-keep.md']);
      }
    } finally {
      documents.delete('parity-keep.md');
      documents.delete('parity-skip.md');
    }
  });
});
