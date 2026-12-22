import { createPtyWsClient, type PtyWsClient, type PtyWsClientOptions } from '../shared/ipc/pty-ws';
import type { IpcResult } from '@adlo/kernel';
import type {
  PtyControlEvent,
  PtyKeyInput,
  PtyMouseInput,
  PtyOutputEvent,
  PtyScrollRequest,
  PtySearchRequest,
  PtyThemeInput,
} from '../shared/ipc/pty';
import type { TerminalRenderFrame } from '../shared/ipc/terminal-protocol';
import { resolveAdlServerBaseUrl } from '../httpBridge';
import { isAdServerReachable } from './preview-reachability';

/**
 * Preview-mode PTY bridge: a wrapper over the shared `/pty` WebSocket client
 * (`shared/ipc/pty-ws.ts`) pointed at the **ad-server** base URL when the
 * ad-server is reachable. When the reachability probe reports offline the
 * bridge exposes a typed unavailable client so the UI reports an explicit error
 * instead of falling back to a fake terminal.
 *
 * The base URL is resolved lazily — the probe is async but the bridge contract
 * requires `subscribePtyOutput` to return a synchronous unsubscribe. So a
 * default (no `wsFactory`) bridge buffers listeners until the client resolves,
 * while the `pty.*` methods are already promise-returning and simply await the
 * client. An injected `wsFactory` (existing tests / explicit wiring) keeps the
 * historical synchronous behavior: the factory owns socket construction, so the
 * base URL is irrelevant and the client is created immediately.
 */

function createUnavailablePtyClient(message: string): PtyWsClient {
  const failure = <T>(): Promise<IpcResult<T>> =>
    Promise.resolve({ ok: false, error: { code: 'PTY_ERROR', message } });
  const noop = () => {};
  const unsubscribe = () => noop;
  return {
    subscribePtyOutput: unsubscribe,
    pty: {
      create: failure,
      input: failure,
      resize: failure,
      kill: failure,
      list: failure,
      sendKey: noop,
      sendMouse: noop,
      sendFocus: noop,
      scroll: noop,
      search: noop,
      setTheme: noop,
      paste: failure,
      setVisibility: noop,
      subscribeFrames: unsubscribe,
      subscribeEvents: unsubscribe,
    },
    close: noop,
  };
}

