import type { PtyControlEvent, PtyOutputEvent } from "../shared/ipc/pty";

export const MAX_PTY_LISTENERS = 32;
export const ptyOutputListeners = new Set<(event: PtyOutputEvent) => void>();
export const ptyControlListeners = new Set<(event: PtyControlEvent) => void>();

export function emitPtyControlEvent(event: PtyControlEvent): void {
  ptyControlListeners.forEach((fn) => fn(event));
}

export function buildMockEmptySearchEvent(
  sessionId: string,
  query = '',
): Extract<PtyControlEvent, { kind: 'search' }> {
  return {
    kind: 'search',
    sessionId,
    query,
    total: 0,
    index: null,
    selected: null,
    matches: [],
  };
}