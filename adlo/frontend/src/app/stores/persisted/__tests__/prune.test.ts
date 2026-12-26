import { describe, it, expect } from 'vitest';
import {
  pruneByWorkspaceId,
  pruneDirExpansion,
  pruneByTabId,
  prunePathPrefix,
  pruneBrowserTreeExpanded,
} from '../prune';
import type { PruneCtx } from '../entry';
import type { TreeExpansion } from '../../slices/uiSliceTypes';

function ctx(partial: Partial<PruneCtx> = {}): PruneCtx {
  return {
    workspaceIds: new Set<string>(),
    tabIds: new Set<string>(),
    ...partial,
  };
}

describe('pruneByWorkspaceId', () => {
  it('NEGATIVE: skips entirely when the workspace list is empty (R7)', () => {
    const value = { workspace_a: true, workspace_b: false };
    const result = pruneByWorkspaceId(value, ctx());
    expect(result.changed).toBe(false);
    expect(result.value).toEqual(value);
  });

  it('removes entries whose workspace no longer exists', () => {
    const result = pruneByWorkspaceId(
      { workspace_a: true, workspace_b: true },
      ctx({
        workspaceIds: new Set(['workspace_a']),
      }),
    );
    expect(result.changed).toBe(true);
    expect(result.value).toEqual({ workspace_a: true });
  });
});

describe('pruneDirExpansion', () => {
  it('NEGATIVE: skips entirely when the workspace list is empty (R7)', () => {
    const value: Record<string, TreeExpansion> = {
      workspace_a: { expanded: { src: true }, manualCollapsed: { docs: true } },
    };
    const result = pruneDirExpansion(value, ctx());
    expect(result.changed).toBe(false);
    expect(result.value).toBe(value);
  });

  it('keeps directory expansion paths under existing workspaces as-is', () => {
    const value: Record<string, TreeExpansion> = {
      workspace_a: { expanded: { src: true, 'src/legacy': true } },
    };
    const result = pruneDirExpansion(value, ctx({ workspaceIds: new Set(['workspace_a']) }));
    expect(result.changed).toBe(false);
    expect(result.value).toBe(value);
  });

  it('repairs a conflicting manualCollapsed entry even without going through read', () => {
    const result = pruneDirExpansion(
      { workspace_a: { expanded: { src: true }, manualCollapsed: { src: true } } },
      ctx({ workspaceIds: new Set(['workspace_a']) }),
    );
    expect(result.changed).toBe(true);
    expect(result.value.workspace_a).toEqual({
      expanded: { src: true },
      manualCollapsed: undefined,
    });
  });

  it('keeps the record and its reference when nothing is stale', () => {
    const value: Record<string, TreeExpansion> = {
      workspace_a: { expanded: { src: true }, manualCollapsed: { docs: true } },
    };
    const result = pruneDirExpansion(value, ctx({ workspaceIds: new Set(['workspace_a']) }));
    expect(result.changed).toBe(false);
    expect(result.value).toBe(value);
    expect(result.value.workspace_a).toBe(value.workspace_a);
  });

  it('drops the whole record when the workspace is gone', () => {
    const result = pruneDirExpansion(
      {
        workspace_a: { expanded: { src: true } },
        workspace_gone: { expanded: { docs: true } },
      },
      ctx({ workspaceIds: new Set(['workspace_a']) }),
    );
    expect(result.changed).toBe(true);
    expect(result.value.workspace_gone).toBeUndefined();
    expect(result.value.workspace_a?.expanded).toEqual({ src: true });
  });
});

describe('pruneByTabId', () => {
  it('NEGATIVE: skips when the tab list is empty', () => {
    expect(pruneByTabId({ 'terminal-1': 12 }, ctx()).changed).toBe(false);
  });

  it('drops unknown tabs', () => {
    const result = pruneByTabId(
      { 'terminal-1': 12, 'terminal-2': 30 },
      ctx({ tabIds: new Set(['terminal-1']) }),
    );
    expect(result.value).toEqual({ 'terminal-1': 12 });
  });
});

describe('prunePathPrefix', () => {
  it('drops the path itself and every descendant', () => {
    const result = prunePathPrefix(
      { src: true, 'src/legacy': true, 'src/legacy/deep': true, docs: false },
      'src/legacy',
    );
    expect(result.changed).toBe(true);
    expect(result.value).toEqual({ src: true, docs: false });
  });

  it('does not drop sibling paths sharing a name prefix', () => {
    const result = prunePathPrefix({ 'src-legacy': true, src: true }, 'src');
    expect(result.value).toEqual({ 'src-legacy': true });
  });

  it('returns the input unchanged when nothing matches the removed path', () => {
    const value = { src: true, docs: false };
    const result = prunePathPrefix(value, 'vendor');
    expect(result.changed).toBe(false);
    expect(result.value).toEqual(value);
  });
});

describe('pruneBrowserTreeExpanded', () => {
  it('NEGATIVE: skips entirely when either reference list is empty', () => {
    const value = { 'workspace:ws-a': true, 'tab:k:tab-a': true };
    const emptyWorkspaces = pruneBrowserTreeExpanded(value, ctx({ tabIds: new Set(['tab-a']) }));
    expect(emptyWorkspaces.changed).toBe(false);
    expect(emptyWorkspaces.value).toEqual(value);

    const emptyTabs = pruneBrowserTreeExpanded(value, ctx({ workspaceIds: new Set(['ws-a']) }));
    expect(emptyTabs.changed).toBe(false);
    expect(emptyTabs.value).toEqual(value);
  });

  it('drops orphan workspace paths', () => {
    const result = pruneBrowserTreeExpanded(
      { 'workspace:ws-a': true, 'workspace:ws-gone': true, 'tab:key-1:tab-a': false },
      ctx({ workspaceIds: new Set(['ws-a']), tabIds: new Set(['tab-a']) }),
    );
    expect(result.changed).toBe(true);
    expect(result.value).toEqual({ 'workspace:ws-a': true, 'tab:key-1:tab-a': false });
  });

  it('keeps folder paths even when the folder no longer exists', () => {
    const value = {
      'folder:folder-gone': true,
      'history:year:2026': false,
      'tab:key-1:tab-a': true,
    };
    const result = pruneBrowserTreeExpanded(
      value,
      ctx({ workspaceIds: new Set(['ws-a']), tabIds: new Set(['tab-a']) }),
    );
    expect(result.changed).toBe(false);
    expect(result.value).toEqual(value);
  });
});
