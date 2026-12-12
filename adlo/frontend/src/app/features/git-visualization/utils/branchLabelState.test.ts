import { describe, expect, it } from 'vitest';
import {
  EMPTY_BRANCH_LABEL_STATE,
  branchLabelStateEqual,
  mergeBranchLabelOrder,
  sanitizeBranchLabelState,
  workspaceLabelState,
} from './branchLabelState';

describe('branchLabelState', () => {
  it('merge keeps persisted order and appends new branches', () => {
    expect(
      mergeBranchLabelOrder(['feature-1', 'main', 'gone'], ['main', 'feature-1', 'release']),
    ).toEqual(['feature-1', 'main', 'release']);
  });

  it('sanitize drops invalid color slots and malformed workspace entries', () => {
    const state = sanitizeBranchLabelState({
      workspaces: {
        'ws-1': { colorSlots: { main: 5, bad: 99, worse: 'x' }, labelOrder: ['main', 7, 'main'] },
        'ws-2': { colorSlots: [], labelOrder: 'nope' },
        'ws-3': null,
      },
    });
    expect(state).toEqual({
      workspaces: { 'ws-1': { colorSlots: { main: 5 }, labelOrder: ['main'] } },
    });
  });

  it('empty and malformed values become the empty state', () => {
    expect(sanitizeBranchLabelState(null)).toEqual(EMPTY_BRANCH_LABEL_STATE);
    expect(sanitizeBranchLabelState([])).toEqual(EMPTY_BRANCH_LABEL_STATE);
    expect(sanitizeBranchLabelState({ workspaces: [] })).toEqual(EMPTY_BRANCH_LABEL_STATE);
  });

  it('equality compares workspace maps', () => {
    expect(branchLabelStateEqual(EMPTY_BRANCH_LABEL_STATE, EMPTY_BRANCH_LABEL_STATE)).toBe(true);
    expect(
      branchLabelStateEqual(EMPTY_BRANCH_LABEL_STATE, {
        workspaces: { 'ws-1': { colorSlots: { main: 1 }, labelOrder: [] } },
      }),
    ).toBe(false);
  });

  it('workspaceLabelState returns an isolated empty bucket for unknown workspace', () => {
    expect(workspaceLabelState(EMPTY_BRANCH_LABEL_STATE, 'missing')).toEqual({
      colorSlots: {},
      labelOrder: [],
    });
  });
});
