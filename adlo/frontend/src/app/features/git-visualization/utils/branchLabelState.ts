import type { GitVisBranchLabelState, GitVisBranchLabelWorkspaceState } from '@shared/ipc';
import { BRANCH_COLOR_SLOT_COUNT } from './branchLabelColors';

export const EMPTY_BRANCH_LABEL_STATE: GitVisBranchLabelState = { workspaces: {} };

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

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
export function sanitizeBranchLabelState(raw: unknown): GitVisBranchLabelState {
  if (!isPlainObject(raw) || !isPlainObject(raw.workspaces)) {
    return EMPTY_BRANCH_LABEL_STATE;
  }
  const workspaces: Record<string, GitVisBranchLabelWorkspaceState> = {};
  for (const [workspaceId, value] of Object.entries(raw.workspaces)) {
    if (!isPlainObject(value)) {
      continue;
    }
    const colorSlots = sanitizeColorSlots(value.colorSlots);
    const labelOrder = sanitizeLabelOrder(value.labelOrder);
    if (!colorSlots || !labelOrder) {
      continue;
    }
    workspaces[workspaceId] = { colorSlots, labelOrder };
  }
  return { workspaces };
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

function recordsEqual<T>(
  a: Readonly<Record<string, T>>,
  b: Readonly<Record<string, T>>,
  equals: (left: T, right: T) => boolean,
): boolean {
  const aKeys = Object.keys(a);
  if (aKeys.length !== Object.keys(b).length) {
    return false;
  }
  return aKeys.every((key) => key in b && equals(a[key], b[key]));
}

function arraysEqual(a: readonly string[], b: readonly string[]): boolean {
  return a.length === b.length && a.every((item, index) => item === b[index]);
}

export function branchLabelStateEqual(
  a: GitVisBranchLabelState,
  b: GitVisBranchLabelState,
): boolean {
  return recordsEqual(a.workspaces, b.workspaces, (left, right) => {
    return (
      recordsEqual(left.colorSlots, right.colorSlots, (x, y) => x === y) &&
      arraysEqual(left.labelOrder, right.labelOrder)
    );
  });
}
