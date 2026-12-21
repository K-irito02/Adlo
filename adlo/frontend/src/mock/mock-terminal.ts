import type { PtyBridge } from "../shared/ipc/pty";
import {
  activeMockPtySessions,
  buildMockEmptySearchEvent,
  emitPtyControlEvent,
  emitPtyOutput,
  executeMockCommand,
  getMockPrompt,
  mockKeyToInput,
  MAX_PTY_LISTENERS,
  ptyControlListeners,
  ptyOutputListeners,
} from "./mock-shared";

const mockScrollOffset = new Map<string, number>();

export const mockPty: PtyBridge = {
  create: async (input) => {
    const sessionId = `pty-mock-${Date.now()}`;
    const shell = input.shell ?? "powershell";
    activeMockPtySessions.set(sessionId, { shell, inputBuffer: "" });
    const welcome = shell === "cmd"
      ? `Microsoft Windows [Version 10.0.22621.1]\r\n(c) Microsoft Corporation. All rights reserved.\r\n\r\nC:\\Users\\user>`
      : shell === "bash"
        ? `user@host:~$\x20`
        : `Windows PowerShell\r\nCopyright (C) Microsoft Corporation. All rights reserved.\r\n\r\nPS C:\\Users\\user>`;
    setTimeout(() => emitPtyOutput(sessionId, welcome), 50);
    return { ok: true, data: { sessionId } };
  },
  input: async (sessionId, data) => {
    const session = activeMockPtySessions.get(sessionId);
    if (!session) {
      return { ok: true, data: true };
    }
    if (data === "\r") {
      const cmd = session.inputBuffer.trim();
      session.inputBuffer = "";
      emitPtyOutput(sessionId, "\r\n");
      if (cmd === "clear" || cmd === "cls") {
        return { ok: true, data: true };
      }
      const output = executeMockCommand(cmd, session.shell);
      if (output) {
        emitPtyOutput(sessionId, output + "\r\n");
      }
      emitPtyOutput(sessionId, getMockPrompt(session.shell));
    } else if (data === "\x7f") {
      if (session.inputBuffer.length > 0) {
        session.inputBuffer = session.inputBuffer.slice(0, -1);
        emitPtyOutput(sessionId, "\b \b");
      }
    } else {
      session.inputBuffer += data;
      emitPtyOutput(sessionId, data);
    }
    return { ok: true, data: true };
  },
  resize: async () => ({ ok: true, data: true }),
  kill: async (sessionId) => {
    activeMockPtySessions.delete(sessionId);
    mockScrollOffset.delete(sessionId);
    return { ok: true, data: true };
  },
  list: async () => ({ ok: true, data: [] }),
  sendKey: (input) => {
    const data = mockKeyToInput(String(input.key), input.text);
    if (data) {
      void mockPty.input(input.sessionId, data);
    }
  },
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
    if (request.action === 'clear' || query === '') {
      emitPtyControlEvent(buildMockEmptySearchEvent(request.sessionId, query));
      return;
    }
    emitPtyControlEvent(buildMockEmptySearchEvent(request.sessionId, query));
  },
  setTheme: () => {},
  paste: async (sessionId, text) => mockPty.input(sessionId, text),
  setVisibility: () => {},
  subscribeFrames: () => () => {},
  subscribeEvents: (listener) => {
    ptyControlListeners.add(listener);
    return () => {
      ptyControlListeners.delete(listener);
    };
  },
};