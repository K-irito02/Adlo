import type { WindowBridge } from "../shared/ipc/window";
import { UNAVAILABLE_DEFAULT_BROWSER_STATUS } from "../shared/ipc/unsupported";

export const mockWindow: WindowBridge = {
  minimize: async () => {},
  maximize: async () => {},
  close: async () => {},
  isMaximized: async () => false,
  setTitle: async (title: string) => {
    try {
      document.title = title;
    } catch (e) {
      console.warn('[mock-bridge] Failed to set document title', e);
    }
  },
  onResized: (_listener: () => void) => {
    // browser mode has no window resize events to subscribe to
    return () => {};
  },
  show: async () => {
    // browser mode: no-op
  },
  openExternal: async (url: string) => {
    window.open(url, '_blank', 'noopener,noreferrer');
  },
  openPath: async () => ({ ok: true, data: true }),
  getDefaultBrowserStatus: async () => UNAVAILABLE_DEFAULT_BROWSER_STATUS,
  openDefaultBrowserSettings: async () => UNAVAILABLE_DEFAULT_BROWSER_STATUS,
  takePendingExternalOpen: async () => [],
  onExternalOpenReady: (_listener: () => void) => () => {},
};
