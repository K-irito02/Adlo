import type { GitVisBranchLabelState, GitVisBranchLabelWorkspaceState } from '@shared/ipc';
import { isPlainObject, sanitizeWorkspaceBuckets } from '../../../../shared/workspaceScopedState';
import { BRANCH_COLOR_SLOT_COUNT } from './branchLabelColors';

export const EMPTY_BRANCH_LABEL_STATE: GitVisBranchLabelState = { workspaces: {} };

function sanitizeColorSlots(value: unknown): Record<string, number> | undefined {
  if (!isPlainObject(value)) {
    return undefined;
  }
  const slots: Record<string, number> = {};
  for (const [name, slot] of Object.entries(value)) {
    if (
      typeof slot === 'number' &&
      Number.isInteger(slot) &&
      slot >= 0 &&
      slot < BRANCH_COLOR_SLOT_COUNT
    ) {
      slots[name] = slot;
    }
  }
  return slots;
}

function sanitizeLabelOrder(value: unknown): string[] | undefined {
  if (!Array.isArray(value)) {
    return undefined;
  }
  const order: string[] = [];
  for (const item of value) {
    if (typeof item === 'string' && !order.includes(item)) {
      order.push(item);
    }
  }
  return order;
}

/** Drops malformed workspace buckets instead of letting them reach render code. */
export function sanitizeBranchLabelBucket(
  value: unknown,
): GitVisBranchLabelWorkspaceState | undefined {
  if (!isPlainObject(value)) {
    return undefined;
  }
  const colorSlots = sanitizeColorSlots(value.colorSlots);
  const labelOrder = sanitizeLabelOrder(value.labelOrder);
  if (!colorSlots || !labelOrder) {
    return undefined;
  }
  return { colorSlots, labelOrder };
}

export function sanitizeBranchLabelState(raw: unknown): GitVisBranchLabelState {
  return sanitizeWorkspaceBuckets(raw, sanitizeBranchLabelBucket);
}

export function workspaceLabelState(
  state: GitVisBranchLabelState,
  workspaceId: string | undefined,
): GitVisBranchLabelWorkspaceState {
  if (!workspaceId) {
    return { colorSlots: {}, labelOrder: [] };
  }
  return state.workspaces[workspaceId] ?? { colorSlots: {}, labelOrder: [] };
}

/** Keeps persisted order for branches that still exist, then appends new ones. */
export function mergeBranchLabelOrder(
  persisted: readonly string[],
  fresh: readonly string[],
): string[] {
  const freshSet = new Set(fresh);
  const merged: string[] = [];
  for (const name of persisted) {
    if (freshSet.has(name) && !merged.includes(name)) {
      merged.push(name);
    }
  }
  for (const name of fresh) {
    if (!merged.includes(name)) {
      merged.push(name);
    }
  }
  return merged;
}
