import { describe, it, expect, beforeEach } from 'vitest';
import { hydrateAll, resetHydrationForTest } from '@stores/persisted/hydrate';
import { terminalCompositeHydrators } from '@stores/persisted/terminalComposite';
import { persistTerminalTabs } from '@stores/persisted/terminalTabs';
import { flushCrossSliceWrites } from '@stores/storageHelpers';
import type { StoreState } from '@stores/StoreState';

const VALID_PANE = {
  id: 'p1',
  profile: 'powershell',
  status: 'idle',
  colorIndex: 0,
} as const;

const VALID_TAB = {
  id: 't1',
  workspaceId: 'ws-1',
  title: 'PowerShell',
  profile: 'powershell',
  panes: [VALID_PANE],
  activePaneId: 'p1',
  sortOrder: 1,
} as const;

describe('terminal composite hydration', () => {
  beforeEach(() => {
    localStorage.clear();
    resetHydrationForTest();
  });

  it('rebuilds terminalTabsById from persisted tabs', () => {
    localStorage.setItem('adl:terminal.tabs', JSON.stringify([VALID_TAB]));
    const patch = hydrateAll().patch;
    expect(patch.terminalTabsById).toEqual({ t1: VALID_TAB });
  });

  it('persists a projection without session ids and hydrates every pane as idle', () => {
    const deadTab = {
      ...VALID_TAB,
      panes: [
        { ...VALID_PANE, id: 'p1', sessionId: 'dead-1', status: 'running' as const },
        { ...VALID_PANE, id: 'p2', sessionId: 'dead-2', status: 'running' as const },
      ],
    };
    persistTerminalTabs([deadTab]);
    flushCrossSliceWrites();

    const raw = JSON.parse(localStorage.getItem('adl:terminal.tabs') ?? '[]') as (typeof deadTab)[];
    expect(raw[0].panes[0]).not.toHaveProperty('sessionId');
    expect(raw[0].panes[1]).not.toHaveProperty('sessionId');
    expect(raw[0].panes.map((pane) => pane.status)).toEqual(['idle', 'idle']);

    const patch = hydrateAll().patch;
    expect(patch.terminalTabsById).toEqual({ t1: raw[0] });
  });

  it('does not contribute terminalTabsById when tabs are corrupt', () => {
    localStorage.setItem('adl:terminal.tabs', JSON.stringify('not-an-array'));
    const patch = hydrateAll().patch;
    expect(patch.terminalTabsById).toBeUndefined();
    // 回填出口同样不产出脏 tabs：简单条目侧回退 []，composite 不覆盖
    expect(patch.terminalTabs).toEqual([]);
  });

  it('falls back to defaults for dirty borders, active highlight, and fontSize values', () => {
    localStorage.setItem('adl:terminal.showPaneBorders', JSON.stringify('yes'));
    localStorage.setItem('adl:terminal.showActiveHighlight', JSON.stringify(1));
    localStorage.setItem('adl:terminal.fontSize', JSON.stringify('16'));
    const patch = hydrateAll().patch;
    expect(patch.terminalShowPaneBorders).toBe(true);
    expect(patch.terminalShowActiveHighlight).toBe(false);
    expect(patch.terminalFontSize).toBe(13);
  });

  it('hydrates valid injected WSL profiles and falls back to [] for malformed ones', () => {
    const entries = [
      { name: 'Ubuntu 24.04', version: 2, status: 'active', inMenus: true },
      { name: 'CentOS 7', version: null, status: 'deleted', inMenus: false },
    ];
    localStorage.setItem('adl:terminal.injectedWslProfiles', JSON.stringify(entries));
    expect(hydrateAll().patch.injectedWslProfiles).toEqual(entries);

    resetHydrationForTest();
    localStorage.setItem(
      'adl:terminal.injectedWslProfiles',
      JSON.stringify([{ name: 'Ubuntu', status: 'bogus' }]),
    );
    expect(hydrateAll().patch.injectedWslProfiles).toEqual([]);
  });

  it('hydrates a valid persisted WSL detection snapshot and falls back to null for malformed ones', () => {
    const snapshot = {
      supported: true,
      distros: [
        { name: 'Ubuntu 24.04', version: 2, isDefault: true, duplicateCount: 1 },
        { name: 'Debian 12', version: 1, isDefault: false, duplicateCount: 2 },
      ],
    };
    localStorage.setItem('adl:terminal.wslDetectionResult', JSON.stringify(snapshot));
    expect(hydrateAll().patch.wslDetectionResult).toEqual(snapshot);

    resetHydrationForTest();
    localStorage.setItem(
      'adl:terminal.wslDetectionResult',
      JSON.stringify({ supported: true, distros: [{ name: 'Ubuntu' }] }),
    );
    expect(hydrateAll().patch.wslDetectionResult).toBeNull();
  });

  it('falls back active highlight off when missing while replaying an explicit persisted true', () => {
    const missing = hydrateAll().patch;
    expect(missing.terminalShowActiveHighlight).toBe(false);
    resetHydrationForTest();
    localStorage.setItem('adl:terminal.showActiveHighlight', JSON.stringify(true));
    const explicit = hydrateAll().patch;
    expect(explicit.terminalShowActiveHighlight).toBe(true);
  });

  it('replays legal persisted view preferences (false borders, boundary font sizes)', () => {
    localStorage.setItem('adl:terminal.showPaneBorders', JSON.stringify(false));
    localStorage.setItem('adl:terminal.fontSize', JSON.stringify(10));
    const first = hydrateAll().patch;
    expect(first.terminalShowPaneBorders).toBe(false);
    expect(first.terminalFontSize).toBe(10);
  });

  it('ignores the removed accessibility-layer preference and never re-enables a persisted switch', () => {
    localStorage.setItem('adl:terminal.accessibilityLayer', JSON.stringify(false));
    const patch = hydrateAll().patch as Record<string, unknown>;
    expect(patch).not.toHaveProperty('terminalAccessibilityLayer');
  });

  it('rounds a fractional persisted fontSize like the write path', () => {
    localStorage.setItem('adl:terminal.fontSize', JSON.stringify(13.7));
    expect(hydrateAll().patch.terminalFontSize).toBe(14);
  });

  it('clamps an out-of-range persisted fontSize like the write path (99→24, not fallback)', () => {
    localStorage.setItem('adl:terminal.fontSize', JSON.stringify(99));
    expect(hydrateAll().patch.terminalFontSize).toBe(24);
  });

  it('rejects a legacy tab without panes (whole array falls back to empty)', () => {
    const legacyTab = { ...VALID_TAB, panes: undefined };
    localStorage.setItem('adl:terminal.tabs', JSON.stringify([legacyTab]));
    const patch = hydrateAll().patch;
    expect(patch.terminalTabsById).toBeUndefined();
  });

  it('rejects a tab whose panes contain a malformed item (整项拒绝)', () => {
    const mixedTab = { ...VALID_TAB, panes: [VALID_PANE, { id: 1 }] };
    localStorage.setItem('adl:terminal.tabs', JSON.stringify([mixedTab]));
    const patch = hydrateAll().patch;
    expect(patch.terminalTabsById).toBeUndefined();
  });

  it('uses its own shellSelectorProfile when valid', () => {
    localStorage.setItem('adl:terminal.shellSelectorProfile', JSON.stringify('bash'));
    expect(hydrateAll().patch.shellSelectorProfile).toBe('bash');
  });

  it('falls back to defaultTerminalProfile when its own key is missing', () => {
    localStorage.setItem('adl:terminal.defaultProfile', JSON.stringify('cmd'));
    // own shell key absent → falls back to defaultTerminalProfile ('cmd'), not the static 'powershell'
    expect(hydrateAll().patch.shellSelectorProfile).toBe('cmd');
  });

  it('falls back to powershell when both keys are missing', () => {
    expect(hydrateAll().patch.shellSelectorProfile).toBe('powershell');
  });

  it('falls back to powershell when its own value is corrupt', () => {
    localStorage.setItem('adl:terminal.shellSelectorProfile', JSON.stringify('zsh'));
    expect(hydrateAll().patch.shellSelectorProfile).toBe('powershell');
  });

  it('dirty default profile key falls back to powershell instead of poisoning both fields', () => {
    localStorage.setItem('adl:terminal.defaultProfile', JSON.stringify('zsh'));
    localStorage.setItem('adl:terminal.shellSelectorProfile', JSON.stringify('oops'));
    const patch = hydrateAll().patch;
    expect(patch.defaultTerminalProfile).toBe('powershell');
    expect(patch.shellSelectorProfile).toBe('powershell');
  });

  it('restores persisted workspace id and selector profile', () => {
    localStorage.setItem('adl:terminal.workspaceId', JSON.stringify('ws-7'));
    localStorage.setItem('adl:terminal.shellSelectorProfile', JSON.stringify('bash'));
    const patch = hydrateAll().patch;
    expect(patch.terminalWorkspaceId).toBe('ws-7');
    expect(patch.shellSelectorProfile).toBe('bash');
  });

  it('hydrates independent center chooser profile and workspace id including corrupt fallbacks', () => {
    localStorage.setItem('adl:terminal.centerProfile', JSON.stringify('cmd'));
    localStorage.setItem('adl:terminal.centerWorkspaceId', JSON.stringify('ws-center'));
    const patch = hydrateAll().patch;
    expect(patch.centerTerminalProfile).toBe('cmd');
    expect(patch.centerTerminalWorkspaceId).toBe('ws-center');
    expect(patch.shellSelectorProfile).toBe('powershell');

    resetHydrationForTest();
    localStorage.clear();
    localStorage.setItem('adl:terminal.centerProfile', JSON.stringify('not-a-shell'));
    localStorage.setItem('adl:terminal.centerWorkspaceId', JSON.stringify(123));
    const invalid = hydrateAll().patch;
    expect(invalid.centerTerminalProfile).toBe('powershell');
    expect(invalid.centerTerminalWorkspaceId).toBe('');
  });

  it('hands every composite the simple-entry snapshot, never a previous composite derived value', () => {
    // 契约（composite.ts 的 priorPatch 文档）：priorPatch 只含「简单条目已产出的补丁」。
    // compositeHydrators / terminalCompositeHydrators 是应用内共享的复合水合器序列，
    // Phase 6 的四面板子状态会继续往上挂，故这里用探针挂在终端循环的最末尾 ——
    // 即排在两个循环的所有复合水合器之后，位置最能暴露「累积补丁被当 priorPatch 传下去」的写法。
    // 探针只往（已导出的）数组里临时挂一项、finally 原样还原，不新增任何生产接缝。
    const seen: Partial<StoreState>[] = [];
    const restore = terminalCompositeHydrators.slice();
    terminalCompositeHydrators.push({
      name: 'snapshot-probe',
      build: (_read, priorPatch) => {
        seen.push(priorPatch);
        return {};
      },
    });
    let patch: Partial<StoreState> = {};
    try {
      // 两侧都写入真实数据，使两个复合水合器都确实产出派生字段，
      // 否则「别的复合的派生值是否泄漏」这条断言会因无值可漏而空转。
      localStorage.setItem('adl:terminal.tabs', JSON.stringify([VALID_TAB]));
      localStorage.setItem(
        'adl:browser.tabs',
        JSON.stringify([{ id: 'browser-1', title: 'Example', url: 'https://example.com' }]),
      );
      patch = hydrateAll().patch;
    } finally {
      terminalCompositeHydrators.splice(0, terminalCompositeHydrators.length, ...restore);
    }

    // 累积补丁照旧：复合结果仍写进返回的 patch（Object.assign 目标未变）
    expect(patch.terminalTabsById).toEqual({ t1: VALID_TAB });
    expect(patch.browserTabsById).toHaveProperty('browser-1');

    const priorPatch = seen[0] as Record<string, unknown>;
    // 简单条目在快照里 —— 终端三档回退的中间档正取自这里（有 fallback，故恒有值）
    expect(priorPatch.defaultTerminalProfile).toBe('powershell');
    // 先跑的 browser 复合水合器的派生输出不得泄漏进快照
    expect('browserTabsById' in priorPatch).toBe(false);
    // 同一循环里先跑的终端复合水合器的派生输出同样不得泄漏
    expect('terminalTabsById' in priorPatch).toBe(false);
  });
});
