import type {
  PtyControlEvent,
  PtyKeyInput,
  PtyMouseInput,
  PtyScrollRequest,
  PtySearchRequest,
  PtyThemeInput,
} from '@shared/ipc/pty';
import type { TerminalRenderFrame } from '@shared/ipc/terminal-protocol';

export type TerminalTransportKeyInput = Omit<PtyKeyInput, 'sessionId'>;

export interface TerminalTransport {
  subscribeFrames(listener: (frame: TerminalRenderFrame) => void): () => void;
  subscribeEvents(listener: (event: PtyControlEvent) => void): () => void;
  resize(cols: number, rows: number, cellWidth?: number, cellHeight?: number): void;
  sendKey(input: TerminalTransportKeyInput): void;
  sendMouse(input: Omit<PtyMouseInput, 'sessionId'>): void;
  sendFocus(gained: boolean): void;
  scroll(request: Omit<PtyScrollRequest, 'sessionId'>): void;
  search(request: Omit<PtySearchRequest, 'sessionId'>): void;
  setTheme(theme: PtyThemeInput): void;
  sendText(text: string): void;
  paste(text: string, bracketed?: boolean): void;
  setVisibility(hidden: boolean): void;
}

function legacyKeySequence(input: TerminalTransportKeyInput): string {
  const mods = Array.isArray(input.mods) ? input.mods : [];
  const hasMod = (name: string) => mods.includes(name);
  const key = typeof input.key === 'string' ? input.key.toLowerCase() : '';
  if (typeof input.text === 'string' && input.text.length > 0) {
    return input.text;
  }
  if (key === 'enter') {
    return '\r';
  }
  if (key === 'tab') {
    return '\t';
  }
  if (key === 'backspace') {
    return '\x7f';
  }
  if (key === 'escape') {
    return '\x1b';
  }
  if (key === 'arrowup' || key === 'up') {
    return '\x1b[A';
  }
  if (key === 'arrowdown' || key === 'down') {
    return '\x1b[B';
  }
  if (key === 'arrowright' || key === 'right') {
    return '\x1b[C';
  }
  if (key === 'arrowleft' || key === 'left') {
    return '\x1b[D';
  }
  if (hasMod('ctrl') && key.length === 1) {
    const code = key.charCodeAt(0) - 96;
    if (code >= 1 && code <= 26) {
      return String.fromCharCode(code);
    }
  }
  if (key.length === 1) {
    return key;
  }
  return '';
}

export function createBridgeTerminalTransport(sessionId: string): TerminalTransport {
  const bridge = typeof window !== 'undefined' ? window.digitalLife?.pty : undefined;
  const noopUnsub = () => {};
  return {
    subscribeFrames: (listener) => {
      if (bridge?.subscribeFrames) {
        return bridge.subscribeFrames(listener);
      }
      return noopUnsub;
    },
    subscribeEvents: (listener) => {
      if (bridge?.subscribeEvents) {
        return bridge.subscribeEvents(listener);
      }
      return noopUnsub;
    },
    resize: (cols, rows, cellWidth, cellHeight) => {
      void bridge?.resize(sessionId, cols, rows, cellWidth, cellHeight);
    },
    sendKey: (input) => {
      if (bridge?.sendKey) {
        bridge.sendKey({ sessionId, ...input });
        return;
      }
      const data = legacyKeySequence(input);
      if (data) {
        void bridge?.input(sessionId, data);
      }
    },
    sendMouse: (input) => {
      bridge?.sendMouse?.({ sessionId, ...input });
    },
    sendFocus: (gained) => {
      bridge?.sendFocus?.(sessionId, gained);
    },
    scroll: (request) => {
      bridge?.scroll?.({ sessionId, ...request });
    },
    search: (request) => {
      bridge?.search?.({ sessionId, ...request });
    },
    setTheme: (theme) => {
      bridge?.setTheme?.(sessionId, theme);
    },
    sendText: (text) => {
      if (!text) {
        return;
      }
      void bridge?.input(sessionId, text);
    },
    paste: (text, bracketed = false) => {
      if (bridge?.paste) {
        void bridge.paste(sessionId, text, bracketed);
      } else if (text) {
        void bridge?.input(sessionId, text);
      }
    },
    setVisibility: (hidden) => {
      bridge?.setVisibility?.(sessionId, hidden);
    },
  };
}
