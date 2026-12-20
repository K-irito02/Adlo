import type { TerminalTabState } from '@stores/slices/terminalSlice';
import type { DndIndicator } from '@features/dnd/DndOverlay';

type TerminalTabMove =
  | {
      kind: 'insert';
      tabId: string;
      targetTabId: string;
      position: 'before' | 'after';
    }
  | {
      kind: 'into';
      tabId: string;
      targetWorkspaceId: string;
    };

export type TerminalTabDropPlan =
  | (TerminalTabMove & { indicator: DndIndicator })
  | { kind: 'invalid'; indicator: DndIndicator };

const sameLayout = (a: TerminalTabState[], b: TerminalTabState[]): boolean =>
  a.length === b.length &&
  a.every(
    (tab, index) =>
      tab.id === b[index].id &&
      tab.workspaceId === b[index].workspaceId &&
      tab.sortOrder === b[index].sortOrder &&
      tab.location === b[index].location,
  );

function resolveMoveTarget(
  remaining: TerminalTabState[],
  move: TerminalTabMove,
): { insertIndex: number; workspaceId: string } | null {
  if (move.kind === 'into') {
    const lastWorkspaceIndex = remaining.reduce(
      (last, tab, index) => (tab.workspaceId === move.targetWorkspaceId ? index : last),
      -1,
    );
    return {
      insertIndex: lastWorkspaceIndex >= 0 ? lastWorkspaceIndex + 1 : remaining.length,
      workspaceId: move.targetWorkspaceId,
    };
  }

  const targetIndex = remaining.findIndex((tab) => tab.id === move.targetTabId);
  if (targetIndex < 0) {
    return null;
  }
  return {
    insertIndex: targetIndex + (move.position === 'after' ? 1 : 0),
    workspaceId: remaining[targetIndex].workspaceId,
  };
}

/**
 * 把终端标签拖拽落点应用到完整标签数组：保留未拖动标签的相对顺序，
 * 重排后按新顺序重编 sortOrder；无实际变化时返回 null。
 */
export function applyTerminalTabMove(
  tabs: TerminalTabState[],
  move: TerminalTabMove,
): TerminalTabState[] | null {
  const dragged = tabs.find((tab) => tab.id === move.tabId);
  if (!dragged) {
    return null;
  }
  const remaining = tabs.filter((tab) => tab.id !== move.tabId);
  const target = resolveMoveTarget(remaining, move);
  if (!target) {
    return null;
  }

  const moved: TerminalTabState = { ...dragged, workspaceId: target.workspaceId };
  const next = [
    ...remaining.slice(0, target.insertIndex),
    moved,
    ...remaining.slice(target.insertIndex),
  ].map((tab, index) => ({ ...tab, sortOrder: index }));

  return sameLayout(tabs, next) ? null : next;
}
