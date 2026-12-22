import type { PtyBridge } from "../shared/ipc/pty";
import {
  buildMockEmptySearchEvent,
  emitPtyControlEvent,
  ptyControlListeners,
} from "./mock-shared";

const mockScrollOffset = new Map<string, number>();

export const mockPty: PtyBridge = {
  create: async () => {
    const sessionId = `pty-mock-${Date.now()}`;
    return { ok: true, data: { sessionId } };
  },
  input: async () => ({ ok: true, data: true }),
  resize: async () => ({ ok: true, data: true }),
  kill: async (sessionId) => {
    mockScrollOffset.delete(sessionId);
    return { ok: true, data: true };
  },
  list: async () => ({ ok: true, data: [] }),
  sendKey: () => {},
  sendMouse: () => {},
  sendFocus: () => {},
  scroll: (request) => {
    const total = 100;
    const len = 24;
    const maxOffset = total - len;
    const previous = mockScrollOffset.get(request.sessionId) ?? maxOffset;
    let next = previous;
    if (request.action === 'top') {
      next = 0;
    } else if (request.action === 'bottom') {
      next = maxOffset;
    } else if (request.action === 'row') {
      next = request.row ?? previous;
    } else {
      next = previous + (request.delta ?? 0);
    }
    next = Math.max(0, Math.min(maxOffset, Math.round(next)));
    mockScrollOffset.set(request.sessionId, next);
    emitPtyControlEvent({
      kind: 'scrollbar',
      sessionId: request.sessionId,
      total,
      offset: next,
      len,
      mouseTracking: false,
    });
  },
  search: (request) => {
    const query = request.action === 'set' ? (request.query ?? '') : '';
    emitPtyControlEvent(buildMockEmptySearchEvent(request.sessionId, query));
  },
  setTheme: () => {},
  paste: async () => ({ ok: true, data: true }),
  setVisibility: () => {},
  subscribeFrames: () => () => {},
  subscribeEvents: (listener) => {
    ptyControlListeners.add(listener);
    return () => {
      ptyControlListeners.delete(listener);
    };
  },
};