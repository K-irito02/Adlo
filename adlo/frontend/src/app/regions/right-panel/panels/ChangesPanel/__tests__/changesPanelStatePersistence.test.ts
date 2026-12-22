import { describe, it, expect, beforeEach } from 'vitest';
import { stubStorage, expectPersistsAcrossRestart } from '@stores/persisted/__tests__/helpers';
import { useAppStore } from '@stores/slicedStore';
import { hydrateAll } from '@stores/persisted/hydrate';

describe('changes panel sub-state persistence', () => {
  beforeEach(() => {
    stubStorage();
  });

  it('restores the status filter as a Set instance', () => {
    expectPersistsAcrossRestart(
      'adl:changes.statusFilter',
      (value) => useAppStore.getState().setChangesStatusFilter(value),
      () => hydrateAll().patch.changesStatusFilter,
      new Set(['staged', 'modified'] as const),
    );
    expect(hydrateAll().patch.changesStatusFilter).toBeInstanceOf(Set);
  });

  it('toggles a single status without disturbing the others', async () => {
    const { flushCrossSliceWrites } = await import('@stores/storageHelpers');
    stubStorage();
    const state = useAppStore.getState();
    state.setChangesStatusFilter(new Set(['staged']));
    state.toggleChangesStatusFilter('modified');
    flushCrossSliceWrites();
    expect(JSON.parse(localStorage.getItem('adl:changes.statusFilter') ?? 'null')).toEqual(
      expect.arrayContaining(['staged', 'modified']),
    );
    state.toggleChangesStatusFilter('staged');
    expect(useAppStore.getState().changesStatusFilter.has('staged')).toBe(false);
    expect(useAppStore.getState().changesStatusFilter.has('modified')).toBe(true);
  });

  it('restores the outline expansion per workspace', () => {
    expectPersistsAcrossRestart(
      'adl:changes.outlineExpanded',
      (value) =>
        useAppStore.getState().setChangesOutlineExpanded('workspace_a', value['workspace_a'] ?? []),
      () => hydrateAll().patch.changesOutlineExpanded,
      { workspace_a: ['hunk-1', 'file-x'] },
    );
  });

  it('restores the line-numbers toggle', () => {
    expectPersistsAcrossRestart(
      'adl:changes.lineNumbers',
      (value) => useAppStore.getState().setChangesLineNumbers(value),
      () => hydrateAll().patch.changesLineNumbers,
      false,
    );
  });

  it('restores the word-wrap toggle', () => {
    expectPersistsAcrossRestart(
      'adl:changes.wordWrap',
      (value) => useAppStore.getState().setChangesWordWrap(value),
      () => hydrateAll().patch.changesWordWrap,
      false,
    );
  });

  it('restores the auto-collapse toggle and defaults it to enabled', () => {
    expect(useAppStore.getState().changesAutoCollapse).toBe(true);
    expectPersistsAcrossRestart(
      'adl:changes.autoCollapse',
      (value) => useAppStore.getState().setChangesAutoCollapse(value),
      () => hydrateAll().patch.changesAutoCollapse,
      false,
    );
  });

  it('adds a checked-by-default auto collapse item to the changes more-actions menu', async () => {
    const { computeChangesMenuItems } = await import('../useChangesPanelStateUtils');
    const { zhCN } = await import('@i18n/zh-CN');
    const toggleLineNumbers = () => {};
    const toggleWordWrap = () => {};
    let autoCollapseToggled = 0;
    const items = computeChangesMenuItems(
      zhCN,
      true,
      false,
      toggleLineNumbers,
      toggleWordWrap,
      true,
      () => {
        autoCollapseToggled += 1;
      },
    );
    const autoCollapse = items.find((item) => item.id === 'auto-collapse');
    expect(autoCollapse).toMatchObject({ label: '自动折叠', checked: true });
    autoCollapse?.action?.();
    expect(autoCollapseToggled).toBe(1);
  });
});