export function createPtyBridge(options?: PtyWsClientOptions) {
  const viteOrigin = typeof window !== 'undefined' ? window.location.origin : '';

  // Explicit wsFactory → synchronous, base-agnostic (the factory owns socket
  // construction). Preserves the historical behavior exactly.
  if (options?.wsFactory) {
    return createPtyWsClient(viteOrigin, options);
  }

  const adlServerBaseUrl = resolveAdlServerBaseUrl();
  let client: PtyWsClient | null = null;
  let clientPromise: Promise<PtyWsClient> | null = null;
  // Listener → unsubscribe, buffered until the client resolves (the socket URL
  // depends on the async reachability probe).
  const pendingListeners = new Map<(e: PtyOutputEvent) => void, () => void>();
  const pendingFrameListeners = new Map<(f: TerminalRenderFrame) => void, () => void>();
  const pendingEventListeners = new Map<(e: PtyControlEvent) => void, () => void>();

  const attachClient = (resolved: PtyWsClient): PtyWsClient => {
    client = resolved;
    for (const [listener] of pendingListeners) {
      const unsub = resolved.subscribePtyOutput(listener);
      pendingListeners.set(listener, unsub);
    }
    for (const [listener] of pendingFrameListeners) {
      const unsub = resolved.pty.subscribeFrames(listener);
      pendingFrameListeners.set(listener, unsub);
    }
    for (const [listener] of pendingEventListeners) {
      const unsub = resolved.pty.subscribeEvents(listener);
      pendingEventListeners.set(listener, unsub);
    }
    return resolved;
  };

  const getClient = (): Promise<PtyWsClient> => {
    if (client) {
      return Promise.resolve(client);
    }
    if (!clientPromise) {
      clientPromise = isAdServerReachable(adlServerBaseUrl)
        .then((reachable) => {
          if (!reachable) {
            // 探测失败结果不写入 client：负缓存过期后下一次调用会重新探测并接住慢启动的 adl-server。
            clientPromise = null;
            return createUnavailablePtyClient(
              'adl-server is not reachable; browser-mode terminal requires the local adl-server',
            );
          }
          const resolved = createPtyWsClient(adlServerBaseUrl, options);
          return attachClient(resolved);
        })
        .catch((error: unknown) => {
          clientPromise = null;
          throw error;
        });
    }
    return clientPromise;
  };

  return {
    subscribePtyOutput: (listener: (e: PtyOutputEvent) => void) => {
      if (client) {
        return client.subscribePtyOutput(listener);
      }
      const placeholder = () => {
        pendingListeners.delete(listener);
      };
      pendingListeners.set(listener, placeholder);
      void getClient();
      return () => {
        const unsub = pendingListeners.get(listener);
        if (unsub) {
          unsub();
          pendingListeners.delete(listener);
        }
      };
    },
    pty: {
      create: (input: { shell?: string; cwd?: string; cols: number; rows: number }) =>
        getClient().then((c) => c.pty.create(input)),
      input: (sessionId: string, data: string) =>
        getClient().then((c) => c.pty.input(sessionId, data)),
      resize: (
        sessionId: string,
        cols: number,
        rows: number,
        cellWidth?: number,
        cellHeight?: number,
      ) => getClient().then((c) => c.pty.resize(sessionId, cols, rows, cellWidth, cellHeight)),
      kill: (sessionId: string) => getClient().then((c) => c.pty.kill(sessionId)),
      list: () => getClient().then((c) => c.pty.list()),
      sendKey: (input: PtyKeyInput) => {
        void getClient().then((c) => c.pty.sendKey(input));
      },
      sendMouse: (input: PtyMouseInput) => {
        void getClient().then((c) => c.pty.sendMouse(input));
      },
      sendFocus: (sessionId: string, gained: boolean) => {
        void getClient().then((c) => c.pty.sendFocus(sessionId, gained));
      },
      scroll: (request: PtyScrollRequest) => {
        void getClient().then((c) => c.pty.scroll(request));
      },
      search: (request: PtySearchRequest) => {
        void getClient().then((c) => c.pty.search(request));
      },
      setTheme: (sessionId: string, theme: PtyThemeInput) => {
        void getClient().then((c) => c.pty.setTheme(sessionId, theme));
      },
      paste: (sessionId: string, text: string, bracketed = false) =>
        getClient().then((c) => c.pty.paste(sessionId, text, bracketed)),
      setVisibility: (sessionId: string, hidden: boolean) => {
        void getClient().then((c) => c.pty.setVisibility(sessionId, hidden));
      },
      subscribeFrames: (listener: (frame: TerminalRenderFrame) => void) => {
        if (client) {
          return client.pty.subscribeFrames(listener);
        }
        const placeholder = () => {
          pendingFrameListeners.delete(listener);
        };
        pendingFrameListeners.set(listener, placeholder);
        void getClient();
        return () => {
          const unsub = pendingFrameListeners.get(listener);
          if (unsub) {
            unsub();
            pendingFrameListeners.delete(listener);
          }
        };
      },
      subscribeEvents: (listener: (event: PtyControlEvent) => void) => {
        if (client) {
          return client.pty.subscribeEvents(listener);
        }
        const placeholder = () => {
          pendingEventListeners.delete(listener);
        };
        pendingEventListeners.set(listener, placeholder);
        void getClient();
        return () => {
          const unsub = pendingEventListeners.get(listener);
          if (unsub) {
            unsub();
            pendingEventListeners.delete(listener);
          }
        };
      },
    },
    close: () => {
      void getClient().then((c) => c.close());
    },
  };
}
